use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, warn};

use crate::ebay::client::EbayClient;
use crate::models::currency::Currency;
use crate::models::snipe::SnipeInfo;
use super::scheduler::{Scheduler, SchedulerConfig};

pub struct SnipeManager {
    snipes: Arc<RwLock<HashMap<String, ScheduledSnipe>>>,
    snipes_file: PathBuf,
    ebay: Arc<EbayClient>,
    scheduler: Scheduler,
}

struct ScheduledSnipe {
    info: SnipeInfo,
    _handle: Option<tokio::task::JoinHandle<()>>,
}

impl SnipeManager {
    pub fn new(
        snipes_file: PathBuf,
        ebay: Arc<EbayClient>,
        scheduler_config: SchedulerConfig,
    ) -> Self {
        SnipeManager {
            snipes: Arc::new(RwLock::new(HashMap::new())),
            snipes_file,
            ebay,
            scheduler: Scheduler::new(scheduler_config),
        }
    }

    pub async fn load_from_file(&self) -> Result<()> {
        if !self.snipes_file.exists() {
            info!("No snipe data file found at {:?}", self.snipes_file);
            return Ok(());
        }

        let content = tokio::fs::read_to_string(&self.snipes_file).await?;
        let snipe_list: Vec<SnipeInfo> = serde_json::from_str(&content)
            .context("Failed to parse snipes file")?;

        let mut snipes = self.snipes.write().await;
        for info in snipe_list {
            info!("Loading snipe for auction {}", info.auction_id);
            // Re-activate the snipe (schedule the timer)
            let handle = self.activate_snipe(info.clone()).await?;
            snipes.insert(info.auction_id.clone(), ScheduledSnipe {
                info,
                _handle: Some(handle),
            });
        }

        Ok(())
    }

    pub async fn save_to_file(&self) -> Result<()> {
        let snipes = self.snipes.read().await;
        let snipe_list: Vec<&SnipeInfo> = snipes.values().map(|s| &s.info).collect();
        let json = serde_json::to_string_pretty(&snipe_list)?;

        // Ensure parent directory exists
        if let Some(parent) = self.snipes_file.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        tokio::fs::write(&self.snipes_file, json).await?;
        Ok(())
    }

    pub async fn list_snipes(&self) -> Vec<SnipeInfo> {
        let snipes = self.snipes.read().await;
        snipes.values().map(|s| s.info.clone()).collect()
    }

    pub async fn get_snipe(&self, auction_id: &str) -> Option<SnipeInfo> {
        let snipes = self.snipes.read().await;
        snipes.get(auction_id).map(|s| s.info.clone())
    }

    pub async fn schedule_snipe(
        &self,
        auction_id: &str,
        bid: Currency,
        description: String,
        quantity: i32,
        hint_time: Option<DateTime<Utc>>,
    ) -> Result<SnipeInfo> {
        // Fetch auction info to get end time
        let auction = self.ebay.auction_info(auction_id).await?;

        if auction.ended {
            anyhow::bail!("The auction has already ended");
        }

        let snipe_time = self.scheduler.snipe_time_for(auction.ending_at, hint_time)
            .context("Could not calculate snipe time")?;

        let info = SnipeInfo {
            auction_id: auction_id.to_string(),
            description,
            bid,
            quantity,
            snipe_time: Some(snipe_time),
        };

        // Cancel existing snipe for this auction if any
        self.cancel_snipe(auction_id).await?;

        // Activate the new snipe
        let handle = self.activate_snipe(info.clone()).await?;

        let mut snipes = self.snipes.write().await;
        snipes.insert(auction_id.to_string(), ScheduledSnipe {
            info: info.clone(),
            _handle: Some(handle),
        });
        drop(snipes);

        self.save_to_file().await?;
        info!("Scheduled snipe for auction {} at {:?}", auction_id, snipe_time);

        Ok(info)
    }

    pub async fn cancel_snipe(&self, auction_id: &str) -> Result<()> {
        let mut snipes = self.snipes.write().await;
        if let Some(snipe) = snipes.remove(auction_id) {
            if let Some(handle) = snipe._handle {
                handle.abort();
            }
            info!("Cancelled snipe for auction {}", auction_id);
            drop(snipes);
            self.save_to_file().await?;
        }
        Ok(())
    }

    async fn activate_snipe(&self, info: SnipeInfo) -> Result<tokio::task::JoinHandle<()>> {
        let ebay = self.ebay.clone();
        let auction_id = info.auction_id.clone();
        let bid = info.bid.clone();
        let quantity = info.quantity;
        let snipe_time = info.snipe_time.unwrap_or_else(Utc::now);

        let handle = tokio::spawn(async move {
            // Wait until snipe time
            let now = Utc::now();
            if snipe_time > now {
                let duration = snipe_time - now;
                tokio::time::sleep(duration.to_std().unwrap_or(std::time::Duration::from_secs(1))).await;
            }

            // Execute the bid
            info!("Executing snipe for auction {}", auction_id);
            match ebay.bid(&auction_id, &bid, quantity).await {
                Ok(status) => {
                    if status == "winning" || status == "self_win" {
                        info!("Snipe {} completed successfully — {}", auction_id, status);
                    } else {
                        warn!("Snipe {} completed with status: {}", auction_id, status);
                    }
                }
                Err(e) => {
                    warn!("Snipe {} failed: {}", auction_id, e);
                }
            }

            // Remove from active snipes and save
            // (The manager will handle cleanup via the cancel path)
        });

        Ok(handle)
    }
}