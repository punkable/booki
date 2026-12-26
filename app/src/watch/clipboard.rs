//! Recovery sampling that complements WM_CLIPBOARDUPDATE: slow while Windows
//! announces copies, once a second if that registration failed.
use crate::clipboard::{clip_enforce_current_policy, clip_sample, clipboard_feature_active};
use crate::{config, win};
use std::sync::atomic::Ordering;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

/// What passed the person's limit of days leaves even if nothing is copied.
const TIDY: Duration = Duration::from_secs(3600);

pub(super) fn run() {
    let changes = config::changes();
    let mut tidied = Instant::now();
    loop {
        // With the history off there is nothing to look at until it is on.
        if !clipboard_feature_active(&config::snapshot()) {
            if changes.recv().is_err() {
                return;
            }
            continue;
        }
        let announced = win::system_events::CLIPBOARD.load(Ordering::Relaxed);
        let wait = Duration::from_secs(if announced { 30 } else { 1 });
        match changes.recv_timeout(wait) {
            Ok(()) => continue,
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        clip_sample();
        if tidied.elapsed() > TIDY {
            tidied = Instant::now();
            clip_enforce_current_policy();
        }
    }
}
