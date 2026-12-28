//! The pictures of the bar, read off its thread: a program on a sleeping disk
//! or a network share can take seconds to give its icon.
use super::paint::Pixels;
use super::tiles::Picture;
use crate::{clipboard_images, icon_cache, media, win};
use base64::Engine;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};

/// Icons that are not on the bar any more are kept up to this many.
const MOST: usize = 160;

pub(super) struct Pictures {
    known: HashMap<Picture, Option<Rc<Pixels>>>,
    asked: HashSet<Picture>,
    ask: Arc<Queue>,
    /// What is on another computer waits apart: it may be off, and the others
    /// would wait with it.
    ask_afar: Arc<Queue>,
}

/// So many read at once. A folder of photos is there three times sooner, and
/// one that takes long does not hold up the others.
const READERS: usize = 3;

/// What waits to be read, the next one first.
#[derive(Default)]
struct Queue {
    all: Mutex<(VecDeque<Picture>, bool)>,
    more: Condvar,
}
impl Queue {
    fn change<T>(&self, change: impl FnOnce(&mut VecDeque<Picture>) -> T) -> T {
        change(&mut self.all.lock().unwrap_or_else(|e| e.into_inner()).0)
    }
    fn put(&self, picture: Picture) {
        self.change(|all| all.push_back(picture));
        self.more.notify_one();
    }
    /// What is in sight goes before what was left behind, as it is seen.
    fn first(&self, seen: &[Picture]) {
        self.change(|all| {
            if all.len() < 2 {
                return;
            }
            let place: HashMap<&Picture, usize> =
                seen.iter().enumerate().map(|(at, one)| (one, at)).collect();
            let at = |one: &Picture| place.get(one).copied().unwrap_or(usize::MAX);
            all.make_contiguous().sort_by_key(at);
        });
    }
    /// None once nobody will ask any more.
    fn next(&self) -> Option<Picture> {
        let mut all = self.all.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if all.1 {
                return None;
            }
            if let Some(next) = all.0.pop_front() {
                return Some(next);
            }
            all = self.more.wait(all).unwrap_or_else(|e| e.into_inner());
        }
    }
    fn end(&self) {
        self.all.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
        self.more.notify_all();
    }
}

/// Reads what it is asked for, on threads of its own.
fn reader<F>(many: usize, found: Arc<Mutex<F>>) -> Arc<Queue>
where
    F: Fn(Picture, Option<Pixels>) + Send + 'static,
{
    let queue = Arc::new(Queue::default());
    for _ in 0..many {
        let (queue, found) = (queue.clone(), found.clone());
        std::thread::spawn(move || {
            while let Some(picture) = queue.next() {
                let pixels = read(&picture);
                let found = found.lock().unwrap_or_else(|e| e.into_inner());
                found(picture, pixels);
            }
        });
    }
    queue
}

impl Drop for Pictures {
    fn drop(&mut self) {
        self.ask.end();
        self.ask_afar.end();
    }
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
            ask.put(picture.clone());
        }
    }

    /// What is in sight now is read before the rest.
    pub(super) fn first(&self, seen: &[Picture]) {
        self.ask.first(seen);
    }

    /// It was read already, whether there is one or not.
    pub(super) fn has(&self, picture: &Picture) -> bool {
        self.known.contains_key(picture)
    }

    /// The folder they are of was left: they are not worth reading any more.
    pub(super) fn leave_thumbs(&mut self) {
        let asked = &mut self.asked;
        self.ask.change(|all| {
            all.retain(|picture| {
                let stays = !matches!(picture, Picture::Thumb(..));
                if !stays {
                    asked.remove(picture);
                }
                stays
            });
        });
    }

    /// `used` is what the bar shows now: the rest may be let go.
    pub(super) fn keep(
        &mut self,
        picture: Picture,
        pixels: Option<Pixels>,
        used: &HashSet<Picture>,
    ) {
        self.asked.remove(&picture);

        if matches!(&picture, Picture::Data(s) if s.starts_with("copied:")) {
            self.known.retain(|item, _| {
                !matches!(item, Picture::Data(s) if s.starts_with("copied:"))
                    || used.contains(item)
                    || *item == picture
            });
        }
        self.known.insert(picture, pixels.map(Rc::new));
        if self.known.len() > MOST {
            self.known.retain(|picture, _| used.contains(picture));
        }
    }

    /// A folder was closed: what was inside its files is not needed.
    pub(super) fn forget_thumbs(&mut self) {
        self.leave_thumbs();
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
                std::fs::read(file).ok()
            }
            Some(("art", id)) => media::media_art(id.into()).and_then(|art| decode(&art)),
            // "file|when": another one if the same file is another picture.
            Some(("desk", file)) => file
                .rsplit_once('|')
                .and_then(|(file, _)| crate::wallpaper::copy(file)),
            Some(("copied", id)) => return clipboard_images::thumbnail(id).map(Pixels::rgba),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_in_sight_is_read_first_and_in_its_order() {
        let one = |name: &str| Picture::Of(name.into());
        let queue = Queue::default();
        for name in ["old 1", "old 2", "b", "a"] {
            queue.put(one(name));
        }
        queue.first(&[one("a"), one("b"), one("read already")]);
        let next: Vec<_> = (0..4).filter_map(|_| queue.next()).collect();
        assert_eq!(next, ["a", "b", "old 1", "old 2"].map(one));
        queue.end();
        assert_eq!(queue.next(), None);
    }
}
