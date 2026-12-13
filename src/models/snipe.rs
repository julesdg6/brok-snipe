use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use super::currency::Currency;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnipeInfo {
    pub auction_id: String,
    pub description: String,
    pub bid: Currency,
    pub quantity: i32,
    pub snipe_time: Option<DateTime<Utc>>,
}