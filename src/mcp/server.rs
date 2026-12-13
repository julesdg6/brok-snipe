use rmcp::{
    ErrorData as McpError, ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars, tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::ebay::client::EbayClient;
use crate::models::currency::Currency;
use crate::snipe::manager::SnipeManager;

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SnipeResult {
    pub auction_id: String,
    pub description: String,
    pub bid: f64,
    pub quantity: i32,
    pub snipe_time: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetAuctionArgs {
    /// The eBay auction item ID
    pub auction_id: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ScheduleSnipeArgs {
    /// The eBay auction item ID
    pub auction_id: String,
    /// Bid amount in USD
    pub bid: f64,
    /// Optional description for the snipe
    #[serde(default)]
    pub description: Option<String>,
    /// Quantity (default 1)
    #[serde(default = "default_qty")]
    pub quantity: i32,
}

fn default_qty() -> i32 { 1 }

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CancelSnipeArgs {
    /// The eBay auction item ID
    pub auction_id: String,
}

#[derive(Clone)]
pub struct BrokSnipeMcp {
    ebay: Arc<EbayClient>,
    manager: Arc<SnipeManager>,
    #[allow(dead_code)] // Required by #[tool_router] macro pattern
    tool_router: ToolRouter<BrokSnipeMcp>,
}

#[tool_router]
impl BrokSnipeMcp {
    pub fn new(ebay: Arc<EbayClient>, manager: Arc<SnipeManager>) -> Self {
        Self {
            ebay,
            manager,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(description = "List all currently scheduled snipes")]
    async fn list_snipes(&self) -> Result<CallToolResult, McpError> {
        let snipes = self.manager.list_snipes().await;
        let results: Vec<SnipeResult> = snipes.iter().map(|s| SnipeResult {
            auction_id: s.auction_id.clone(),
            description: s.description.clone(),
            bid: s.bid.value,
            quantity: s.quantity,
            snipe_time: s.snipe_time.map(|t| t.to_rfc3339()),
        }).collect();

        Ok(CallToolResult::success(vec![ContentBlock::text(
            serde_json::to_string_pretty(&results).unwrap_or_else(|_| "[]".to_string())
        )]))
    }

    #[tool(description = "Get auction information from eBay (title, price, seller, ending time)")]
    async fn get_auction_info(
        &self,
        Parameters(args): Parameters<GetAuctionArgs>,
    ) -> Result<CallToolResult, McpError> {
        match self.ebay.auction_info(&args.auction_id).await {
            Ok(auction) => Ok(CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&auction).unwrap_or_default()
            )])),
            Err(e) => Ok(CallToolResult::error(vec![ContentBlock::text(
                format!("Failed to get auction info: {}", e)
            )])),
        }
    }

    #[tool(description = "Schedule a snipe (bid) on an eBay auction")]
    async fn schedule_snipe(
        &self,
        Parameters(args): Parameters<ScheduleSnipeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let bid = Currency::usd(args.bid);
        let description = args.description.unwrap_or_default();

        match self.manager.schedule_snipe(
            &args.auction_id,
            bid,
            description,
            args.quantity,
            None,
        ).await {
            Ok(info) => Ok(CallToolResult::success(vec![ContentBlock::text(
                format!("Snipe scheduled for auction {} at {:?}", info.auction_id, info.snipe_time)
            )])),
            Err(e) => Ok(CallToolResult::error(vec![ContentBlock::text(
                format!("Failed to schedule snipe: {}", e)
            )])),
        }
    }

    #[tool(description = "Cancel a scheduled snipe")]
    async fn cancel_snipe(
        &self,
        Parameters(args): Parameters<CancelSnipeArgs>,
    ) -> Result<CallToolResult, McpError> {
        match self.manager.cancel_snipe(&args.auction_id).await {
            Ok(_) => Ok(CallToolResult::success(vec![ContentBlock::text(
                format!("Snipe cancelled for auction {}", args.auction_id)
            )])),
            Err(e) => Ok(CallToolResult::error(vec![ContentBlock::text(
                format!("Failed to cancel snipe: {}", e)
            )])),
        }
    }
}

#[tool_handler]
impl ServerHandler for BrokSnipeMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .build(),
        )
        .with_server_info(Implementation::from_build_env())
        .with_instructions("Brok-Snipe: eBay auction sniping service. Tools: list_snipes, get_auction_info, schedule_snipe, cancel_snipe.".to_string())
    }
}