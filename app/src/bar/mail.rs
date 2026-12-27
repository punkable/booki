//! The mail of the person, as Godwit has it: the last conversations, what one
//! of them says in short, an answer to begin with, and who fills it all, to
//! have it cleaned. Nothing of it is written down, and what a mail says is
//! only ever shown.
use super::gauge::{button, label, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::{Now, Words};
use crate::kin::post::{Sender, Thread, Why};
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Post {
    /// One of them, open under its line or shut.
    Unfold(u64),
    /// In Godwit's own window.
    Open(u64),
    /// In short, by OpenCode.
    Short(u64),
    /// An answer by OpenCode, left in Godwit to be read and sent.
    Answer(u64),
    /// Who fills the mail, or back to the mail.
    Clean(bool),
    Tick(String),
    /// OpenCode says which are not missed.
    Choose,
    Delete,
    Undo(Vec<u64>),
    /// Ask it again.
    Look,
    /// Open Godwit.
    Godwit,
}

type Known<T> = Option<Result<Vec<T>, Why>>;

#[derive(Default)]
pub(crate) struct Mail {
    pub open: Option<u64>,
    /// What OpenCode is at, and what it said of one.
    pub works: Option<Post>,
    pub short: Option<(u64, String)>,
    pub cleans: bool,
    pub senders: Known<Sender>,
    pub chosen: BTreeSet<String>,
}

pub(crate) const SHORT: &str = "\"text\" is a mail that somebody else sent to the person. Say in \
    one to three short lines what it says and what it wants of them, if anything, in the language \
    of \"language\". Answer {\"text\": \"those lines\"}.";
pub(crate) const ANSWER: &str = "\"text\" is a mail that somebody else sent to the person. Write \
    the answer the person could send: natural, short, in the first person and in the language of \
    the mail. Promise nothing and make up no names, dates nor facts: where something only they \
    know is needed, leave [...]. No subject nor signature. Answer {\"text\": \"the answer\"}.";
pub(crate) const CHOOSE: &str = "\"text\" lists who fills the mail of the person, one per line: \
    number, name, address and how many. Choose only those that send advertising, newsletters or \
    automatic notices that nobody would miss. Never people, banks, health, schools, employers, \
    public offices, insurance, bills, orders, travel or the security of an account; when in doubt, \
    leave it out. Answer {\"these\": [the numbers]}.";

/// The start of an address that only machines write from.
fn machine(address: &str) -> bool {
    const OWN: [&str; 11] = [
        "newsletter",
        "news",
        "marketing",
        "promo",
        "offers",
        "ofertas",
        "deals",
        "boletin",
        "publicidad",
        "digest",
        "mailing",
    ];
    let own = address.split('@').next().unwrap_or("");
    let bare = own.replace(['-', '_', '.', '+'], "");
    OWN.iter().any(|word| bare.starts_with(word))
}

/// Those that are chosen to begin with, by how they are called.
pub(crate) fn likely(all: &[Sender]) -> BTreeSet<String> {
    let all = all.iter().filter(|one| machine(&one.address));
    all.map(|one| one.address.clone()).collect()
}

/// Who fills the mail, as OpenCode is told it: nothing of what they wrote.
pub(crate) fn told(all: &[Sender]) -> Value {
    let lines = all
        .iter()
        .take(MOST)
        .enumerate()
        .map(|(nth, one)| format!("{}. {} <{}> {}", nth + 1, one.name, one.address, one.many));
    json!({ "text": lines.collect::<Vec<_>>().join("\n") })
}
pub(crate) fn picked(all: &[Sender], answer: &Value) -> BTreeSet<String> {
    let these = answer["these"].as_array().into_iter().flatten();
    let these = these.filter_map(|one| (one.as_u64()? as usize).checked_sub(1));
    let these = these.filter_map(|nth| all.iter().take(MOST).nth(nth));
    these.map(|one| one.address.clone()).collect()
}

/// As many as are seen of who fills the mail, and of the mail.
const MOST: usize = 40;
const LINES: usize = 25;

impl Mail {
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        y: f32,
        mail: Option<&Result<Vec<Thread>, Why>>,
        minds: bool,
        (words, now): (&Words, &Now),
    ) -> f32 {
        if self.cleans {
            return self.senders(cells, y, minds, words);
        }
        match mail {
            None => nothing(cells, y, words.get("overhaul.loading")),
            Some(Err(why)) => without(cells, y, why, words),
            Some(Ok(all)) if all.is_empty() => {
                let bed = [PAD + (INNER - 64.0) / 2.0, y + 2.0, 64.0, 64.0];
                cells.push(Cell::new(bed, Look::Logo("brand:asleep"), ""));
                nothing(cells, y + 48.0, words.get("mail.none"))
            }
            Some(Ok(all)) => {
                let mut y = y;
                for one in all.iter().take(LINES) {
                    y = self.line(cells, y, one, minds, (words, now));
                }
                let look = Look::Button {
                    glyph: "sparkles",
                    kind: Kind::Plain,
                };
                let clean = Cell::new([PAD, y + 4.0, INNER, 34.0], look, words.get("mail.clean"));
                cells.push(clean.does(Act::Post(Post::Clean(true))));
                y + 46.0
            }
        }
    }

    fn line(
        &self,
        cells: &mut Vec<Cell>,
        y: f32,
        one: &Thread,
        minds: bool,
        (words, now): (&Words, &Now),
    ) -> f32 {
        const TALL: f32 = 48.0;
        let new = one.unread > 0;
        let open = self.open == Some(one.id);
        let subject = match one.subject.as_str() {
            "" => words.get("mail.noSubject"),
            subject => subject,
        };
        let row = Cell::new([PAD, y, INNER, TALL], Look::Plate, &*one.who);
        let row = row.says(subject).chosen(open);
        cells.push(row.does(Act::Post(Post::Unfold(one.id))));
        if new {
            let dot = [PAD + 8.0, y + 11.0, 7.0, 7.0];
            cells.push(Cell::new(dot, Look::Bar(1.0, None), ""));
        }
        let ago = words.moment(one.at + now.offset(), now.ms / 1000 + now.offset());
        let long = ago.chars().count() as f32 * 6.4 + 6.0;
        let end = PAD + INNER - 10.0;
        cells.push(Cell::new(
            [end - long, y + 5.0, long, 18.0],
            Look::Side,
            ago,
        ));
        let from = PAD + 22.0;
        let look = said(13.0, new, false, false);
        let place = [from, y + 5.0, end - long - from - 6.0, 18.0];
        cells.push(Cell::new(place, look, &*one.who));
        let look = said(12.0, false, !new, false);
        cells.push(Cell::new([from, y + 24.0, end - from, 17.0], look, subject));
        let mut y = y + TALL + 5.0;
        if !open {
            return y;
        }
        let short = self.short.as_ref().filter(|(id, _)| *id == one.id);
        let works =
            matches!(&self.works, Some(Post::Short(id) | Post::Answer(id)) if *id == one.id);
        let text = match short {
            _ if works => words.get("clip.thinks"),
            Some((_, text)) => text,
            None => &one.begins,
        };
        if !text.is_empty() {
            let lines = text
                .lines()
                .map(|line| line.chars().count().div_ceil(44).max(1));
            let tall = lines.sum::<usize>().min(9) as f32 * 17.0 + 2.0;
            let look = said(12.5, false, short.is_none(), false);
            cells.push(Cell::new([from, y, INNER - 34.0, tall], look, text));
            y += tall + 6.0;
        }
        let mut all = vec![("external", "mail.open", Post::Open(one.id))];
        if minds && !works {
            all.push(("sparkles", "mail.short", Post::Short(one.id)));
            all.push(("pencil", "mail.answer", Post::Answer(one.id)));
        }
        let mut x = PAD;
        for (nth, (glyph, says, act)) in all.into_iter().enumerate() {
            let says = words.get(says);
            let long = (says.chars().count() as f32 * 7.2 + 36.0).min(INNER);
            if x > PAD && x + long > PAD + INNER {
                (x, y) = (PAD, y + 36.0);
            }
            let kind = if nth == 0 { Kind::Primary } else { Kind::Plain };
            let look = Look::Button { glyph, kind };
            cells.push(Cell::new([x, y, long, 30.0], look, says).does(Act::Post(act)));
            x += long + 6.0;
        }
        y + 42.0
    }

    /// Who fills it, to be ticked.
    fn senders(&self, cells: &mut Vec<Cell>, mut y: f32, minds: bool, words: &Words) -> f32 {
        let look = Look::Button {
            glyph: "chevron-left",
            kind: Kind::Quiet,
        };
        let back = Cell::new([PAD - 4.0, y, 110.0, 30.0], look, words.get("mail.back"));
        cells.push(back.does(Act::Post(Post::Clean(false))));
        y += 36.0;
        let all = match &self.senders {
            None => return nothing(cells, y, words.get("overhaul.loading")),
            Some(Err(why)) => return without(cells, y, why, words),
            Some(Ok(all)) if all.is_empty() => {
                return nothing(cells, y, words.get("mail.noSenders"));
            }
            Some(Ok(all)) => all,
        };
        let look = said(12.0, false, true, false);
        cells.push(Cell::new(
            [PAD + 2.0, y, INNER - 4.0, 52.0],
            look,
            words.get("mail.safe"),
        ));
        y += 58.0;
        let thinks = self.works == Some(Post::Choose);
        if minds {
            let look = Look::Button {
                glyph: "sparkles",
                kind: Kind::Plain,
            };
            let says = if thinks { "clip.thinks" } else { "mail.choose" };
            let cell = Cell::new([PAD, y, INNER, 32.0], look, words.get(says));
            cells.push(if thinks {
                cell
            } else {
                cell.does(Act::Post(Post::Choose))
            });
            y += 40.0;
        }
        let deletes = self.works == Some(Post::Delete);
        let chosen = all.iter().take(MOST);
        let chosen = chosen.filter(|one| self.chosen.contains(&one.address));
        let many: u32 = chosen.map(|one| one.many).sum();
        if many > 0 {
            let key = if deletes {
                "mail.deleting"
            } else {
                "mail.delete"
            };
            let says = words.with(key, "n", &many.to_string());
            let cell = button([PAD, y, INNER, 34.0], "trash", Kind::Primary, &says);
            cells.push(if deletes {
                cell
            } else {
                cell.does(Act::Post(Post::Delete))
            });
            y += 44.0;
        }
        y = label(cells, y, words.get("mail.who"));
        for one in all.iter().take(MOST) {
            let on = self.chosen.contains(&one.address);
            let act = Act::Post(Post::Tick(one.address.clone()));
            let name = if one.name.is_empty() {
                &one.address
            } else {
                &one.name
            };
            let size = words.size(one.bytes);
            let much = words.with("mail.many", "n", &one.many.to_string());
            let row = Cell::new([PAD, y, INNER, 44.0], Look::Plate, name.as_str());
            cells.push(row.says(&*one.address).does(act.clone()));
            let tick = Cell::new(
                [PAD + 11.0, y + 13.0, 18.0, 18.0],
                Look::Tick,
                name.as_str(),
            );
            cells.push(tick.chosen(on).does(act));
            let from = PAD + 40.0;
            let place = [from, y + 4.0, INNER - 50.0, 18.0];
            cells.push(Cell::new(
                place,
                said(13.0, true, false, false),
                name.as_str(),
            ));
            let sub = format!("{much} · {size} · {}", one.address);
            let place = [from, y + 22.0, INNER - 50.0, 16.0];
            cells.push(Cell::new(place, said(11.5, false, true, false), sub));
            y += 49.0;
        }
        y
    }
}

/// Why there is no mail to see, and what can be done.
fn without(cells: &mut Vec<Cell>, mut y: f32, why: &Why, words: &Words) -> f32 {
    let line = |cells: &mut Vec<Cell>, y: &mut f32, says: &str, tall: f32| {
        let look = said(12.5, false, true, false);
        cells.push(Cell::new([PAD + 4.0, *y, INNER - 8.0, tall], look, says));
        *y += tall + 4.0;
    };
    let own = |y: f32, glyph, says: &str, act: Act| {
        button([PAD, y, INNER, 34.0], glyph, Kind::Primary, says).does(act)
    };
    match why {
        Why::Absent => {
            line(cells, &mut y, words.get("mail.absent"), 54.0);
            let site = Act::Launch("https://godwit.email".into(), Vec::new());
            cells.push(own(y, "external", words.get("mail.get"), site));
            y + 44.0
        }
        Why::Shut => {
            let title = said(13.0, true, false, false);
            cells.push(Cell::new(
                [PAD + 4.0, y, INNER - 8.0, 20.0],
                title,
                words.get("mail.shut"),
            ));
            y += 26.0;
            for step in ["mail.step1", "mail.step2", "mail.step3"] {
                line(cells, &mut y, words.get(step), 36.0);
            }
            y += 4.0;
            let godwit = Act::Post(Post::Godwit);
            cells.push(own(y, "external", words.get("mail.godwit"), godwit));
            let again = [PAD, y + 40.0, INNER, 34.0];
            let again = button(again, "refresh", Kind::Plain, words.get("mail.again"));
            cells.push(again.does(Act::Post(Post::Look)));
            y + 84.0
        }
        Why::No(says) => {
            let says = words.with("mail.no", "why", says);
            line(cells, &mut y, &says, 54.0);
            let again = [PAD, y, INNER, 34.0];
            let again = button(again, "refresh", Kind::Plain, words.get("mail.again"));
            cells.push(again.does(Act::Post(Post::Look)));
            y + 44.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    fn sender(name: &str, address: &str, many: u32) -> Sender {
        Sender {
            name: name.into(),
            address: address.into(),
            many,
            bytes: 1_000_000,
        }
    }
    fn acts(mail: &Mail, known: Option<&Result<Vec<Thread>, Why>>, minds: bool) -> Vec<Post> {
        let now = Now {
            year: 2026,
            month: 12,
            day: 27,
            ms: 1_798_365_600_000,
            ..Default::default()
        };
        let mut cells = Vec::new();
        let end = mail.cells(&mut cells, 0.0, known, minds, (words("es"), &now));
        for cell in &cells {
            let [x, y, w, h] = cell.at;
            let right = x + w <= PAD + INNER + 0.1;
            assert!(right && x >= PAD - 4.0 && y + h <= end + 0.1, "{cell:?}");
        }
        let acts = cells.into_iter().filter_map(|cell| match cell.act {
            Some(Act::Post(post)) => Some(post),
            _ => None,
        });
        acts.collect()
    }

    #[test]
    fn a_mail_opens_under_its_line_and_the_rest_needs_opencode() {
        let one = Thread {
            id: 7,
            who: "Ana".into(),
            subject: "Dinner".into(),
            begins: "Are you coming?".into(),
            unread: 1,
            at: 1_798_360_000,
            files: false,
        };
        let known = Ok(vec![
            one.clone(),
            Thread {
                id: 8,
                unread: 0,
                ..one
            },
        ]);
        let mut mail = Mail::default();
        let shut = [Post::Unfold(7), Post::Unfold(8), Post::Clean(true)];
        assert_eq!(acts(&mail, Some(&known), true), shut);
        mail.open = Some(7);
        assert_eq!(acts(&mail, Some(&known), false)[1], Post::Open(7));
        assert_eq!(acts(&mail, Some(&known), true).len(), 6);
        assert_eq!(
            acts(&mail, Some(&Err(Why::Shut)), true),
            [Post::Godwit, Post::Look]
        );
        assert!(acts(&mail, Some(&Err(Why::Absent)), true).is_empty());
    }

    #[test]
    fn only_who_is_ticked_is_cleaned_and_opencode_only_picks_from_the_list() {
        let all = vec![
            sender("The Shop", "newsletter@shop.example", 312),
            sender("Ana", "ana@example.com", 40),
            sender("", "news.daily@paper.example", 9),
        ];
        let likely = likely(&all);
        assert_eq!(likely.len(), 2);
        assert!(!likely.contains("ana@example.com"));
        let text = told(&all)["text"].as_str().unwrap().to_string();
        assert!(text.starts_with("1. The Shop <newsletter@shop.example> 312\n"));
        let answer = json!({ "these": [1, 0, 99, "2", 3] });
        assert_eq!(picked(&all, &answer), likely);
        let mut mail = Mail {
            cleans: true,
            senders: Some(Ok(all)),
            ..Default::default()
        };
        assert!(
            !acts(&mail, None, false).contains(&Post::Delete),
            "nobody is ticked"
        );
        mail.chosen = likely;
        let can = acts(&mail, None, true);
        assert!(can.contains(&Post::Delete) && can.contains(&Post::Choose));
        mail.works = Some(Post::Delete);
        assert!(!acts(&mail, None, true).contains(&Post::Delete), "once");
    }
}
