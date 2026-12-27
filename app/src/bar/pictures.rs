//! The pictures of the bar, read off its thread: a program on a sleeping disk
//! or a network share can take seconds to give its icon.
use super::paint::Pixels;
use super::tiles::Picture;
use crate::{clipboard_images, icon_cache, media, win};
use base64::Engine;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

/// Icons that are not on the bar any more are kept up to this many.
const MOST: usize = 160;

pub(super) struct Pictures {
    known: HashMap<Picture, Option<Rc<Pixels>>>,
    asked: HashSet<Picture>,
    ask: Sender<Picture>,
    /// What is on another computer waits apart: it may be off, and the others
    /// would wait with it.
    ask_afar: Sender<Picture>,
}

/// So many read at once. A folder of photos is there three times sooner, and
/// one that takes long does not hold up the others.
const READERS: usize = 3;

/// Reads what it is asked for, on threads of its own.
fn reader<F>(many: usize, found: Arc<Mutex<F>>) -> Sender<Picture>
where
    F: Fn(Picture, Option<Pixels>) + Send + 'static,
{
    let (ask, asked) = channel::<Picture>();
    let asked = Arc::new(Mutex::new(asked));
    for _ in 0..many {
        let (asked, found) = (asked.clone(), found.clone());
        std::thread::spawn(move || loop {
            let next = asked.lock().unwrap_or_else(|e| e.into_inner()).recv();
            let Ok(picture) = next else { return };
            let pixels = read(&picture);
            let found = found.lock().unwrap_or_else(|e| e.into_inner());
            found(picture, pixels);
        });
    }
    ask
}

impl Pictures {
    /// `found` is told of every picture, or of its absence.
    pub(super) fn new<F>(found: F) -> Self
    where
        F: Fn(Picture, Option<Pixels>) + Send + 'static,
    {
        let found = Arc::new(Mutex::new(found));
        let (ask, ask_afar) = (reader(READERS, found.clone()), reader(1, found));
        Self {
            known: HashMap::new(),
            asked: HashSet::new(),
            ask,
            ask_afar,
        }
    }

    pub(super) fn get(&self, picture: &Picture) -> Option<Rc<Pixels>> {
        self.known.get(picture).cloned().flatten()
    }

    /// Have it read unless it is here or on its way.
    pub(super) fn want(&mut self, picture: &Picture) {
        if !self.known.contains_key(picture) && self.asked.insert(picture.clone()) {
            let afar = match picture {
                Picture::Of(path) | Picture::File(path) | Picture::Thumb(path, _) => {
                    win::on_network(path)
                }
                // A large picture to open: the icons do not wait behind it.
                Picture::Data(address) => address.starts_with("desk:"),
                _ => false,
            };
            let ask = if afar { &self.ask_afar } else { &self.ask };
            let _ = ask.send(picture.clone());
        }
    }

    /// `used` is what the bar shows now: the rest may be let go.
    pub(super) fn keep(
        &mut self,
        picture: Picture,
        pixels: Option<Pixels>,
        used: &HashSet<Picture>,
    ) {
        self.asked.remove(&picture);
        self.known.insert(picture, pixels.map(Rc::new));
        if self.known.len() > MOST {
            self.known.retain(|picture, _| used.contains(picture));
        }
    }

    /// A folder was closed: what was inside its files is not needed.
    pub(super) fn forget_thumbs(&mut self) {
        let thumb = |picture: &Picture| matches!(picture, Picture::Thumb(..));
        self.known.retain(|picture, _| !thumb(picture));
    }

    pub(super) fn forget(&mut self, picture: &Picture) {
        self.known.remove(picture);
    }

    /// What could not be read is worth another try.
    pub(super) fn retry(&mut self) {
        self.known.retain(|_, pixels| pixels.is_some());
    }
}

/// The bytes of `data:image/png;base64,…`.
fn decode(address: &str) -> Option<Vec<u8>> {
    let (kind, data) = address.split_once(',')?;
    if !kind.ends_with("base64") {
        return None;
    }
    base64::engine::general_purpose::STANDARD.decode(data).ok()
}

fn read(picture: &Picture) -> Option<Pixels> {
    let file = match picture {
        Picture::Of(path) => icon_cache::icon(path),
        Picture::File(path) => std::fs::metadata(path)
            .ok()
            // A photo of the camera is not worth its hundred megabytes here.
            .filter(|file| file.len() < 24 * 1024 * 1024)
            .and_then(|_| std::fs::read(path).ok())
            .filter(|bytes| image::guess_format(bytes).is_ok())
            .or_else(|| icon_cache::icon(path)),
        Picture::Data(address) => match address.split_once(':') {
            // A cover for the pictures: never in a published Booki.
            #[cfg(debug_assertions)]
            Some(("art", "sample")) => {
                let file = std::env::var("BOOKI_COVER").ok()?;
                Pixels::read(&std::fs::read(file).ok()?)
            }
            Some(("art", id)) => media::media_art(id.into()).and_then(|art| decode(&art)),
            // "file|when": another one if the same file is another picture.
            Some(("desk", file)) => file
                .rsplit_once('|')
                .and_then(|(file, _)| crate::wallpaper::copy(file)),
            Some(("copied", id)) => clipboard_images::thumbnail(id).and_then(|art| decode(&art)),
            _ => decode(address),
        },
        // One on a share that is not there would hold up all the others.
        Picture::Thumb(path, _) if path.starts_with("\\\\") => icon_cache::icon(path),
        Picture::Thumb(path, big) => {
            let side = if *big { 320 } else { 96 };
            if let Some(made) = win::file_thumbnail(path, side) {
                return Some(Pixels::made(made, side as u32));
            }
            icon_cache::icon(path)
        }
        Picture::Drawn(..) => None,
    }?;
    Pixels::read(&file)
}
