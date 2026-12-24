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
        }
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
    pub(crate) fn before(&self) -> String {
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

    /// Put the caret somewhere, taking the selection along or not.
    pub(crate) fn go(&mut self, at: usize, select: bool) {
        self.at = at.min(self.text.len());
        if !select {
            self.from = self.at;
        }
    }

    /// Write over the selection. One line: what breaks it becomes a space.
    pub(crate) fn write(&mut self, more: &str) -> bool {
        let gone = self.selection();
        let room = self.most.saturating_sub(self.text.len() - gone.len());
        let more: Vec<char> = more
            .chars()
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .filter(|c| !c.is_control())
            .take(room)
            .collect();
        if more.is_empty() && gone.is_empty() {
            return false;
        }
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

    /// True when the text is another one.
    pub(crate) fn edit(&mut self, edit: Edit) -> bool {
        let chosen = self.selection();
        match edit {
            Edit::Left { word, select } => {
                let at = match word {
                    true => self.word(true),
                    // Leaving a selection goes to its end.
                    false if !select && !chosen.is_empty() => chosen.start,
                    false => self.at.saturating_sub(1),
                };
                self.go(at, select);
            }
            Edit::Right { word, select } => {
                let at = match word {
                    true => self.word(false),
                    false if !select && !chosen.is_empty() => chosen.end,
                    false => self.at + 1,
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
                        (false, true) => self.at.saturating_sub(1),
                        (false, false) => (self.at + 1).min(self.text.len()),
                    };
                }
                let gone = self.selection();
                let changed = !gone.is_empty();
                let at = gone.start;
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
        assert_eq!(field.before(), "año nuev");
    }

    #[test]
    fn the_caret_moves_by_letters_and_by_words() {
        let mut field = Field::new("uno dos, tres", 80);
        let word = |select| Edit::Left { word: true, select };
        field.edit(word(false));
        assert_eq!(field.before(), "uno dos, ");
        field.edit(word(true));
        assert_eq!(field.selected(), "dos, ");
        field.edit(Edit::Left {
            word: false,
            select: false,
        });
        assert_eq!(field.before(), "uno ", "to the start of the selection");
        field.edit(Edit::Right {
            word: true,
            select: false,
        });
        assert_eq!(field.before(), "uno dos, ");
        field.edit(Edit::Home { select: false });
        assert!(!field.edit(Edit::Back { word: false }));
        assert!(field.edit(Edit::Delete { word: true }));
        assert_eq!(field.text(), "dos, tres");
        field.edit(Edit::End { select: false });
        assert!(field.edit(Edit::Back { word: true }));
        assert_eq!(field.text(), "dos, ");
    }
}
