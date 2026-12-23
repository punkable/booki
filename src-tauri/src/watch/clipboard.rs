//! Recovery sampling that complements WM_CLIPBOARDUPDATE: slow while Windows
//! announces copies, once a second if that registration failed.
use crate::clipboard::{clip_enforce_current_policy, clip_sample, clipboard_feature_active};
use crate::{config, win};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// What passed the person's limit of days leaves even if nothing is copied.
const TIDY: Duration = Duration::from_secs(3600);

pub(super) fn run() {
    let mut looks: u8 = 0;
    let mut tidied = Instant::now();
    let mut active = clipboard_feature_active(&config::snapshot());
    loop {
        let announced = win::system_events::CLIPBOARD.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(match (active, announced) {
            (false, _) => 5000,
            (true, true) => 30_000,
            (true, false) => 1000,
        }));
        looks = looks.wrapping_add(1);
        if !active || announced || looks.is_multiple_of(3) {
            active = clipboard_feature_active(&config::snapshot());
        }
        if active {
            clip_sample();
            if tidied.elapsed() > TIDY {
                tidied = Instant::now();
                clip_enforce_current_policy();
            }
        }
    }
}
