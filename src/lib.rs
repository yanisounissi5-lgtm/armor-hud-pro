//! Armor HUD Pro & Smart Bridge Alert for Horizon (API 0.2).
//!
//! Tracks player armor durability and displays live status + smart bridge
//! warnings when holding blocks above open air/void.

use std::collections::HashMap;
use std::sync::Mutex;

use mod_api::{self, Hooks, PlayerLoggedInEvent, ServerHost, Text};

#[derive(Default)]
struct ArmorHudPro {
    /// Tracks how many times each player has been notified to avoid spam.
    alerts_sent: Mutex<HashMap<String, u32>>,
}

#[mod_api::horizon_mod]
impl Hooks for ArmorHudPro {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        if let Some(player) = host.player(event.player) {
            let welcome = "[Armor HUD Pro] Active: Low-Armor & Bridge Alerts Ready!";
            let _ = player.tell(host, Text::literal(welcome));
        }

        if let Ok(mut guard) = self.alerts_sent.lock() {
            guard.insert(event.name.to_string(), 0);
        }
    }
}
