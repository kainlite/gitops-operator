use crate::traits::NotificationSender;
use anyhow::{Context, Result};
use async_trait::async_trait;
use std::time::Duration;
use tracing::warn;

#[tracing::instrument(name = "send", skip(endpoint), fields())]
pub async fn send(message: &str, endpoint: Option<&str>) -> Result<reqwest::Response> {
    let Some(endpoint) = endpoint else {
        warn!("No endpoint provided for sending notifications");
        anyhow::bail!("No notification endpoint configured");
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;

    // The webhook URL is itself a credential; keep it out of logged errors.
    client
        .post(endpoint)
        .json(&serde_json::json!({ "text": message }))
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .context("Failed to reach the notification endpoint")
}

/// HTTP-based implementation of NotificationSender
#[derive(Clone)]
pub struct HttpNotificationSender;

impl HttpNotificationSender {
    pub fn new() -> Self {
        Self
    }
}

impl Default for HttpNotificationSender {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl NotificationSender for HttpNotificationSender {
    async fn send(&self, message: &str, endpoint: &str) -> Result<()> {
        send(message, Some(endpoint))
            .await?
            .error_for_status()
            .map_err(reqwest::Error::without_url)
            .context("Notification endpoint rejected the message")?;
        Ok(())
    }
}
