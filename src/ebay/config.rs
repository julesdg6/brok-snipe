pub struct EbayConfig {
    pub username: String,
    pub password: String,
    #[allow(dead_code)] // Reserved for multi-site support (ebay.co.uk, etc.)
    pub site: String,
    pub auction_info_url_template: String,
    pub bid_form_url_template: String,
    pub login_url: String,
    /// Optional: pre-existing session cookies (e.g. "shs=***; ds2=***")
    /// If set, skips username/password login and uses these directly.
    pub session_cookies: Option<String>,
}

impl Default for EbayConfig {
    fn default() -> Self {
        EbayConfig {
            username: String::new(),
            password: String::new(),
            site: "ebay.co.uk".to_string(),
            auction_info_url_template: "http://cgi.ebay.co.uk/ws/eBayISAPI.dll?ViewItem&item={auctionId}".to_string(),
            bid_form_url_template: "http://offer.ebay.co.uk/ws/eBayISAPI.dll?MfcISAPICommand=MakeBid&co_partnerid=&item={auctionId}&fb=2&item=&maxbid={bidValue}".to_string(),
            login_url: "https://signin.ebay.co.uk/signin/".to_string(),
            session_cookies: None,
        }
    }
}

impl EbayConfig {
    pub fn from_env() -> Self {
        let mut config = EbayConfig::default();
        
        // Allow site override via EBAY_SITE env var (ebay.com or ebay.co.uk)
        if let Ok(site) = std::env::var("EBAY_SITE") {
            config.site = site.clone();
            // Update URLs based on site
            match site.as_str() {
                "ebay.com" => {
                    config.auction_info_url_template = "http://cgi.ebay.com/ws/eBayISAPI.dll?ViewItem&item={auctionId}".to_string();
                    config.bid_form_url_template = "http://offer.ebay.com/ws/eBayISAPI.dll?MfcISAPICommand=MakeBid&co_partnerid=&item={auctionId}&fb=2&item=&maxbid={bidValue}".to_string();
                    config.login_url = "https://signin.ebay.com/signin/".to_string();
                }
                _ => { // default to ebay.co.uk
                    config.auction_info_url_template = "http://cgi.ebay.co.uk/ws/eBayISAPI.dll?ViewItem&item={auctionId}".to_string();
                    config.bid_form_url_template = "http://offer.ebay.co.uk/ws/eBayISAPI.dll?MfcISAPICommand=MakeBid&co_partnerid=&item={auctionId}&fb=2&item=&maxbid={bidValue}".to_string();
                    config.login_url = "https://signin.ebay.co.uk/signin/".to_string();
                }
            }
        }
        
        if let Ok(u) = std::env::var("EBAY_USERNAME") {
            config.username = u;
        }
        if let Ok(p) = std::env::var("EBAY_PASSWORD") {
            config.password = p;
        }
        if let Ok(c) = std::env::var("EBAY_SESSION_COOKIES") {
            config.session_cookies = Some(c);
        }
        config
    }

    pub fn auction_info_url(&self, auction_id: &str) -> String {
        self.auction_info_url_template.replace("{auctionId}", auction_id)
    }

    pub fn bid_form_url(&self, auction_id: &str, bid_value: f64) -> String {
        self.bid_form_url_template
            .replace("{auctionId}", auction_id)
            .replace("{bidValue}", &bid_value.to_string())
    }
}