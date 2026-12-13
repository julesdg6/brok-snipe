use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use super::currency::Currency;
use super::seller::Seller;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Auction {
    pub id: String,
    pub title: String,
    pub ending_at: DateTime<Utc>,
    pub ended: bool,
    pub seller: Seller,
    pub current_bid: Option<Currency>,
    pub bid_count: i32,
    pub buy_now_price: Option<Currency>,
    pub location: String,
    pub shipping_cost: Currency,
    pub default_currency: String,
    pub thumbnail_url: String,
}