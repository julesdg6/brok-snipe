use axum::{extract::{Path, State}, http::StatusCode, Json};
use std::sync::Arc;

use crate::ebay::client::EbayClient;
use crate::models::currency::Currency;
use crate::snipe::manager::SnipeManager;
use serde::Deserialize;

#[derive(Clone)]
pub struct AppState {
    pub ebay: Arc<EbayClient>,
    pub manager: Arc<SnipeManager>,
}

#[derive(Deserialize)]
pub struct CreateSnipeRequest {
    pub bid: f64,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "default_quantity")]
    pub quantity: i32,
}

fn default_quantity() -> i32 { 1 }

pub async fn list_snipes(
    State(state): State<AppState>,
) -> Json<Vec<crate::models::snipe::SnipeInfo>> {
    let snipes = state.manager.list_snipes().await;
    Json(snipes)
}

pub async fn get_auction_info(
    Path(auction_id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<crate::models::auction::Auction>, (StatusCode, String)> {
    match state.ebay.auction_info(&auction_id).await {
        Ok(auction) => Ok(Json(auction)),
        Err(e) => {
            let msg = format!("{}", e);
            if msg.contains("not found") {
                Err((StatusCode::NOT_FOUND, msg))
            } else {
                Err((StatusCode::BAD_GATEWAY, msg))
            }
        }
    }
}

pub async fn get_snipe(
    Path(auction_id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<crate::models::snipe::SnipeInfo>, (StatusCode, String)> {
    match state.manager.get_snipe(&auction_id).await {
        Some(snipe) => Ok(Json(snipe)),
        None => Err((StatusCode::NOT_FOUND, "No snipe was defined for this auction yet.".to_string())),
    }
}

pub async fn create_snipe(
    Path(auction_id): Path<String>,
    State(state): State<AppState>,
    Json(req): Json<CreateSnipeRequest>,
) -> Result<Json<crate::models::snipe::SnipeInfo>, (StatusCode, String)> {
    let bid = Currency::usd(req.bid);
    let description = req.description.unwrap_or_default();

    match state.manager.schedule_snipe(&auction_id, bid, description, req.quantity, None).await {
        Ok(info) => Ok(Json(info)),
        Err(e) => {
            let msg = format!("{}", e);
            if msg.contains("already ended") {
                Err((StatusCode::BAD_REQUEST, msg))
            } else {
                Err((StatusCode::INTERNAL_SERVER_ERROR, msg))
            }
        }
    }
}

pub async fn delete_snipe(
    Path(auction_id): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<crate::models::snipe::SnipeInfo>, (StatusCode, String)> {
    // Get the snipe before cancelling so we can return it
    let snipe = state.manager.get_snipe(&auction_id).await;
    match snipe {
        Some(s) => {
            if let Err(e) = state.manager.cancel_snipe(&auction_id).await {
                Err((StatusCode::INTERNAL_SERVER_ERROR, format!("{}", e)))
            } else {
                Ok(Json(s))
            }
        }
        None => Err((StatusCode::NOT_FOUND, "No snipe was defined for this auction yet.".to_string())),
    }
}