//! A folder is put in order from its panel: looked at, asked about, done and
//! undone. What is seen of it is in `sorting.rs`, and what is done to the files
//! in `sorts.rs`.
use super::desk::Known;
use super::folders::READS;
use super::notes::Note;
use super::screen::{tell, Stage, Tell};
use super::sorting::{told, Asked, Sort, Sorting};
use super::words::words;
use crate::assistant::help::{help, wanted, Part};
use crate::sorts::{self, Done, No, Seen};
use crate::{clock, host, native_text};
use serde_json::Value;
use std::path::Path;
use std::time::Instant;

impl Stage {
    fn sorting(&mut self) -> Option<&mut Sorting> {
        self.desk.flyout.as_mut()?.sorts.as_deref_mut()
    }

    /// What is pressed on that page. False when no folder is open.
    pub(super) fn sort(&mut self, what: Sort) -> bool {
        let words = words(native_text::current());
        let offset = self.said_at.offset();
        let Some(flyout) = self.desk.flyout.as_mut().filter(|one| one.folder) else {
            return false;
        };
        let path = flyout.path().to_string();
        if let Some(sorting) = flyout.sorts.as_deref_mut() {
            if sorting.change(&what, words, offset) {
                if let (Sort::By(_), Some(fly)) = (&what, &mut self.desk.fly) {
                    fly.scroll_to(0.0);
                }
                self.renew_flyout();
                return true;
            }
        }
        match what {
            Sort::Open => {
                let helps = wanted(&self.cfg, Part::Files);
                let ready = helps && self.desk.chat.talk.ready == Some(true);
                flyout.sorts = Some(Box::new(Sorting {
                    ready,
                    ..Default::default()
                }));
                self.ask_ready();
                self.close_menu();
                self.look_to_sort(path);
                // It is read by when it is seen, nearly always.
                self.desk.fly_waits = Some((Instant::now() + READS, false));
                self.wake();
            }
            Sort::Leave => {
                flyout.sorts = None;
                self.renew_flyout();
            }
            Sort::Ask => {
                let Some(sorting) = self.sorting() else {
                    return true;
                };
                let Some(seen) = sorting.seen().cloned() else {
                    return true;
                };
                sorting.asked = Asked::Thinks;
                sorting.number += 1;
                let number = sorting.number;
                let (about, told) = sorts::asks(&seen, native_text::current());
                host::spawn(async move {
                    let answer = help(Part::Files, sorts::RULES, about).await;
                    tell(Tell::Known(Known::Sorted(path, number, told, answer)));
                });
                self.renew_flyout();
            }
            Sort::Put => {
                let Some(sorting) = self.sorting().filter(|one| !one.works) else {
                    return true;
                };
                sorting.works = true;
                let goes = sorting.chosen();
                self.begins_moving();
                std::thread::spawn(move || {
                    let (done, left) = sorts::put(Path::new(&path), &goes, clock::now_ms());
                    if !done.moved.is_empty() {
                        sorts::keep(&done);
                    }
                    crate::bar::say(told(&done, left, words));
                    tell(Tell::Known(Known::Moved(None, None)));
                });
                // Back to the folder, to see what became of it.
                if let Some(flyout) = &mut self.desk.flyout {
                    flyout.sorts = None;
                }
                self.renew_flyout();
            }
            Sort::Undo(folder) => self.unsort(folder),
            _ => {}
        }
        true
    }

    fn look_to_sort(&self, path: String) {
        std::thread::spawn(move || {
            let seen = sorts::look(Path::new(&path));
            let last = sorts::last(&path);
            tell(Tell::Known(Known::Loose(path, seen, last)));
        });
    }

    pub(super) fn found_loose(&mut self, path: &str, seen: Result<Seen, No>, last: Option<Done>) {
        let words = words(native_text::current());
        let offset = self.said_at.offset();
        let flyout = self.desk.flyout.as_mut();
        let flyout = flyout.filter(|one| one.path() == path);
        if let Some(sorting) = flyout.and_then(|one| one.sorts.as_deref_mut()) {
            sorting.last = last;
            sorting.found(seen, words, offset);
            self.renew_flyout();
        }
    }

    pub(super) fn sorted(
        &mut self,
        path: &str,
        number: u32,
        told: &[String],
        answer: Result<Value, String>,
    ) {
        let flyout = self.desk.flyout.as_mut();
        let flyout = flyout.filter(|one| one.path() == path);
        let sorting = flyout.and_then(|one| one.sorts.as_deref_mut());
        if let Some(sorting) = sorting.filter(|one| one.number == number) {
            sorting.answered(told, answer);
            self.renew_flyout();
        }
    }

    /// All of it back where it was, from the folder or from what was said.
    pub(super) fn unsort(&mut self, folder: String) {
        let words = words(native_text::current());
        self.begins_moving();
        if let Some(flyout) = &mut self.desk.flyout {
            flyout.sorts = None;
        }
        std::thread::spawn(move || {
            let note = match sorts::undo_last(&folder) {
                None | Some((0, _)) => Note::failed(words.get("sort.notBack")),
                Some((back, 0)) => {
                    Note::done("undo", words.with("sort.back", "n", &back.to_string()))
                }
                Some((back, left)) => {
                    let says = words.with("sort.back", "n", &back.to_string());
                    let left = words.with("sort.backLeft", "n", &left.to_string());
                    Note::done("undo", says).says(left)
                }
            };
            crate::bar::say(note);
            tell(Tell::Known(Known::Moved(None, None)));
        });
        self.renew_flyout();
    }
}
