use laravel::http::client;
use serde_json::{Value, json};

use crate::config::services::Discord;

/// The PHP app's `DiscordWebhook::sendEmbed`: posts a message with one embed to the organizers'
/// Discord channel. It does nothing when `DISCORD_WEBHOOK_URL` is blank, and a failed post is
/// logged and swallowed so an alert never fails the request that raised it.
pub async fn send_embed(content: &str, embed: Value) {
    let config = laravel::config();
    let url = config.section::<Discord>().webhook_url.as_deref().map(str::trim);
    let Some(url) = url.filter(|url| !url.is_empty()) else {
        return;
    };

    let payload = json!({ "content": content, "embeds": [embed] });

    if let Err(error) = client::post(url).json(payload).await {
        tracing::warn!("Discord webhook failed: {error}");
    }
}
