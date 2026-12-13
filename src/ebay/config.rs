pub struct EbayConfig {
    pub username: String,
    pub password: String,
    #[allow(dead_code)] // Reserved for multi-site support (ebay.co.uk, etc.)
    pub site: String,
    pub auction_info_url_template: String,
    pub bid_form_url_template: String,
    pub login_url: String,
}

impl Default for EbayConfig {
    fn default() -> Self {
        EbayConfig {
            username: String::new(),
            password: String::new(),
            site: "ebay.com".to_string(),
            auction_info_url_template: "http://cgi.ebay.com/ws/eBayISAPI.dll?ViewItem&item={auctionId}".to_string(),
            bid_form_url_template: "http://offer.ebay.com/ws/eBayISAPI.dll?MfcISAPICommand=MakeBid&co_partnerid=&item={auctionId}&fb=2&item=&maxbid={bidValue}".to_string(),
            login_url: "https://signin.ebay.com/ws2/eBayISAPI.dll?SignIn".to_string(),
        }
    }
}

impl EbayConfig {
    pub fn from_env() -> Self {
        let mut config = EbayConfig::default();
        if let Ok(u) = std::env::var("EBAY_USERNAME") {
            config.username = u;
        }
        if let Ok(p) = std::env::var("EBAY_PASSWORD") {
            config.password = p;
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