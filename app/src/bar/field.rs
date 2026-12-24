//! A line of text that is being written.
use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Edit {
    Left { word: bool, select: bool },
    Right { word: bool, select: bool },
    Home { select: bool },
    End { select: bool },
    Back { word: bool },
    Delete { word: bool },
    All,
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Field {
    text: Vec<char>,
    /// The selection goes from `from` to `at`, where the caret is.
    from: usize,
    at: usize,
    most: usize,
    /// Nobody is to see it: each letter is a point, for the eye and for who
    /// hears it.
    secret: bool,
    /// It has lines of its own.
    lines: bool,
    /// How it was before, the last at the end, and what was taken back.
    before: Vec<(Vec<char>, usize)>,
    after: Vec<(Vec<char>, usize)>,
    /// What was done last: letters in a row are one step back.
    typing: bool,
}

/// Nothing is left behind of what nobody was to see.
impl Drop for Field {
    fn drop(&mut self) {
        if self.secret {
            let before = self.before.iter_mut().chain(&mut self.after);
            before.for_each(|(text, _)| zeroize::Zeroize::zeroize(text));
            zeroize::Zeroize::zeroize(&mut self.text);
        }
    }
}

impl std::fmt::Debug for Field {
    fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
        to.debug_tuple("Field").field(&self.text()).finish()
    }
}

impl Field {
    pub(crate) fn new(text: &str, most: usize) -> Self {
        let text: Vec<char> = text.chars().take(most).collect();
        Self {
            from: text.len(),
            at: text.len(),
            text,
            most,
            secret: false,
            lines: false,
            before: Vec::new(),
            after: Vec::new(),
            typing: false,
        }
    }
    pub(crate) fn lined(mut self) -> Self {
        self.lines = true;
        self
    }
    pub(crate) fn has_lines(&self) -> bool {
        self.lines
    }
    pub(crate) fn hidden(mut self) -> Self {
        self.secret = true;
        self
    }
    fn seen(&self, some: &[char]) -> String {
        if self.secret {
            some.iter().map(|_| '•').collect()
        } else {
            some.iter().collect()
        }
    }
    /// What was written, for who it was written for.
    pub(crate) fn real(&self) -> String {
        self.text.iter().collect()
    }

    pub(crate) fn text(&self) -> String {
        self.seen(&self.text)
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
    /// What is before the caret, before the selection and in it.
    pub(crate) fn up_to_caret(&self) -> String {
        self.seen(&self.text[..self.at])
    }
    pub(crate) fn selection(&self) -> Range<usize> {
        self.from.min(self.at)..self.from.max(self.at)
    }
    pub(crate) fn selected(&self) -> String {
        self.seen(&self.text[self.selection()])
    }
    pub(crate) fn up_to(&self, at: usize) -> String {
        self.seen(&self.text[..at.min(self.text.len())])
    }
    pub(crate) fn len(&self) -> usize {
        self.text.len()
    }

    pub(crate) fn caret(&self) -> usize {
        self.at
    }

    /// Remember how it is, to come back.
    fn mark(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.before.push((self.text.clone(), self.at));
            if self.before.len() > 200 {
                self.before.remove(0);
            }
        }
        self.typing = typing;
        self.after.clear();
    }

    /// One step back, or on again. True when the text is another one.
    pub(crate) fn step(&mut self, back: bool) -> bool {
        let (from, to) = if back {
            (&mut self.before, &mut self.after)
        } else {
            (&mut self.after, &mut self.before)
        };
        let Some((text, at)) = from.pop() else {
            return false;
        };
        to.push((std::mem::replace(&mut self.text, text), self.at));
        self.typing = false;
        self.go(at, false);
        true
    }

    /// Put the caret somewhere, taking the selection along or not.
    pub(crate) fn go(&mut self, at: usize, select: bool) {
        self.at = at.min(self.text.len());
        if !select {
            self.from = self.at;
        }
    }

    /// Write over the selection. In one line, what breaks it is a space.
    pub(crate) fn write(&mut self, more: &str) -> bool {
        let gone = self.selection();
        let room = self.most.saturating_sub(self.text.len() - gone.len());
        let more: Vec<char> = more
            .chars()
            .filter(|c| *c != '\r')
            .map(|c| match c {
                '\n' if self.lines => c,
                '\t' if self.lines => ' ',
                c if c.is_whitespace() && !self.lines => ' ',
                c => c,
            })
            .filter(|c| *c == '\n' || !c.is_control())
            .take(room)
            .collect();
        if more.is_empty() && gone.is_empty() {
            return false;
        }
        let one = more.len() == 1 && gone.is_empty() && more[0].is_alphanumeric();
        self.mark(one);
        let at = gone.start + more.len();
        self.text.splice(gone, more);
        self.go(at, false);
        true
    }

    fn word(&self, back: bool) -> usize {
        let is = |at: usize| self.text[at].is_alphanumeric();
        let mut at = self.at;
        if back {
            while at > 0 && !is(at - 1) {
                at -= 1;
            }
            while at > 0 && is(at - 1) {
                at -= 1;
            }
        } else {
            while at < self.text.len() && is(at) {
                at += 1;
            }
            while at < self.text.len() && !is(at) {
                at += 1;
            }
        }
        at
    }

    /// Whether the letters at both sides are one for who reads: an accent on
    /// its letter, a family, a flag, a skin.
    fn joined(&self, at: usize) -> bool {
        let (Some(&last), Some(&next)) = (
            at.checked_sub(1).and_then(|at| self.text.get(at)),
            self.text.get(at),
        ) else {
            return false;
        };
        let flag = |letter: char| ('\u{1f1e6}'..='\u{1f1ff}').contains(&letter);
        if flag(last) && flag(next) {
            // Flags are two each: the odd one is with the next.
            let before = self.text[..at].iter().rev().take_while(|one| flag(**one));
            return before.count() % 2 == 1;
        }
        last == '\u{200d}'
            || matches!(next, '\u{200d}' | '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}'
            | '\u{20d0}'..='\u{20ff}' | '\u{fe00}'..='\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}')
    }
    /// The next place a caret can be.
    fn beside(&self, back: bool) -> usize {
        let mut at = self.at;
        loop {
            at = if back {
                at.saturating_sub(1)
            } else {
                (at + 1).min(self.text.len())
            };
            if !self.joined(at) {
                return at;
            }
        }
    }

    /// The word the caret is in, or the spaces.
    pub(crate) fn choose_word(&mut self) {
        let Some(&here) = self
            .text
            .get(self.at.min(self.text.len().saturating_sub(1)))
        else {
            return;
        };
        let sort = |letter: char| match letter {
            '\n' => 0,
            letter if letter.is_whitespace() => 1,
            letter if letter.is_alphanumeric() || letter == '_' => 2,
            _ => 3,
        };
        let same = |letter: &&char| sort(**letter) == sort(here);
        let at = self.at.min(self.text.len() - 1);
        let before = self.text[..at].iter().rev().take_while(same).count();
        let after = self.text[at..].iter().take_while(same).count();
        (self.from, self.at) = (at - before, at + after);
        if self.secret {
            // Where its words begin is not told.
            (self.from, self.at) = (0, self.text.len());
        }
        self.typing = false;
    }

    /// True when the text is another one.
    pub(crate) fn edit(&mut self, edit: Edit) -> bool {
        let chosen = self.selection();
        match edit {
            Edit::Left { word, select } => {
                let at = match word {
                    true => self.word(true),
                    // Leaving a selection goes to its end.
                    false if !select && !chosen.is_empty() => chosen.start,
                    false => self.beside(true),
                };
                self.go(at, select);
            }
            Edit::Right { word, select } => {
                let at = match word {
                    true => self.word(false),
                    false if !select && !chosen.is_empty() => chosen.end,
                    false => self.beside(false),
                };
                self.go(at, select);
            }
            Edit::Home { select } => self.go(0, select),
            Edit::End { select } => self.go(self.text.len(), select),
            Edit::All => {
                self.from = 0;
                self.at = self.text.len();
            }
            Edit::Back { word } | Edit::Delete { word } => {
                if chosen.is_empty() {
                    let back = matches!(edit, Edit::Back { .. });
                    self.from = self.at;
                    self.at = match (word, back) {
                        (true, back) => self.word(back),
                        (false, true) => self.beside(true),
                        (false, false) => self.beside(false),
                    };
                }
                let gone = self.selection();
                let changed = !gone.is_empty();
                let at = gone.start;
                if changed {
                    self.mark(false);
                }
                self.text.drain(gone);
                self.go(at, false);
                return changed;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_goes_over_what_is_chosen_and_stops_at_the_limit() {
        let mut field = Field::new("hello", 8);
        field.edit(Edit::All);
        assert_eq!(field.selected(), "hello");
        assert!(field.write("año\nnuevo"));
        assert_eq!(field.text(), "año nuev");
        assert!(!field.write("x"), "there is no room");
        assert_eq!(field.up_to_caret(), "año nuev");
    }

    #[test]
    fn the_caret_moves_by_letters_and_by_words() {
        let mut field = Field::new("uno dos, tres", 80);
        let word = |select| Edit::Left { word: true, select };
        field.edit(word(false));
        assert_eq!(field.up_to_caret(), "uno dos, ");
        field.edit(word(true));
        assert_eq!(field.selected(), "dos, ");
        field.edit(Edit::Left {
            word: false,
            select: false,
        });
        assert_eq!(field.up_to_caret(), "uno ", "to the start of the selection");
        field.edit(Edit::Right {
            word: true,
            select: false,
        });
        assert_eq!(field.up_to_caret(), "uno dos, ");
        field.edit(Edit::Home { select: false });
        assert!(!field.edit(Edit::Back { word: false }));
        assert!(field.edit(Edit::Delete { word: true }));
        assert_eq!(field.text(), "dos, tres");
        field.edit(Edit::End { select: false });
        assert!(field.edit(Edit::Back { word: true }));
        assert_eq!(field.text(), "dos, ");
    }

    #[test]
    fn a_note_keeps_its_lines_and_goes_back_step_by_step() {
        let mut field = Field::new("a", 80).lined();
        for letter in ["b", "c"] {
            field.write(letter);
        }
        field.write("\n");
        field.write("one\r\ntwo");
        assert_eq!(field.real(), "abc\none\ntwo");
        assert!(field.step(true));
        assert_eq!(field.real(), "abc\n");
        assert!(field.step(true));
        assert!(field.step(true));
        assert_eq!(field.real(), "a", "letters in a row are one step");
        assert!(!field.step(true));
        assert!(field.step(false));
        assert_eq!(field.real(), "abc");
        field.write("x");
        assert!(!field.step(false), "another way was taken");
    }

    #[test]
    fn a_secret_is_only_points_for_who_looks() {
        let mut field = Field::new("abc", 80).hidden();
        field.edit(Edit::All);
        assert_eq!(
            (field.text(), field.selected()),
            ("•••".into(), "•••".into())
        );
        assert_eq!(field.real(), "abc");
        assert!(!format!("{field:?}").contains('a') || !format!("{field:?}").contains("abc"));
    }

    #[test]
    fn what_is_one_for_who_reads_is_one_for_the_caret() {
        let left = || Edit::Left {
            word: false,
            select: false,
        };
        for one in ["👩‍👩‍👧‍👦", "🇪🇸", "e\u{301}", "👍🏽", "❤️"] {
            let mut field = Field::new(&format!("a{one}"), 80);
            field.edit(left());
            assert_eq!(field.up_to_caret(), "a", "{one}");
            field.edit(Edit::Delete { word: false });
            assert_eq!(field.real(), "a", "{one}");
        }
        let mut field = Field::new("🇪🇸🇫🇷", 80);
        field.edit(Edit::Back { word: false });
        assert_eq!(field.real(), "🇪🇸");
    }

    #[test]
    fn a_word_is_chosen_whole() {
        let mut field = Field::new("uno dos-tres", 80);
        field.go(5, false);
        field.choose_word();
        assert_eq!(field.selected(), "dos");
        field.go(12, false);
        field.choose_word();
        assert_eq!(field.selected(), "tres");
        Field::new("", 80).choose_word();
        let mut key = Field::new("ab cd", 80).hidden();
        key.choose_word();
        assert_eq!(key.selected(), "•••••");
    }
}
