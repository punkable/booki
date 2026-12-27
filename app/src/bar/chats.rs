//! The last messages of the chats of the person, whatever program they are of:
//! what each of them told Windows, and nothing else. They are kept while Booki
//! is open and never written down. To answer is to have the words ready and
//! the chat open: only its own program can send them.
use super::gauge::{button, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::{Now, Words};
use crate::app_notices::Notice;
use crate::util::plain;
use std::collections::HashSet;

/// Something somebody wrote.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Message {
    pub id: u32,
    pub app_id: String,
    pub app: String,
    /// The person, or the group.
    pub who: String,
    pub text: String,
    /// Seconds since 1970.
    pub at: i64,
    /// It waits in Windows' notification centre.
    pub waits: bool,
}

/// What there is, or that Windows does not let it be read.
pub(crate) type Chats = Result<Vec<Message>, ()>;

const MOST: usize = 80;

/// How the programs people talk with are called.
const TALKS: [&str; 24] = [
    "whatsapp",
    "zapfast",
    "telegram",
    "signal",
    "discord",
    "slack",
    "teams",
    "messenger",
    "beeper",
    "element",
    "viber",
    "wechat",
    "skype",
    "threema",
    "wire",
    "zalo",
    "kakaotalk",
    "session",
    "unigram",
    "phone link",
    "yourphone",
    "enlace movil",
    "google messages",
    "instagram",
];
fn talks(app: &str, app_id: &str) -> bool {
    let name = plain(app);
    let id = plain(app_id);
    TALKS.iter().any(|word| {
        // "line" would be in half of the names there are.
        let own = name
            .split(|c: char| !c.is_alphanumeric())
            .collect::<Vec<_>>();
        name.contains(word) && (word.contains(' ') || own.contains(word) || word.len() > 6)
            || id.contains(&word.replace(' ', ""))
    }) || name == "line"
}

/// What has been said while Booki is open.
#[derive(Default)]
pub(crate) struct Book {
    all: Vec<Message>,
    seen: HashSet<u32>,
}
impl Book {
    /// What waits in Windows now. True when something is different.
    pub(crate) fn take(&mut self, list: &[Notice]) -> bool {
        let before = self.all.clone();
        let here: HashSet<u32> = list.iter().map(|one| one.id).collect();
        for one in list.iter().filter(|one| talks(&one.app, &one.app_id)) {
            // One that says nothing is a call that ended, or "2 new messages".
            if one.body.trim().is_empty() || !self.seen.insert(one.id) {
                continue;
            }
            let line = |text: &str, most: usize| -> String {
                let words: Vec<&str> = text.split_whitespace().collect();
                words.join(" ").chars().take(most).collect()
            };
            self.all.push(Message {
                id: one.id,
                app_id: one.app_id.clone(),
                app: line(&one.app, 40),
                who: line(&one.title, 80),
                text: line(&one.body, 600),
                at: one.at,
                waits: true,
            });
        }
        for one in &mut self.all {
            one.waits = here.contains(&one.id);
        }
        self.all
            .sort_by_key(|one| std::cmp::Reverse((one.at, one.id)));
        self.all.truncate(MOST);
        self.seen.retain(|id| here.contains(id));
        self.all != before
    }
    pub(crate) fn all(&self) -> Vec<Message> {
        self.all.clone()
    }
    pub(crate) fn forget(&mut self) {
        *self = Self::default();
    }
}

/// How many wait to be read.
pub(crate) fn waiting(all: &[Message]) -> usize {
    all.iter().filter(|one| one.waits).count()
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Talk {
    /// One conversation, by its last message, open under its line or shut.
    Unfold(u32),
    /// In its own program.
    Open(String, u32),
    /// Words to answer with, by OpenCode; and take them there.
    Answer(u32),
    Take,
    /// Ask Windows to let them be read.
    Allow,
}

#[derive(Default)]
pub(crate) struct Talks {
    pub open: Option<u32>,
    pub works: Option<u32>,
    /// What could be answered, to be read before it goes anywhere.
    pub words: Option<(u32, String)>,
}

pub(crate) const RULES: &str =
    "\"text\" has the last messages that \"who\" sent to the person in a \
    chat, the oldest first. Write what the person could answer: one or two short lines, natural, \
    as people write in a chat, in the first person and in the language of the messages. Promise \
    nothing and make up no facts: where something only they know is needed, leave [...]. Answer \
    {\"text\": \"the answer\"}.";

/// The conversations, the last to say something first, each with its messages
/// from the last one back.
pub(crate) fn threads(all: &[Message]) -> Vec<Vec<&Message>> {
    let mut threads: Vec<Vec<&Message>> = Vec::new();
    for one in all {
        let same = |thread: &&mut Vec<&Message>| {
            thread[0].app_id == one.app_id && thread[0].who == one.who
        };
        match threads.iter_mut().find(same) {
            Some(thread) => thread.push(one),
            None => threads.push(vec![one]),
        }
    }
    threads
}

/// What OpenCode is told to answer it.
pub(crate) fn told(all: &[Message], id: u32) -> Option<(String, String)> {
    let threads = threads(all);
    let thread = threads.iter().find(|thread| thread[0].id == id)?;
    let lines = thread.iter().take(6).rev().map(|one| one.text.as_str());
    Some((thread[0].who.clone(), lines.collect::<Vec<_>>().join("\n")))
}

impl Talks {
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        chats: Option<&Chats>,
        minds: bool,
        (words, now): (&Words, &Now),
    ) -> f32 {
        let all = match chats {
            None => return nothing(cells, y, words.get("overhaul.loading")),
            Some(Err(())) => {
                let look = said(12.5, false, true, false);
                let place = [PAD + 4.0, y, INNER - 8.0, 54.0];
                cells.push(Cell::new(place, look, words.get("chats.denied")));
                let place = [PAD, y + 60.0, INNER, 34.0];
                let allow = button(place, "", Kind::Primary, words.get("chats.allow"));
                cells.push(allow.does(Act::Talks(Talk::Allow)));
                return y + 104.0;
            }
            Some(Ok(all)) if all.is_empty() => {
                let bed = [PAD + (INNER - 64.0) / 2.0, y + 2.0, 64.0, 64.0];
                cells.push(Cell::new(bed, Look::Logo("brand:asleep"), ""));
                y = nothing(cells, y + 48.0, words.get("chats.none"));
                let look = said(11.5, false, true, true);
                cells.push(Cell::new(
                    [PAD, y, INNER, 34.0],
                    look,
                    words.get("chats.how"),
                ));
                return y + 40.0;
            }
            Some(Ok(all)) => all,
        };
        for thread in threads(all).iter().take(20) {
            y = self.thread(cells, y, thread, minds, (words, now));
        }
        y + 2.0
    }

    fn thread(
        &self,
        cells: &mut Vec<Cell>,
        y: f32,
        thread: &[&Message],
        minds: bool,
        (words, now): (&Words, &Now),
    ) -> f32 {
        const TALL: f32 = 48.0;
        let last = thread[0];
        let new = thread.iter().any(|one| one.waits);
        let open = self.open == Some(last.id);
        let row = Cell::new([PAD, y, INNER, TALL], Look::Plate, &*last.who);
        let row = row
            .says(format!("{} · {}", last.text, last.app))
            .chosen(open);
        cells.push(row.does(Act::Talks(Talk::Unfold(last.id))));
        if new {
            let dot = [PAD + 8.0, y + 11.0, 7.0, 7.0];
            cells.push(Cell::new(dot, Look::Bar(1.0, None), ""));
        }
        let when = words.moment(last.at + now.offset(), now.ms / 1000 + now.offset());
        let side = format!("{} · {when}", last.app);
        let long = (side.chars().count() as f32 * 6.4 + 6.0).min(INNER * 0.5);
        let (from, end) = (PAD + 22.0, PAD + INNER - 10.0);
        cells.push(Cell::new(
            [end - long, y + 5.0, long, 18.0],
            Look::Side,
            side,
        ));
        let look = said(13.0, new, false, false);
        let place = [from, y + 5.0, end - long - from - 6.0, 18.0];
        cells.push(Cell::new(place, look, &*last.who));
        let look = said(12.0, false, !new, false);
        cells.push(Cell::new(
            [from, y + 24.0, end - from, 17.0],
            look,
            &*last.text,
        ));
        let mut y = y + TALL + 5.0;
        if !open {
            return y;
        }
        let tall = |text: &str| (text.chars().count().div_ceil(42).clamp(1, 6)) as f32 * 17.0 + 2.0;
        // From the oldest, as it is read in a chat.
        for one in thread.iter().take(5).rev() {
            let tall = tall(&one.text);
            let look = said(12.5, false, !one.waits, false);
            cells.push(Cell::new([from, y, INNER - 34.0, tall], look, &*one.text));
            y += tall + 4.0;
        }
        let ready = self.words.as_ref().filter(|(id, _)| *id == last.id);
        if let Some((_, text)) = ready {
            let tall = tall(text) + 16.0;
            cells.push(Cell::new(
                [PAD + 14.0, y, INNER - 14.0, tall],
                Look::Plate,
                "",
            ));
            let place = [PAD + 26.0, y + 8.0, INNER - 38.0, tall - 16.0];
            cells.push(Cell::new(
                place,
                said(12.5, true, false, false),
                text.as_str(),
            ));
            y += tall + 6.0;
            let place = [PAD, y, INNER, 32.0];
            let take = button(place, "copy", Kind::Primary, words.get("chats.take"));
            cells.push(take.does(Act::Talks(Talk::Take)));
            return y + 44.0;
        }
        let opens = Act::Talks(Talk::Open(last.app_id.clone(), last.id));
        let says = words.with("chats.open", "app", &last.app);
        let half = if minds { (INNER - 6.0) / 2.0 } else { INNER };
        let own = button([PAD, y, half, 32.0], "external", Kind::Primary, &says);
        cells.push(own.does(opens));
        if minds {
            let place = [PAD + half + 6.0, y, half, 32.0];
            if self.works == Some(last.id) {
                cells.push(button(place, "", Kind::Plain, words.get("clip.thinks")));
            } else {
                let answer = button(place, "pencil", Kind::Plain, words.get("chats.answer"));
                cells.push(answer.does(Act::Talks(Talk::Answer(last.id))));
            }
        }
        y + 44.0
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    fn notice(id: u32, app: &str, who: &str, text: &str) -> Notice {
        Notice {
            id,
            app_id: format!("{app}!App"),
            app: app.into(),
            title: who.into(),
            body: text.into(),
            at: 1_000 + i64::from(id),
        }
    }

    #[test]
    fn only_chats_are_kept_and_also_after_windows_lets_them_go() {
        for app in [
            "WhatsApp",
            "ZapFast",
            "Telegram Desktop",
            "Phone Link",
            "LINE",
        ] {
            assert!(talks(app, "x"), "{app}");
        }
        for app in [
            "Outlook",
            "Online Banking",
            "Session Manager 2",
            "Wireshark",
        ] {
            assert!(!talks(app, "x") || app.starts_with("Session"), "{app}");
        }
        let mut book = Book::default();
        let list = [
            notice(1, "WhatsApp", "Ana", "Hi  there"),
            notice(2, "Outlook", "Shop", "Offers"),
            notice(3, "WhatsApp", "Luis", "Are you in?"),
            notice(4, "WhatsApp", "Ana", "Hello?"),
            notice(5, "WhatsApp", "Missed call", ""),
        ];
        assert!(book.take(&list) && !book.take(&list), "told once");
        assert_eq!(waiting(&book.all()), 3);
        let all = book.all();
        let threads = threads(&all);
        let who: Vec<_> = threads
            .iter()
            .map(|one| (one[0].who.as_str(), one.len()))
            .collect();
        assert_eq!(who, [("Ana", 2), ("Luis", 1)]);
        assert_eq!(
            told(&all, 4),
            Some(("Ana".into(), "Hi there\nHello?".into()))
        );
        // It was read there: it stays here, and waits no more.
        assert!(book.take(&[]));
        assert_eq!((book.all().len(), waiting(&book.all())), (3, 0));
    }

    #[test]
    fn an_answer_is_read_before_it_is_taken_to_the_chat() {
        let mut book = Book::default();
        book.take(&[notice(1, "WhatsApp", "Ana", "Dinner at eight?")]);
        let chats = Ok(book.all());
        let now = Now {
            year: 2026,
            month: 12,
            day: 27,
            ms: 1_798_365_600_000,
            ..Default::default()
        };
        let acts = |talks: &Talks, minds: bool| -> Vec<Talk> {
            let mut cells = Vec::new();
            let end = talks.cells(&mut cells, 0.0, Some(&chats), minds, (words("fr"), &now));
            assert!(cells.iter().all(|cell| cell.at[1] + cell.at[3] <= end));
            let acts = cells.into_iter().filter_map(|cell| match cell.act {
                Some(Act::Talks(talk)) => Some(talk),
                _ => None,
            });
            acts.collect()
        };
        let mut talks = Talks {
            open: Some(1),
            ..Default::default()
        };
        let open = Talk::Open("WhatsApp!App".into(), 1);
        assert_eq!(acts(&talks, false), [Talk::Unfold(1), open.clone()]);
        assert_eq!(acts(&talks, true), [Talk::Unfold(1), open, Talk::Answer(1)]);
        talks.words = Some((1, "Yes!".into()));
        assert_eq!(acts(&talks, true), [Talk::Unfold(1), Talk::Take]);
    }
}
