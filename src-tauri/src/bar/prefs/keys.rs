//! Shortcuts: what was pressed, as it is kept ("Ctrl+Alt+Space"), and how a
//! language calls its keys.

/// What a key is called when it is kept. None for one that only goes with
/// others, or that is not known.
fn named(key: u16) -> Option<String> {
    let name = match key {
        0x30..=0x39 | 0x41..=0x5a => return Some(char::from(key as u8).to_string()),
        0x70..=0x87 => return Some(format!("F{}", key - 0x6f)),
        0x08 => "Backspace",
        0x0d => "Enter",
        0x20 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "ArrowLeft",
        0x26 => "ArrowUp",
        0x27 => "ArrowRight",
        0x28 => "ArrowDown",
        0x2d => "Insert",
        0x2e => "Delete",
        0xba => ";",
        0xbb => "=",
        0xbc => ",",
        0xbd => "-",
        0xbe => ".",
        0xbf => "/",
        0xc0 => "`",
        0xdb => "[",
        0xdc => "\\",
        0xdd => "]",
        0xde => "'",
        _ => return None,
    };
    Some(name.into())
}

/// The shortcut that was pressed, or None while it is not a whole one.
pub(crate) fn accelerator(key: u16, [ctrl, alt, shift, win]: [bool; 4]) -> Option<String> {
    let with = [
        (ctrl, "Ctrl"),
        (alt, "Alt"),
        (shift, "Shift"),
        (win, "Super"),
    ];
    let mut all: Vec<String> = with
        .iter()
        .filter(|(held, _)| *held)
        .map(|(_, name)| (*name).into())
        .collect();
    if all.is_empty() {
        return None;
    }
    all.push(named(key)?);
    Some(all.join("+"))
}

/// As the keyboards of a language have them written.
pub(crate) fn spoken(kept: &str, lang: &str) -> String {
    let one = |key: &str| -> String {
        let said = match (lang, key) {
            (_, "Super") => "Win",
            ("es", "Shift") => "Mayús",
            ("es", "Space") => "Espacio",
            ("es", "Enter") => "Entrar",
            ("es", "Backspace") => "Retroceso",
            ("es", "Delete") => "Supr",
            ("es", "Home") => "Inicio",
            ("es", "End") => "Fin",
            ("es", "PageUp") => "RePág",
            ("es", "PageDown") => "AvPág",
            ("pt", "Space") => "Espaço",
            ("fr", "Shift") => "Maj",
            ("fr", "Space") => "Espace",
            ("fr", "Enter") => "Entrée",
            ("fr", "Backspace") => "Retour arrière",
            ("fr", "Delete") => "Suppr",
            ("fr", "Insert") => "Inser",
            ("fr", "Home") => "Origine",
            ("fr", "End") => "Fin",
            ("fr", "PageUp") => "Pg préc",
            ("fr", "PageDown") => "Pg suiv",
            ("de", "Ctrl") => "Strg",
            ("de", "Shift") => "Umschalt",
            ("de", "Space") => "Leertaste",
            ("de", "Enter") => "Eingabe",
            ("de", "Backspace") => "Rücktaste",
            ("de", "Delete") => "Entf",
            ("de", "Insert") => "Einfg",
            ("de", "Home") => "Pos1",
            ("de", "End") => "Ende",
            ("de", "PageUp") => "Bild auf",
            ("de", "PageDown") => "Bild ab",
            (_, "ArrowLeft") => "←",
            (_, "ArrowUp") => "↑",
            (_, "ArrowRight") => "→",
            (_, "ArrowDown") => "↓",
            (_, key) => key,
        };
        said.into()
    };
    let all: Vec<String> = kept
        .split('+')
        .filter(|key| !key.is_empty())
        .map(one)
        .collect();
    all.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_needs_a_key_and_one_that_is_held() {
        let ctrl = [true, false, false, false];
        assert_eq!(accelerator(0x20, ctrl).unwrap(), "Ctrl+Space");
        assert_eq!(
            accelerator(0x4b, [true, false, true, false]).unwrap(),
            "Ctrl+Shift+K"
        );
        assert_eq!(
            accelerator(0x74, [false, true, false, false]).unwrap(),
            "Alt+F5"
        );
        assert_eq!(accelerator(0x11, ctrl), None, "only what is held");
        assert_eq!(accelerator(0x41, [false; 4]), None, "a letter alone");
        assert_eq!(spoken("Ctrl+Shift+Space", "de"), "Strg+Umschalt+Leertaste");
        assert_eq!(spoken("", "es"), "");
    }

    #[test]
    fn every_shortcut_it_gives_is_one_windows_can_take() {
        use tauri_plugin_global_shortcut::Shortcut;
        let ctrl = [true, false, false, false];
        for key in 0..=0xff_u16 {
            if let Some(kept) = accelerator(key, ctrl) {
                assert!(kept.parse::<Shortcut>().is_ok(), "{kept}");
            }
        }
    }
}
