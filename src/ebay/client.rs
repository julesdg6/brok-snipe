use anyhow::{Context, Result};
use chrono::{TimeZone, Utc};
use reqwest::cookie::Jar;
use reqwest::{Client, StatusCode};
use scraper::{Html, Selector};
use std::sync::Arc;
use tracing::{info, warn};

use crate::models::auction::Auction;
use crate::models::currency::Currency;
use crate::models::seller::Seller;
use super::config::EbayConfig;

pub struct EbayClient {
    client: Client,
    config: EbayConfig,
}

impl EbayClient {
    pub fn new(config: EbayConfig) -> Result<Self> {
        let jar = Arc::new(Jar::default());
        let client = Client::builder()
            .cookie_store(true)
            .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
            .cookie_provider(jar)
            .build()?;

        Ok(EbayClient { client, config })
    }

    pub async fn login(&self) -> Result<bool> {
        // If session cookies are provided, use them directly (skip username/password login)
        if let Some(ref cookies) = self.config.session_cookies {
            info!("Using pre-existing session cookies");
            return self.inject_cookies(cookies).await;
        }

        // Otherwise try username/password login (may fail on modern eBay)
        info!("Logging in to eBay with username/password");

        // GET the sign-in page to extract form action and hidden fields
        let resp = self.client.get(&self.config.login_url).send().await?;
        let html = resp.text().await?;

        // Extract form action from #SignInForm (before any await — Html is not Send)
        let action = {
            let document = Html::parse_document(&html);
            let form_selector = Selector::parse("#SignInForm")
                .map_err(|e| anyhow::anyhow!("Invalid selector: {}", e))?;
            document.select(&form_selector).next()
                .context("Could not find SignInForm on eBay login page. eBay may have changed their login flow — try using EBAY_SESSION_COOKIES instead.")?
                .value().attr("action")
                .unwrap_or(&self.config.login_url)
                .to_string()
        }; // document dropped here

        // Build POST body with credentials
        let params = [
            ("userid", self.config.username.as_str()),
            ("pass", self.config.password.as_str()),
        ];

        let resp = self.client.post(&action).form(&params).send().await?;
        let html = resp.text().await?;

        // Check for error indicators
        if html.contains("Your sign in information is not valid") || html.contains("Your user ID or password is incorrect") {
            warn!("eBay login failed: invalid credentials");
            return Ok(false);
        }

        info!("eBay login successful");
        Ok(true)
    }

    /// Inject pre-existing session cookies (e.g. from a browser export)
    async fn inject_cookies(&self, cookie_string: &str) -> Result<bool> {
        use reqwest::header::{HeaderMap, HeaderValue, COOKIE};
        
        // Parse cookie string and add to client's cookie jar
        let mut headers = HeaderMap::new();
        headers.insert(COOKIE, HeaderValue::from_str(cookie_string)?);
        
        // Make a request with the cookies to verify they work
        // Try fetching a protected page (My eBay)
        let resp = self.client.get("https://www.ebay.co.uk/mye").header("Cookie", cookie_string).send().await?;
        
        if resp.status().is_success() {
            let html = resp.text().await?;
            // Check if we're actually logged in (look for sign-out link or user name)
            if html.contains("Sign out") || html.contains("My eBay") || !html.contains("Sign in") {
                info!("Session cookies valid — logged in");
                return Ok(true);
            } else {
                warn!("Session cookies appear invalid or expired");
                return Ok(false);
            }
        } else {
            warn!("Session cookies rejected by eBay (HTTP {})", resp.status());
            return Ok(false);
        }
    }

    pub async fn auction_info(&self, auction_id: &str) -> Result<Auction> {
        let url = self.config.auction_info_url(auction_id);
        let resp = self.client.get(&url).send().await?;

        if resp.status() == StatusCode::NOT_FOUND {
            anyhow::bail!("Auction {} not found on eBay", auction_id);
        }

        let html = resp.text().await?;
        let document = Html::parse_document(&html);

        // Extract fields using CSS selectors from ebay-com.conf
        let title = extract_meta_content(&document, "og:title").unwrap_or_default();
        let thumbnail_url = extract_meta_content(&document, "og:image").unwrap_or_default();

        let ending_at_str = extract_text(&document, ".vi-tm-left")
            .or_else(|| extract_text(&document, ".lable:contains('Ended:') + .u-flL"))
            .unwrap_or_default();

        let current_bid_str = extract_text(&document, "#prcIsum_bidPrice[itemprop=price]")
            .or_else(|| extract_text(&document, ".vi-VR-cvipPrice"));
        let buy_now_price_str = extract_text(&document, "#prcIsum[itemprop=price]");

        let bid_count_str = extract_text(&document, "#qty-test")
            .or_else(|| extract_text(&document, ".vi-VR-bid-lnk > span:first-child"))
            .unwrap_or_default();

        let location = extract_text(&document, ".iti-eu-bld-gry:not(#vi-acc-shpsToLbl-cnt)")
            .or_else(|| extract_text(&document, ".lable:contains('Item location:') + .u-flL"))
            .unwrap_or_default();

        let shipping_cost_str = extract_text(&document, "#fshippingCost");

        let seller_id = extract_text(&document, ".mbg-nw").unwrap_or_default();
        let feedback_str = extract_text(&document, ".mbg-l:not(.mbg-cardealer) > a").unwrap_or_default();
        let positive_pct_str = extract_text(&document, "#si-fb").unwrap_or_default();

        // Parse ending_at — try common eBay date formats
        let ending_at = parse_ebay_date(&ending_at_str).unwrap_or_else(Utc::now);
        let ended = ending_at < Utc::now();

        let current_bid = current_bid_str.as_deref().and_then(|s| Currency::parse(s).ok());
        let buy_now_price = buy_now_price_str.as_deref().and_then(|s| Currency::parse(s).ok());
        let bid_count = bid_count_str.trim().parse::<i32>().unwrap_or(0);

        let feedback = feedback_str.trim().parse::<i32>().unwrap_or(0);
        let positive_percentage = positive_pct_str.trim().parse::<f64>().unwrap_or(100.0);

        let shipping_cost = match shipping_cost_str.as_deref() {
            Some("FREE") => current_bid.clone().or(buy_now_price.clone())
                .map(|c| Currency { symbol: c.symbol, value: 0.0 })
                .unwrap_or(Currency::usd(0.0)),
            Some(s) => Currency::parse(s).unwrap_or(Currency::usd(0.0)),
            None => Currency::usd(0.0),
        };

        let default_currency = current_bid.as_ref().or(buy_now_price.as_ref())
            .map(|c| c.symbol.clone())
            .unwrap_or_else(|| "UNK".to_string());

        Ok(Auction {
            id: auction_id.to_string(),
            title,
            ending_at,
            ended,
            seller: Seller {
                id: seller_id,
                feedback,
                positive_percentage,
            },
            current_bid,
            bid_count,
            buy_now_price,
            location,
            shipping_cost,
            default_currency,
            thumbnail_url,
        })
    }

    pub async fn bid(&self, auction_id: &str, bid: &Currency, _quantity: i32) -> Result<String> {
        // Ensure we're logged in
        self.login().await?;

        let url = self.config.bid_form_url(auction_id, bid.value);
        let resp = self.client.get(&url).send().await?;
        let html = resp.text().await?;

        // Parse and extract everything we need from the document BEFORE any await.
        // scraper::Html is not Send (contains Rc/Cell), so it must not be held across await points.
        let (form_data, bid_error) = {
            let document = Html::parse_document(&html);

            // Check for error states
            if let Some(status) = check_bid_errors(&document) {
                warn!("Bid on {} failed: {}", auction_id, status);
                return Ok(status);
            }

            // Extract the bid confirmation form and submit it
            let review_selector = Selector::parse("#reviewbid")
                .map_err(|e| anyhow::anyhow!("Invalid selector: {}", e))?;

            let form_data = if let Some(form) = document.select(&review_selector).next() {
                let action = form.value().attr("action").unwrap_or("").to_string();
                // Collect all hidden inputs from the form
                let input_selector = Selector::parse("input[name]")
                    .map_err(|e| anyhow::anyhow!("Invalid selector: {}", e))?;
                let mut params: Vec<(String, String)> = Vec::new();
                for input in form.select(&input_selector) {
                    if let (Some(name), Some(value)) = (input.value().attr("name"), input.value().attr("value")) {
                        params.push((name.to_string(), value.to_string()));
                    }
                }
                Some((action, params))
            } else {
                None
            };

            // No review form found — check for error messages
            let bid_error = check_bid_errors(&document);

            (form_data, bid_error)
        }; // document dropped here

        if let Some((action, params)) = form_data {
            let param_refs: Vec<(&str, &str)> = params.iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();

            let confirm_resp = self.client.post(&action).form(&param_refs).send().await?;
            let confirm_html = confirm_resp.text().await?;

            // Check confirmation page for success/error
            if confirm_html.contains("you're currently the highest bidder")
                || confirm_html.contains("you're the high bidder")
                || confirm_html.contains("you're the first bidder") {
                info!("Bid on {} successful — winning", auction_id);
                return Ok("winning".to_string());
            }

            if confirm_html.contains("You've just been outbid") {
                return Ok("outbid".to_string());
            }

            warn!("Bid on {} completed with unknown status", auction_id);
            return Ok("unknown".to_string());
        }

        // No review form found — check for error messages
        if let Some(status) = bid_error {
            return Ok(status);
        }

        anyhow::bail!("Could not find bid confirmation form for auction {}", auction_id);
    }
}

fn extract_text(document: &Html, selector_str: &str) -> Option<String> {
    let selector = Selector::parse(selector_str).ok()?;
    document.select(&selector).next().map(|el| el.text().collect::<String>())
}

fn extract_meta_content(document: &Html, property: &str) -> Option<String> {
    let selector = Selector::parse(&format!("meta[property=\"{}\"]", property)).ok()?;
    document.select(&selector).next()
        .and_then(|el| el.value().attr("content").map(String::from))
}

fn parse_ebay_date(s: &str) -> Option<chrono::DateTime<Utc>> {
    // Try formats like "Dec 13, 2026 19:58:36 PST" or "Dec 13, 2026 19:58:36 UTC"
    let s = s.trim();

    // Try RFC 2822-like format
    if let Ok(dt) = chrono::DateTime::parse_from_str(s, "%b %d, %Y %H:%M:%S %Z") {
        return Some(dt.with_timezone(&Utc));
    }

    // Try without timezone
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, "%b %d, %Y %H:%M:%S") {
        return Some(Utc.from_utc_datetime(&dt));
    }

    None
}

fn check_bid_errors(document: &Html) -> Option<String> {
    // Check for common error patterns from ebay-com.conf
    let body_text = document.root_element().text().collect::<String>();

    if body_text.contains("Enter") && body_text.contains("or more") {
        return Some("too_low".to_string());
    }
    if body_text.contains("Bidding has ended on this item") {
        return Some("ended".to_string());
    }
    if body_text.contains("To enter a higher maximum bid, please enter more than") {
        return Some("too_low_self".to_string());
    }
    if body_text.contains("Invalid Item") {
        return Some("auction_gone".to_string());
    }
    if body_text.contains("Sign in") && document.select(&Selector::parse("head > title").ok()?).next().is_some() {
        // Check if it's a sign-in redirect
        let title = extract_text(document, "head > title").unwrap_or_default();
        if title.contains("Sign in") {
            return Some("cant_sign_in".to_string());
        }
    }

    None
}