//! "Write it for me": what is typed in the launcher becomes a text that is
//! ready to send. Only what is typed goes to OpenCode; what comes back is on
//! the screen until the person copies it, and it can be asked for shorter, more
//! formal or in another language.
use super::sheet::{Act, Cell, Kind, Look};
use super::words::Words;
use crate::util::plain;
use serde_json::{json, Value};

const WIDE: f32 = 432.0;
const PAD: f32 = 12.0;
const INNER: f32 = WIDE - PAD * 2.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Write {
    Shorter,
    Formal,
    /// In the other language of who writes: English, or Spanish.
    Other,
    Copy,
}

/// What is written for them, or on its way.
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Wrote {
    /// What was asked for.
    pub asked: String,
    pub text: String,
    pub thinks: bool,
    pub failed: Option<String>,
    /// Which question the answer belongs to.
    pub number: u32,
}

pub(crate) const RULES: &str = "The person asks you to write something for them. \"text\" is what \
    they want said, in their own words. Write it as they would send it themselves: natural, in the \
    first person, in the language of \"text\" unless it asks for another one, no longer than it \
    needs. Say nothing they did not say: no made-up names, dates, prices or excuses, and no gaps \
    to fill in like [name]. No title, notes nor quotation marks around it; a subject only if they \
    ask for a whole email. When there is \"before\", that is what you wrote for them, and \"change\" \
    is the only thing to change in it: \"shorter\", \"formal\", or \"to\" and a language. Answer \
    {\"text\": \"what you wrote\"}.";

/// How someone begins who orders it to be written, in the languages of Booki…
const ORDERS: [&str; 37] = [
    "escribe",
    "escribeme",
    "escribele",
    "redacta",
    "redactame",
    "responde",
    "respondele",
    "contesta",
    "contestale",
    "dile",
    "diles",
    "write",
    "reply",
    "answer",
    "draft",
    "compose",
    "tell",
    "escreve",
    "escreva",
    "redige",
    "redija",
    "responda",
    "diga",
    "ecris",
    "ecrivez",
    "reponds",
    "repondez",
    "redigez",
    "dis",
    "dites",
    "schreib",
    "schreibe",
    "antworte",
    "verfasse",
    "formuliere",
    "sag",
    "sage",
];
/// …and who may be saying that, or something to remember.
const NAMES: [&str; 19] = [
    "escribir",
    "redactar",
    "responder",
    "contestar",
    "correo",
    "mensaje",
    "email",
    "mail",
    "message",
    "escrever",
    "redigir",
    "mensagem",
    "ecrire",
    "repondre",
    "rediger",
    "courriel",
    "schreiben",
    "antworten",
    "nachricht",
];

/// It asks for something to be written, from its first word: `true` when it can
/// hardly be anything else.
pub(crate) fn begins(query: &str) -> Option<bool> {
    let query = plain(query);
    let mut words = query.split_whitespace();
    let first = words.next().unwrap_or("").trim_end_matches([',', ':']);
    if words.count() < 2 {
        return None;
    }
    match (ORDERS.contains(&first), NAMES.contains(&first)) {
        (true, _) => Some(true),
        (_, true) => Some(false),
        _ => None,
    }
}

/// What goes: what was typed, and of what was written already, what to change.
pub(crate) fn asks(wrote: &Wrote, change: Option<Write>, language: &str) -> Value {
    let change = match change {
        Some(Write::Shorter) => "shorter",
        Some(Write::Formal) => "formal",
        Some(Write::Other) if language == "en" => "to Spanish",
        Some(Write::Other) => "to English",
        _ => return json!({ "text": wrote.asked }),
    };
    json!({ "text": wrote.asked, "before": wrote.text, "change": change })
}

impl Wrote {
    pub(crate) fn answered(&mut self, answer: Result<Value, String>) {
        self.thinks = false;
        let text = answer.and_then(|answer| {
            let text = crate::assistant::help::text_of(&answer, "text", 4_000);
            text.ok_or_else(|| "answer".into())
        });
        match text {
            Ok(text) => (self.text, self.failed) = (text, None),
            Err(why) => self.failed = Some(why),
        }
    }

    /// Under the line where it is typed, from `top` on.
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        top: f32,
        (copied, words): (bool, &Words),
        measure: &dyn Fn(&str, f32, i32) -> f32,
    ) -> f32 {
        let said = |size, quiet, middle| Look::Words {
            size,
            bold: false,
            quiet,
            middle,
        };
        let tall = |text: &str, size: f32, room: f32| {
            let of = |line: &str| (measure(line, size, 400) / (room - 6.0)).ceil().max(1.0);
            text.lines().map(of).sum::<f32>() * size * 1.38 + 2.0
        };
        let mut y = top;
        if let Some(why) = self.failed.as_ref().filter(|_| !self.thinks) {
            let key = match why.as_str() {
                "secret" | "long" | "key" | "off" => format!("help.{why}"),
                _ => "help.failed".into(),
            };
            let says = words.get(&key);
            let room = INNER - 54.0;
            let high = tall(says, 12.5, room) + 20.0;
            cells.push(Cell::new([PAD, y, INNER, high], Look::Told(2), ""));
            let at = [PAD + 42.0, y + 10.0, room, high - 20.0];
            cells.push(Cell::new(at, said(12.5, false, false), says));
            y += high + 10.0;
        }
        if self.text.is_empty() {
            if self.thinks {
                cells.push(Cell::new([PAD, y + 8.0, INNER, 26.0], Look::Dots, ""));
                let at = [PAD, y + 38.0, INNER, 22.0];
                cells.push(Cell::new(
                    at,
                    said(12.5, true, true),
                    words.get("write.thinks"),
                ));
                y += 70.0;
            }
            return y;
        }
        let room = INNER - 28.0;
        let high = tall(&self.text, 14.0, room);
        cells.push(Cell::new([PAD, y, INNER, high + 24.0], Look::Plate, ""));
        let at = [PAD + 14.0, y + 12.0, room, high];
        cells.push(Cell::new(at, said(14.0, self.thinks, false), &*self.text));
        y += high + 34.0;
        if self.thinks {
            cells.push(Cell::new(
                [PAD, y, INNER, 34.0],
                Look::Dots,
                words.get("write.thinks"),
            ));
            return y + 42.0;
        }
        let mut x = PAD;
        let button = |x: f32, says: &str, kind: Kind| {
            let long = (measure(says, 13.0, 600) + 26.0).ceil();
            let glyph = "";
            Cell::new([x, y, long, 34.0], Look::Button { glyph, kind }, says)
        };
        let says = words.get(if copied {
            "launcher.copied"
        } else {
            "launcher.copy"
        });
        let mut copy = button(0.0, says, Kind::Primary);
        copy.at[0] = PAD + INNER - copy.at[2];
        for (key, what) in [
            ("write.shorter", Write::Shorter),
            ("write.formal", Write::Formal),
            ("write.other", Write::Other),
        ] {
            let one = button(x, words.get(key), Kind::Plain);
            let end = x + one.at[2];
            if end > copy.at[0] - 6.0 {
                break;
            }
            cells.push(one.does(Act::Write(what)));
            x = end + 6.0;
        }
        cells.push(copy.does(Act::Write(Write::Copy)));
        y + 42.0
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    fn drawn(wrote: &Wrote, language: &str) -> (Vec<Cell>, f32) {
        let mut cells = Vec::new();
        let measure = |text: &str, size: f32, _: i32| text.chars().count() as f32 * size * 0.52;
        let end = wrote.cells(&mut cells, 56.0, (false, words(language)), &measure);
        (cells, end)
    }

    #[test]
    fn it_is_known_when_something_is_to_be_written() {
        for yes in [
            "responde que sí, pero mejor el jueves",
            "Escríbeme un correo para pedir vacaciones",
            "write a note to my landlord",
            "écris un message à Ana",
        ] {
            assert_eq!(begins(yes), Some(true), "{yes}");
        }
        for maybe in ["correo a Ana a las 8", "responder a Juan mañana"] {
            assert_eq!(begins(maybe), Some(false), "{maybe}");
        }
        for no in ["mail", "escribe", "abre el correo de Ana", "message app"] {
            assert_eq!(begins(no), None, "{no}");
        }
    }

    #[test]
    fn only_what_was_typed_goes_and_what_to_change() {
        let mut wrote = Wrote {
            asked: "di que sí".into(),
            ..Default::default()
        };
        assert_eq!(asks(&wrote, None, "es"), json!({ "text": "di que sí" }));
        wrote.answered(Ok(json!({ "text": " Sí, claro. " })));
        assert_eq!(wrote.text, "Sí, claro.");
        let about = asks(&wrote, Some(Write::Other), "es");
        assert_eq!(
            (&about["before"], &about["change"]),
            (&json!("Sí, claro."), &json!("to English"))
        );
        assert_eq!(
            asks(&wrote, Some(Write::Other), "en")["change"],
            "to Spanish"
        );
        // One that fails does not lose what there was.
        wrote.answered(Err("net".into()));
        assert!(wrote.failed.is_some() && wrote.text == "Sí, claro.");
    }

    #[test]
    fn a_long_text_has_all_its_lines_and_the_buttons_fit() {
        let wrote = Wrote {
            asked: "x".into(),
            text: "Hola, Ana:\n\nTe escribo para decirte que sí, que cuenta conmigo, y que me viene mejor el jueves por la tarde que el miércoles.\n\nUn saludo".into(),
            ..Default::default()
        };
        for language in ["en", "es", "pt", "fr", "de"] {
            let (cells, end) = drawn(&wrote, language);
            let text = cells.iter().find(|cell| cell.name == wrote.text).unwrap();
            assert!(text.at[3] > 14.0 * 1.35 * 6.0);
            let buttons: Vec<_> = cells.iter().filter(|cell| cell.act.is_some()).collect();
            assert!(buttons.len() >= 3, "{language}");
            for two in buttons.windows(2) {
                assert!(two[0].at[0] + two[0].at[2] < two[1].at[0], "{language}");
            }
            let last = buttons.last().unwrap();
            assert_eq!(last.act, Some(Act::Write(Write::Copy)));
            assert!((last.at[0] + last.at[2] - (WIDE - PAD)).abs() < 1.0 && end > last.at[1]);
        }
        let waits = Wrote {
            thinks: true,
            ..Default::default()
        };
        assert!(drawn(&waits, "es")
            .0
            .iter()
            .any(|cell| cell.look == Look::Dots));
    }
}
