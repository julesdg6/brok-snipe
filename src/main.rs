use axum::{
    routing::get,
    Router,
    response::Html,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::services::ServeDir;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod models;
mod ebay;
mod snipe;
mod api;
mod mcp;

use api::handlers::AppState;
use ebay::client::EbayClient;
use ebay::config::EbayConfig;
use snipe::manager::SnipeManager;
use snipe::scheduler::SchedulerConfig;
use mcp::server::BrokSnipeMcp;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize logging
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "info,brok_snipe=debug".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Load configuration
    let ebay_config = EbayConfig::from_env();
    let port: u16 = std::env::var("BROK_SNIPER_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3647);
    let data_dir = std::env::var("BROK_SNIPER_DATA_DIR")
        .unwrap_or_else(|_| "/appdata".to_string());
    let snipes_file = std::path::PathBuf::from(&data_dir).join("snipes.json");

    // Create eBay client
    let ebay = Arc::new(EbayClient::new(ebay_config)?);

    // Login to eBay (non-fatal if it fails — bidding won't work but UI/API still usable)
    match ebay.login().await {
        Ok(true) => tracing::info!("eBay login successful"),
        Ok(false) => tracing::warn!("eBay login failed: invalid credentials. Bidding will not work."),
        Err(e) => tracing::warn!("eBay login error: {}. Bidding will not work.", e),
    }

    // Create snipe manager
    let scheduler_config = SchedulerConfig::default();
    let manager = Arc::new(SnipeManager::new(snipes_file, ebay.clone(), scheduler_config));

    // Load existing snipes from file
    manager.load_from_file().await?;

    // Create MCP server instance
    let mcp_server = BrokSnipeMcp::new(ebay.clone(), manager.clone());

    // Build axum router with unified state
    let state = AppState {
        ebay: ebay.clone(),
        manager: manager.clone(),
    };

    let app = Router::new()
        // REST API routes
        .route("/snipes", get(api::handlers::list_snipes))
        .route("/auction/{id}", get(api::handlers::get_auction_info))
        .route("/auction/{id}/snipe", get(api::handlers::get_snipe))
        .route("/auction/{id}/snipe", axum::routing::post(api::handlers::create_snipe))
        .route("/auction/{id}/snipe", axum::routing::delete(api::handlers::delete_snipe))
        // MCP endpoint (streamable HTTP)
        .route_service("/mcp", rmcp::transport::streamable_http_server::StreamableHttpService::new(
            move || Ok(mcp_server.clone()),
            rmcp::transport::streamable_http_server::session::local::LocalSessionManager::default().into(),
            rmcp::transport::streamable_http_server::StreamableHttpServerConfig::default(),
        ))
        // Static files
        .nest_service("/static", ServeDir::new("web/static"))
        // Root serves index.html
        .route("/", get(|| async { Html(include_str!("../web/static/index.html")) }))
        // Shared state
        .with_state(state)
        .layer(tower_http::cors::CorsLayer::permissive());

    // Bind and serve
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("Brok-Snipe listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}