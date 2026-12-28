//! What Booki writes down of its day: one file, and the one before it.
use log::{LevelFilter, Log, Metadata, Record};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// It can never grow without end.
const MOST: u64 = 1_000_000;

struct Diary {
    file: Mutex<Option<(File, u64)>>,
}

fn place() -> Option<PathBuf> {
    let folder = dirs::data_local_dir()?.join(super::ID).join("logs");
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder.join(format!("{}.log", super::NAME)))
}

fn open() -> Option<(File, u64)> {
    let place = place()?;
    if std::fs::metadata(&place).is_ok_and(|file| file.len() > MOST) {
        let _ = std::fs::rename(&place, place.with_extension("old.log"));
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(place)
        .ok()?;
    let size = file.metadata().ok()?.len();
    Some((file, size))
}

/// "[2026-12-24][19:21:45]", in the time of nowhere.
fn stamp(secs: u64) -> String {
    let (year, month, day) = crate::bar::civil((secs / 86_400) as i64);
    let (hour, minute, second) = (secs / 3600 % 24, secs / 60 % 60, secs % 60);
    format!("[{year:04}-{month:02}-{day:02}][{hour:02}:{minute:02}:{second:02}]")
}

impl Log for Diary {
    fn enabled(&self, about: &Metadata) -> bool {
        about.level() <= LevelFilter::Info
            || cfg!(debug_assertions) && about.target().starts_with("booki")
    }
    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let line = format!(
            "{}[{}][{}] {}\n",
            stamp(now.map_or(0, |now| now.as_secs())),
            record.target(),
            record.level(),
            record.args()
        );
        let _ = std::io::stdout().write_all(line.as_bytes());
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        if file.as_ref().is_some_and(|(_, size)| *size > MOST) {
            drop(file.take());
            *file = open();
        }
        if let Some((out, size)) = file.as_mut() {
            if *size <= MOST && out.write_all(line.as_bytes()).is_ok() {
                *size += line.len() as u64;
            }
        }
    }
    fn flush(&self) {}
}

pub(crate) fn begin() {
    let diary = Diary {
        file: Mutex::new(open()),
    };
    if log::set_boxed_logger(Box::new(diary)).is_ok() {
        log::set_max_level(if cfg!(debug_assertions) {
            LevelFilter::Debug
        } else {
            LevelFilter::Info
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_moment_is_written_as_it_was() {
        assert_eq!(super::stamp(0), "[1970-01-01][00:00:00]");
        assert_eq!(super::stamp(1_798_140_105), "[2026-12-24][19:21:45]");
    }
}
