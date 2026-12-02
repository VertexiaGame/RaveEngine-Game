use bevy::prelude::*;
use discord_rich_presence::{
    DiscordIpc, DiscordIpcClient,
    activity::{Activity, Button, Timestamps},
};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CLIENT_ID: Option<&str> = option_env!("VERTIGO_DISCORD_CLIENT_ID");

const NAME: &str = "VERTEXIA Studio";
const DETAILS: &str = "Building something big";
const BUTTON_LABEL: &str = "Play VERTEXIA";

const RETRY_INTERVAL: Duration = Duration::from_secs(15);

fn normalize_client_id(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

fn build_activity(play_url: &str, started: i64) -> Activity<'static> {
    let activity = Activity::new()
        .name(NAME)
        .details(DETAILS)
        .buttons(vec![Button::new(BUTTON_LABEL, play_url.to_owned())]);
    if started > 0 {
        activity.timestamps(Timestamps::new().start(started))
    } else {
        activity
    }
}

#[derive(Resource)]
pub struct DiscordPresence {
    client: Mutex<Option<DiscordIpcClient>>,
    client_id: Option<String>,
    next_retry: Option<Instant>,
    sent: bool,
    started: i64,
}

impl Default for DiscordPresence {
    fn default() -> Self {
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or_default();
        Self {
            client: Mutex::new(None),
            client_id: normalize_client_id(CLIENT_ID),
            next_retry: None,
            sent: false,
            started,
        }
    }
}

pub(crate) fn tick_discord_presence(mut presence: ResMut<DiscordPresence>) {
    let Some(client_id) = presence.client_id.clone() else {
        return;
    };
    if presence.next_retry.is_some_and(|t| Instant::now() < t) {
        return;
    }

    let connected = presence
        .client
        .lock()
        .map(|client| client.is_some())
        .unwrap_or(false);
    if !connected {
        let mut client = DiscordIpcClient::new(client_id);
        if let Err(e) = client.connect() {
            debug!("Discord presence unavailable ({e}); retrying later");
            presence.next_retry = Some(Instant::now() + RETRY_INTERVAL);
            return;
        }
        info!("Discord presence connected");
        if let Ok(mut slot) = presence.client.lock() {
            *slot = Some(client);
        }
        presence.sent = false;
        presence.next_retry = None;
    }

    if presence.sent {
        return;
    }

    let activity = build_activity(&crate::studio::auth::website_base(), presence.started);
    let (had_client, send_error): (bool, Option<String>) = match presence.client.lock() {
        Ok(mut slot) => match slot.as_mut() {
            Some(client) => match client.set_activity(activity) {
                Ok(()) => (true, None),
                Err(e) => {
                    *slot = None;
                    (true, Some(e.to_string()))
                }
            },
            None => (false, None),
        },
        Err(_) => (false, None),
    };
    if !had_client {
        presence.next_retry = Some(Instant::now() + RETRY_INTERVAL);
        return;
    }
    if let Some(e) = send_error {
        warn!("Discord presence update failed ({e}); will retry");
        presence.next_retry = Some(Instant::now() + RETRY_INTERVAL);
        return;
    }
    info!("Discord presence live: {NAME} - {DETAILS}");
    presence.sent = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_carries_studio_identity() {
        let json =
            serde_json::to_value(build_activity("http://127.0.0.1:3000", 1_700_000_000)).unwrap();
        assert_eq!(json["name"], NAME);
        assert_eq!(json["details"], DETAILS);
        assert_eq!(json["buttons"][0]["label"], BUTTON_LABEL);
        assert_eq!(json["buttons"][0]["url"], "http://127.0.0.1:3000");
        assert_eq!(json["timestamps"]["start"], 1_700_000_000);
    }

    #[test]
    fn activity_skips_timestamp_when_unset() {
        let json = serde_json::to_value(build_activity("https://example.com/x", 0)).unwrap();
        assert_eq!(json["buttons"][0]["url"], "https://example.com/x");
        assert!(json.get("timestamps").is_none());
    }

    #[test]
    fn blank_client_id_stays_disabled() {
        assert_eq!(normalize_client_id(None), None);
        assert_eq!(normalize_client_id(Some("")), None);
        assert_eq!(normalize_client_id(Some("   ")), None);
        assert_eq!(
            normalize_client_id(Some("123456789012345678")),
            Some("123456789012345678".to_owned())
        );
    }
}
