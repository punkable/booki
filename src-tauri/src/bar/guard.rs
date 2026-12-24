//! What if drawing the bar brings Booki down (a broken graphics driver)? It
//! would come down again each time it is opened. So every start is written
//! down until the bar has lasted a while, and after a few that did not last it
//! is drawn with the processor, which no driver can break.
use crate::config;
use std::path::PathBuf;

/// So many starts in a row that did not last.
const TRIES: u32 = 3;
#[cfg(windows)]
const LASTS: std::time::Duration = std::time::Duration::from_secs(15);

fn file() -> PathBuf {
    config::config_dir().join("bar-starts.txt")
}

/// The number of this try, or None when there were enough.
fn next(kept: Option<&str>) -> Option<u32> {
    let before = kept.and_then(|text| text.trim().parse().ok()).unwrap_or(0);
    (before < TRIES).then_some(before + 1)
}

/// Write this start down. True when the last ones did not last.
#[cfg(windows)]
pub(super) fn fragile() -> bool {
    let kept = std::fs::read_to_string(file()).ok();
    let now = next(kept.as_deref());
    if now.is_none() {
        log::error!("The bar did not last {TRIES} times in a row: it is drawn without the card");
    }
    let count = now.unwrap_or(TRIES);
    let _ = crate::snapshot::write_bytes(&file(), count.to_string().as_bytes());
    if now.is_some() {
        std::thread::spawn(|| {
            std::thread::sleep(LASTS);
            lasted();
        });
    }
    now.is_none()
}

/// It is well, or Booki was closed on purpose.
pub(crate) fn lasted() {
    let _ = std::fs::remove_file(file());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_a_few_starts_that_did_not_last_it_is_not_tried() {
        assert_eq!(next(None), Some(1));
        assert_eq!(next(Some("1")), Some(2));
        assert_eq!(next(Some("2\n")), Some(3));
        assert_eq!(next(Some("3")), None);
        assert_eq!(next(Some("not a number")), Some(1));
    }
}
