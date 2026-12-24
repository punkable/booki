//! What the launcher works out while someone types: sums, percentages and
//! conversions. The same rules as the pages' (src/dock/calc.js), and like
//! there nothing leaves the PC.
use super::words::Words;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Unit {
    kind: String,
    symbol: String,
    factor: f64,
    names: Vec<String>,
}
#[derive(Deserialize)]
struct Units {
    natural: HashMap<String, String>,
    units: Vec<Unit>,
}

fn units() -> &'static Units {
    static ALL: OnceLock<Units> = OnceLock::new();
    ALL.get_or_init(|| {
        serde_json::from_str(include_str!("units.json")).expect("the units are well written")
    })
}

fn unit_of(name: &str) -> Option<&'static Unit> {
    let name: String = super::hunt::plain(name).split_whitespace().collect();
    let named = |unit: &&Unit| unit.names.iter().any(|one| super::hunt::plain(one) == name);
    // The last one that has it, as in the pages.
    units().units.iter().rev().find(named)
}

fn natural(unit: &Unit) -> Option<&'static Unit> {
    let wanted = units().natural.get(&unit.symbol)?;
    units().units.iter().find(|unit| unit.symbol == *wanted)
}

fn convert(value: f64, from: &Unit, to: &Unit) -> Option<f64> {
    if from.kind != to.kind {
        return None;
    }
    if from.kind != "temperature" {
        return Some(value * from.factor / to.factor);
    }
    let kelvin = match from.symbol.as_str() {
        "°C" => value + 273.15,
        "°F" => (value + 459.67) / 1.8,
        _ => value,
    };
    // Colder than there is.
    (kelvin >= 0.0).then_some(match to.symbol.as_str() {
        "°C" => kelvin - 273.15,
        "°F" => kelvin * 1.8 - 459.67,
        _ => kelvin,
    })
}

/// "1.234,5" and "1,234.5" both mean 1234.5. With one kind of separator, it
/// groups thousands only where the language writes them that way.
fn read_number(text: &str, group: char) -> Option<f64> {
    let (dot, comma) = (text.rfind('.'), text.rfind(','));
    if let (Some(dot), Some(comma)) = (dot, comma) {
        let (decimal, other) = if dot > comma { ('.', ',') } else { (',', '.') };
        return text.replace(other, "").replace(decimal, ".").parse().ok();
    }
    let sep = match (dot, comma) {
        (Some(_), _) => '.',
        (_, Some(_)) => ',',
        _ => return text.parse().ok(),
    };
    let parts: Vec<&str> = text.split(sep).collect();
    let threes = parts[1..].iter().all(|part| part.len() == 3);
    let thousands =
        threes && parts[0].len() <= 3 && parts[0] != "0" && (parts.len() > 2 || sep == group);
    if thousands {
        return parts.concat().parse().ok();
    }
    (parts.len() == 2)
        .then(|| parts.join(".").parse().ok())
        .flatten()
}

#[derive(Clone, Copy, Debug)]
enum Token {
    Number(f64),
    Pi,
    Work(fn(f64) -> f64),
    Op(char),
}

fn function(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "sqrt" | "raiz" => f64::sqrt,
        "abs" => f64::abs,
        "round" => f64::round,
        "sin" => |v| v.to_radians().sin(),
        "cos" => |v| v.to_radians().cos(),
        "tan" => |v| v.to_radians().tan(),
        "log" => f64::log10,
        "ln" => f64::ln,
        _ => return None,
    })
}

fn tokens(text: &str, group: char) -> Option<Vec<Token>> {
    let text = text
        .to_lowercase()
        .replace(['×', '·'], "*")
        .replace('÷', "/")
        .replace('−', "-")
        .replace('√', "sqrt")
        .replace('π', "pi");
    let all: Vec<char> = text.chars().collect();
    let (mut at, mut out) = (0, Vec::new());
    while at < all.len() {
        let from = at;
        let c = all[at];
        if c.is_whitespace() {
            at += 1;
        } else if c.is_ascii_digit() {
            while at < all.len() && (all[at].is_ascii_digit() || matches!(all[at], '.' | ',')) {
                at += 1;
            }
            // "3," is a number and something else.
            while !all[at - 1].is_ascii_digit() {
                at -= 1;
            }
            let number: String = all[from..at].iter().collect();
            out.push(Token::Number(read_number(&number, group)?));
        } else if c.is_ascii_lowercase() {
            while at < all.len() && all[at].is_ascii_lowercase() {
                at += 1;
            }
            let word: String = all[from..at].iter().collect();
            out.push(match word.as_str() {
                "x" => Token::Op('*'),
                "pi" => Token::Pi,
                word => Token::Work(function(word)?),
            });
        } else if "-+*/^()%".contains(c) {
            at += 1;
            out.push(Token::Op(c));
        } else {
            return None;
        }
    }
    Some(out)
}

struct Sum {
    all: Vec<Token>,
    at: usize,
    depth: usize,
}

impl Sum {
    fn next_is(&mut self, ops: &str) -> Option<char> {
        match self.all.get(self.at) {
            Some(Token::Op(op)) if ops.contains(*op) => {
                self.at += 1;
                Some(*op)
            }
            _ => None,
        }
    }
    /// Its value, and whether it was a percentage, which waits to see of what.
    fn sum(&mut self) -> Option<(f64, bool)> {
        let mut left = self.product()?;
        while let Some(sign) = self.next_is("+-") {
            let right = self.product()?;
            let by = if right.1 { left.0 * right.0 } else { right.0 };
            left = (
                if sign == '+' {
                    left.0 + by
                } else {
                    left.0 - by
                },
                false,
            );
        }
        Some(left)
    }
    fn product(&mut self) -> Option<(f64, bool)> {
        let mut left = self.power()?;
        loop {
            let sign = self.next_is("*/");
            // "2(3+4)" and "2 pi" multiply; "2 3" is not a sum.
            let goes_on = matches!(
                self.all.get(self.at),
                Some(Token::Op('(') | Token::Work(_) | Token::Pi)
            );
            if sign.is_none() && !goes_on {
                return Some(left);
            }
            let right = self.power()?.0;
            left = (
                if sign == Some('/') {
                    left.0 / right
                } else {
                    left.0 * right
                },
                false,
            );
        }
    }
    fn power(&mut self) -> Option<(f64, bool)> {
        let sign = match self.next_is("+-") {
            Some('-') => -1.0,
            _ => 1.0,
        };
        let base = self.value()?;
        if self.next_is("^").is_some() {
            return Some((sign * base.0.powf(self.power()?.0), false));
        }
        Some((sign * base.0, base.1))
    }
    fn value(&mut self) -> Option<(f64, bool)> {
        self.depth += 1;
        if self.depth > 200 {
            return None;
        }
        let token = *self.all.get(self.at)?;
        self.at += 1;
        let value = match token {
            Token::Number(value) => value,
            Token::Pi => std::f64::consts::PI,
            Token::Work(work) => work(self.value()?.0),
            Token::Op('(') => {
                let value = self.sum()?.0;
                self.next_is(")")?;
                value
            }
            Token::Op(_) => return None,
        };
        Some(match self.next_is("%") {
            Some(_) => (value / 100.0, true),
            None => (value, false),
        })
    }
}

/// The value of a sum. "80 + 15%" is 92, as on any calculator.
fn calculate(text: &str, group: char) -> Option<f64> {
    let all = tokens(text, group).filter(|all| !all.is_empty())?;
    let mut sum = Sum {
        all,
        at: 0,
        depth: 0,
    };
    let (value, _) = sum.sum()?;
    (sum.at == sum.all.len() && value.is_finite()).then_some(value)
}

/// With this many decimals at most, and no zeros at the end.
fn fixed(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        let text = text.trim_end_matches('0').trim_end_matches('.');
        return if text == "-0" {
            "0".into()
        } else {
            text.into()
        };
    }
    text
}

/// Up to so many figures, without the dust of binary fractions.
fn write(value: f64, figures: i32, group: char, decimal: char) -> String {
    let size = value.abs();
    if size > 0.0 && !(1e-6..1e15).contains(&size) {
        let text = format!("{value:.6e}");
        let (number, power) = text.split_once('e').unwrap_or((&text, "0"));
        let number = number.trim_end_matches('0').trim_end_matches('.');
        return format!("{number}e{power}");
    }
    let digits = if size >= 1.0 {
        (figures - (size.log10().floor() as i32 + 1)).max(0)
    } else if figures > 6 {
        8
    } else {
        6
    };
    let text = fixed(value, digits.min(8) as usize);
    let (sign, text) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest.to_string()),
        None => ("", text),
    };
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    // Spanish and Portuguese leave four figures together.
    let mut out = String::new();
    for (at, digit) in whole.chars().enumerate() {
        if at > 0 && (whole.len() - at) % 3 == 0 {
            out.push(group);
        }
        out.push(digit);
    }
    if !rest.is_empty() {
        out.push(decimal);
        out.push_str(rest);
    }
    format!("{sign}{out}")
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Answer {
    pub text: String,
    /// Without thousands, to be pasted.
    pub copy: String,
    pub from: String,
}

/// One of these words between two things: where, as bytes.
fn between<'a>(text: &'a str, words: &[&str]) -> Vec<(&'a str, &'a str)> {
    let lower = text.to_lowercase();
    if lower.len() != text.len() {
        return Vec::new();
    }
    let mut all = Vec::new();
    for word in words {
        let word = format!(" {word} ");
        all.extend(
            lower
                .match_indices(&word)
                // A few letters are longer in lower case, others shorter.
                .filter_map(|(at, _)| Some((at, text.get(..at)?, text.get(at + word.len()..)?))),
        );
    }
    all.sort_by_key(|(at, ..)| *at);
    all.into_iter().map(|(_, a, b)| (a, b)).collect()
}

/// "10 km" → "10" and "km".
fn amount(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    let last = text.char_indices().rev().find(|(at, c)| {
        let digit = c.is_ascii_digit() || *c == ')';
        // "m2" and "km2" are units.
        let of_unit = text[..*at].ends_with(char::is_alphabetic);
        digit && !of_unit
    });
    let (at, c) = last?;
    let (number, unit) = text.split_at(at + c.len_utf8());
    let unit = unit.trim();
    (!unit.is_empty()).then_some((number, unit))
}

/// What it works out to, or None when it is just something to look for.
pub(crate) fn answer(query: &str, words: &Words) -> Option<Answer> {
    let text = query.trim();
    let text = text.strip_suffix('=').unwrap_or(text).trim();
    if text.chars().count() > 200 || !text.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let (group, decimal) = words.marks();
    let reads = if group == '.' { '.' } else { ',' };
    let result = |value: f64, unit: &str| {
        // A conversion reads better short; what is copied keeps the rest.
        let figures = if unit.is_empty() { 10 } else { 6 };
        let shown = write(value, figures, group, decimal);
        let copy = if shown.contains('e') {
            shown.clone()
        } else {
            let exact: f64 = format!("{value:.11e}").parse().unwrap_or(value);
            fixed(exact, 8).replace('.', &decimal.to_string())
        };
        Answer {
            text: if unit.is_empty() {
                shown
            } else {
                format!("{shown} {unit}")
            },
            copy,
            from: text.into(),
        }
    };

    if let Some((part, rest)) = text.split_once('%') {
        let rest = rest.trim_start();
        let of = ["de ", "del ", "of ", "von ", "d'", "d’"]
            .iter()
            .find_map(|word| {
                let lower = rest.to_lowercase();
                lower
                    .starts_with(word)
                    .then(|| rest.get(word.len()..))
                    .flatten()
            });
        if let Some(of) = of {
            let (part, whole) = (calculate(part, reads)?, calculate(of, reads)?);
            return Some(result(part / 100.0 * whole, ""));
        }
    }

    // "10 km a millas", or "10 km" on its own.
    let to = [
        "a", "en", "to", "in", "para", "em", "vers", "nach", "zu", "->", "→", "=",
    ];
    let mut pieces: Vec<(&str, Option<&str>)> = between(text, &to)
        .into_iter()
        .map(|(left, right)| (left, Some(right)))
        .collect();
    pieces.push((text, None));
    for (left, target) in pieces {
        let Some((number, unit)) = amount(left) else {
            continue;
        };
        let Some(from) = unit_of(unit) else { continue };
        let to = match target {
            Some(target) => unit_of(target),
            None => natural(from),
        };
        let Some(to) = to.filter(|to| to.symbol != from.symbol) else {
            continue;
        };
        let value = calculate(number, reads).and_then(|value| convert(value, from, to));
        if let Some(value) = value {
            return Some(result(value, &to.symbol));
        }
    }

    // A number alone, a date or a phone number is something to look for.
    let bare = |c: char| c.is_ascii_digit() || c == '.' || c == ',' || c.is_whitespace();
    if text.chars().all(bare) {
        return None;
    }
    let groups: Vec<&str> = text.split(['-', '/', '.']).collect();
    let digits = |part: &&str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    let phone = groups.len() == 2 && text.contains('-');
    if groups.iter().all(digits) && (groups.len() > 2 || phone) {
        return None;
    }
    calculate(text, reads).map(|value| result(value, ""))
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    fn says(query: &str, lang: &str) -> Option<String> {
        answer(query, words(lang)).map(|answer| answer.text)
    }

    // The same cases as tests/calc.test.mjs.
    #[test]
    fn letters_that_change_length_in_lower_case_break_nothing() {
        for text in [
            "\u{130}\u{1e9e} in km",
            "\u{130} to \u{1e9e}",
            "10% \u{212a}de 5",
            "\u{1e9e}\u{130}a in \u{130}\u{1e9e}",
        ] {
            for words in [&["in", "to"][..], &["a"][..]] {
                let _ = between(text, words);
            }
        }
    }

    #[test]
    fn sums_follow_the_usual_order() {
        let tau = 2.0 * std::f64::consts::PI;
        let all = [
            ("2+3*4", 14.0),
            ("(2+3)*4", 20.0),
            ("2^3^2", 512.0),
            ("-2^2", -4.0),
            ("10 / 4", 2.5),
            ("2(3+4)", 14.0),
            ("3 x 4", 12.0),
            ("sqrt 16 + 1", 5.0),
            ("2 pi", tau),
            ("0.1+0.2", 0.1 + 0.2),
        ];
        for (text, value) in all {
            assert_eq!(calculate(text, ','), Some(value), "{text}");
        }
        for bad in ["2+", "(2", "2 3", "2**3", "alert(1)", "2)", "", "1/0"] {
            assert_eq!(calculate(bad, ','), None, "{bad}");
        }
    }

    #[test]
    fn percentages_and_numbers_are_read_as_the_language_does() {
        let all = [
            ("15% de 80", "es", "12"),
            ("15% of 80", "en", "12"),
            ("80 + 15%", "en", "92"),
            ("80 - 15%", "en", "68"),
            ("200 * 10%", "en", "20"),
            ("1,5 * 2", "es", "3"),
            ("0.1+0.2", "en", "0.3"),
            ("12345,5 * 2", "de", "24.691"),
            ("12345.5 * 2", "en", "24,691"),
        ];
        for (text, lang, value) in all {
            assert_eq!(says(text, lang).as_deref(), Some(value), "{text}");
        }
        assert_eq!(read_number("1.234,5", ','), Some(1234.5));
        assert_eq!(read_number("1,234.5", ','), Some(1234.5));
        assert_eq!(read_number("1.500", '.'), Some(1500.0));
        assert_eq!(read_number("1.500", ','), Some(1.5));
        assert_eq!(answer("10/4", words("es")).unwrap().copy, "2,5");
        assert_eq!(answer("12345,5 * 2", words("de")).unwrap().copy, "24691");
    }

    #[test]
    fn units_convert_in_any_of_the_languages() {
        let all = [
            ("10 km a millas", "es", "6,21371 mi"),
            ("10 miles in km", "en", "16.0934 km"),
            ("72 f to c", "en", "22.2222 °C"),
            ("3 h en min", "es", "180 min"),
            ("100 km/h to mph", "en", "62.1371 mph"),
            ("6 Fuss nach cm", "de", "182,88 cm"),
            ("20 °c en °f", "es", "68 °F"),
            ("5 m2 to ft2", "en", "53.8196 ft²"),
        ];
        for (text, lang, value) in all {
            assert_eq!(says(text, lang).as_deref(), Some(value), "{text}");
        }
        let pounds = answer("2 kg", words("en")).unwrap();
        assert_eq!(
            (pounds.text.as_str(), pounds.copy.as_str()),
            ("4.40925 lb", "4.40924524")
        );
        assert_eq!(says("10 km to kg", "en"), None);
        assert_eq!(says("-300 c to f", "en"), None);
    }

    #[test]
    fn things_to_look_for_are_left_alone() {
        let all = [
            "7",
            "7-zip",
            "2024",
            "1.234",
            "office 365",
            "22-12-2026",
            "2026/12/22",
            "555-1234",
            "photoshop",
            "3d",
            "windows 11",
            "5 apps",
        ];
        for text in all {
            assert_eq!(says(text, "en"), None, "{text}");
        }
    }
}
