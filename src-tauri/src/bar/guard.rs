//! What if drawing the bar brings Booki down (a broken graphics driver)? It
//! would come down again each time it is opened. So every start is written
//! down until the bar has lasted a while, and after a few that did not last it
//! is drawn with the processor, which no driver can break.
use crate::config;
use std::path::PathBuf;
use std::time::Duration;

/// So many starts in a row that did not last.
const TRIES: u32 = 3;
#[cfg(windows)]
const LASTS: Duration = Duration::from_secs(15);
/// Then the card is tried once more: its driver may be another one.
const AGAIN: Duration = Duration::from_secs(3 * 24 * 60 * 60);

fn file() -> PathBuf {
    config::config_dir().join("bar-starts.txt")
}

/// The number of this try, or None when there were enough lately.
fn next(kept: Option<&str>, age: Duration) -> Option<u32> {
    let before = kept.and_then(|text| text.trim().parse().ok()).unwrap_or(0);
    if before >= TRIES {
        return (age > AGAIN).then_some(TRIES);
    }
    Some(before + 1)
}

/// Write this start down. True when the last ones did not last.
#[cfg(windows)]
pub(super) fn fragile() -> bool {
    let kept = std::fs::read_to_string(file()).ok();
    let when = std::fs::metadata(file())
        .and_then(|file| file.modified())
        .ok();
    let age = when.and_then(|at| at.elapsed().ok()).unwrap_or_default();
    let Some(count) = next(kept.as_deref(), age) else {
        log::error!("The bar did not last {TRIES} times in a row: it is drawn without the card");
        return true;
    };
    let _ = crate::snapshot::write_bytes(&file(), count.to_string().as_bytes());
    std::thread::spawn(|| {
        std::thread::sleep(LASTS);
        lasted();
    });
    false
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
        let next = |kept| next(kept, Duration::from_secs(60));
        assert_eq!(next(None), Some(1));
        assert_eq!(next(Some("1")), Some(2));
        assert_eq!(next(Some("2\n")), Some(3));
        assert_eq!(next(Some("3")), None);
        assert_eq!(next(Some("not a number")), Some(1));
        // Days later, once; if that one does not last either, it waits again.
        assert_eq!(super::next(Some("3"), AGAIN * 2), Some(3));
    }
}
