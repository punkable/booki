//! The code an app sends to sign in, found in what a notification says. All of
//! it happens on this PC, and nothing of it is kept.

/// Words that go with one, by how they begin, in the languages of Booki.
const HINTS: [&str; 22] = [
    "code",
    "codigo",
    "kode",
    "verif",
    "passcode",
    "otp",
    "2fa",
    "pin",
    "clave",
    "token",
    "senha",
    "acesso",
    "acceso",
    "login",
    "signin",
    "anmeld",
    "bestatig",
    "einmal",
    "sicherheits",
    "connexion",
    "securite",
    "seguridad",
];
/// A code too, but of something else.
const OTHERS: [&str; 12] = [
    "postal",
    "zip",
    "barras",
    "barcode",
    "promo",
    "descuento",
    "desconto",
    "discount",
    "cupon",
    "coupon",
    "gutschein",
    "reduction",
];

/// Small letters and no accents: as they are looked for.
fn plain(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    }
}

/// A run of what is not a space, and where it begins.
struct Word {
    at: usize,
    text: String,
}

fn words(text: &str) -> Vec<Word> {
    let mut all: Vec<Word> = Vec::new();
    let mut open = false;
    for (at, c) in text.chars().enumerate() {
        if c.is_whitespace() {
            open = false;
            continue;
        }
        if !open {
            all.push(Word {
                at,
                text: String::new(),
            });
            open = true;
        }
        if let Some(word) = all.last_mut() {
            word.text.push(c);
        }
    }
    all
}

/// What is around a word and is not of it: brackets, a full stop.
fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

fn hint(word: &str) -> bool {
    let word: String = bare(word).chars().map(plain).collect();
    HINTS.iter().any(|hint| match *hint {
        // Whole: "pinta" is not a pin.
        "pin" | "otp" | "2fa" => word == *hint,
        hint => word.starts_with(hint),
    })
}

/// What a word alone could be a code of: only digits, digits after a letter
/// and a dash (as G-123456), or capitals and digits.
fn alone(word: &str) -> Option<String> {
    let money = |c: char| "€$£%".contains(c);
    if word.contains(money) || word.starts_with('+') || word.contains("://") {
        return None;
    }
    let word = bare(word);
    let digits = word.chars().filter(char::is_ascii_digit).count();
    if let Some((letter, rest)) = word.split_once('-') {
        let short =
            (1..=2).contains(&letter.len()) && letter.chars().all(|c| c.is_ascii_uppercase());
        let number = (4..=8).contains(&rest.len()) && rest.chars().all(|c| c.is_ascii_digit());
        if short && number {
            return Some(rest.into());
        }
        // 123-456
        let half =
            |text: &str| (3..=4).contains(&text.len()) && text.chars().all(|c| c.is_ascii_digit());
        return (half(letter) && half(rest)).then(|| format!("{letter}{rest}"));
    }
    if !word.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    if digits == word.len() {
        return (4..=8).contains(&digits).then(|| word.into());
    }
    let capitals = word
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    let mixed = capitals && digits >= 2 && (5..=8).contains(&word.len());
    mixed.then(|| word.into())
}

/// A part of one that was written in two: "482 913".
fn half(word: &str) -> Option<&str> {
    let word = bare(word);
    let whole = (3..=4).contains(&word.len()) && word.chars().all(|c| c.is_ascii_digit());
    whole.then_some(word)
}

/// The code there is in it, without spaces.
pub(crate) fn find(text: &str) -> Option<String> {
    let all = words(text);
    let plainly: String = text.chars().map(plain).collect();
    let others = OTHERS.iter().any(|other| plainly.contains(other));
    let hints: Vec<usize> = all
        .iter()
        .filter(|word| hint(&word.text))
        .map(|word| word.at)
        .collect();
    if hints.is_empty() || others {
        return None;
    }
    let mut best: Option<(usize, String)> = None;
    let mut skip = false;
    for (nth, word) in all.iter().enumerate() {
        if std::mem::take(&mut skip) {
            continue;
        }
        let next = all.get(nth + 1);
        let after = |nth: usize| all.get(nth).map_or("", |word| word.text.as_str());
        let measure = |word: &str| {
            let word: String = bare(word).chars().map(plain).collect();
            [
                "min", "hour", "hora", "stund", "heure", "sec", "seg", "sek", "eur", "usd", "dias",
                "days",
            ]
            .iter()
            .any(|unit| word.starts_with(unit))
        };
        let two = half(&word.text).zip(next.and_then(|next| half(&next.text)));
        // Digits that go on are a telephone number.
        let goes_on = |at: usize| after(at).chars().next().is_some_and(|c| c.is_ascii_digit());
        let whole_before = nth > 0 && after(nth - 1).chars().any(|c| c.is_ascii_digit());
        let (code, used) = match two {
            Some((a, b)) if a.len() == b.len() => {
                if goes_on(nth + 2) || whole_before {
                    skip = true;
                    continue;
                }
                (format!("{a}{b}"), 2)
            }
            _ => match alone(&word.text) {
                Some(code) => (code, 1),
                None => continue,
            },
        };
        if measure(after(nth + used)) {
            continue;
        }
        skip = used == 2;
        // How far it is from what announces it. A year is one only when it is
        // told right there.
        let far = hints
            .iter()
            .map(|at| at.abs_diff(word.at))
            .min()
            .unwrap_or(usize::MAX);
        let told = nth > 0 && {
            let before = after(nth - 1);
            let word: String = bare(before).chars().map(plain).collect();
            before.ends_with(':') || ["es", "is", "ist", "est", "e", "lautet"].contains(&&*word)
        };
        let year = code.len() == 4 && matches!(&code[..2], "19" | "20");
        if year && !told || far > 120 {
            continue;
        }
        // Six digits are what almost all of them are.
        let far = if code.len() == 6 { far / 2 } else { far };
        if best.as_ref().is_none_or(|(had, _)| far < *had) {
            best = Some((far, code));
        }
    }
    best.map(|(_, code)| code)
}

/// As it is read: in two halves when it is long.
pub(crate) fn read(code: &str) -> String {
    match code.len() {
        6 | 8 if code.is_ascii() => {
            let (a, b) = code.split_at(code.len() / 2);
            format!("{a} {b}")
        }
        _ => code.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_found_as_they_are_sent() {
        for (text, code) in [
            ("Tu código de verificación es 482913", "482913"),
            ("482 913 is your login code", "482913"),
            ("G-582104 é o seu código de verificação do Google", "582104"),
            ("Your code: 4821. It expires in 10 minutes", "4821"),
            (
                "Votre code de connexion : 771 204. Ne le partagez pas",
                "771204",
            ),
            ("Ihr Einmalpasscode lautet 90817263", "90817263"),
            ("Código de acesso 123-456", "123456"),
            ("Enter code K7Q2XM to sign in", "K7Q2XM"),
            ("Banco: clave 5519 para tu compra de 2300 EUR", "5519"),
            ("Tu código es 2024", "2024"),
        ] {
            assert_eq!(find(text).as_deref(), Some(code), "{text}");
        }
    }

    #[test]
    fn what_is_not_a_code_is_left_alone() {
        for text in [
            "Ana: nos vemos a las 17:30",
            "Tu pedido 482913 ha salido",
            "Llámame al +34 600 123 456, es sobre el código",
            "Código postal 28013",
            "20% de descuento con el código 4821",
            "El código del 2023 ya no vale; mira la web nueva cuando puedas y me dices",
            "Reunión de código en 1500 minutos",
            "Pinta 4 paredes y 1200 vallas",
            "",
        ] {
            assert_eq!(find(text), None, "{text}");
        }
    }

    #[test]
    fn it_is_read_in_halves() {
        assert_eq!(read("482913"), "482 913");
        assert_eq!(read("4821"), "4821");
        assert_eq!(read("12345678"), "1234 5678");
    }

    #[test]
    fn no_message_can_end_the_dock() {
        let all = [
            "Tu código es 123 456. No lo compartas.",
            "G-482913 is your verification code",
            "Your code: AB12-CD34 (expires in 10 min)",
        ];
        crate::util::batter::texts(&all, |text| {
            if let Some(code) = find(text) {
                read(&code);
            }
            read(text);
        });
    }
}
