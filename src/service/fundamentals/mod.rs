//! The fundamentals service the app runs: `degenview_fundamentals` over the app's transport
//! (which follows the proxy setting) and the saved Alpaca keys. One per process, so that clearing
//! the cache and saving keys reach it from wherever they happen.

#[cfg(test)]
mod tests;
mod transport;

use crate::service::keychain::api_keys;
use degenview_fundamentals::{AlpacaCredentials, AlpacaKeys, Config, Fundamentals, SystemClock};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

static RUNNING: OnceLock<Fundamentals> = OnceLock::new();

struct SavedKeys;

impl AlpacaCredentials for SavedKeys {
    fn keys(&self) -> Option<AlpacaKeys> {
        api_keys::alpaca_credentials().map(|(key_id, secret)| AlpacaKeys { key_id, secret })
    }
}

/// Starts the service with its cache in `directory`, or returns the one already running, whose
/// directory and `on_change` stay as they were.
pub fn start(directory: PathBuf, on_change: Arc<dyn Fn() + Send + Sync>) -> Fundamentals {
    RUNNING
        .get_or_init(|| {
            Fundamentals::new(Config {
                cache_dir: directory,
                transport: Arc::new(transport::NetTransport),
                alpaca: Arc::new(SavedKeys),
                clock: Arc::new(SystemClock),
                on_change,
            })
        })
        .clone()
}

/// The saved keys changed: what failed for want of good ones may be asked again.
pub fn keys_changed() {
    if let Some(service) = RUNNING.get() {
        service.retry();
    }
}

/// Deletes the service's cache and forgets what it holds. A service never started has neither.
/// Returns whether anything could not be deleted.
pub fn clear() -> bool {
    RUNNING
        .get()
        .is_some_and(|service| service.clear().is_err())
}
