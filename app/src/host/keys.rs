//! A shortcut, from how it is written ("Ctrl+Alt+Space") to what Windows is
//! asked for.
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Shortcut {
    /// As Windows adds them: 1 Alt, 2 Ctrl, 4 Shift, 8 the key of Windows.
    pub mods: u32,
    pub key: u32,
}

impl Shortcut {
    pub(crate) fn id(&self) -> u32 {
        self.mods << 16 | self.key
    }
}

fn held(name: &str) -> Option<u32> {
    Some(match name {
        "alt" | "option" => 1,
        "ctrl" | "control" | "commandorcontrol" | "cmdorctrl" => 2,
        "shift" => 4,
        "super" | "win" | "meta" | "cmd" | "command" => 8,
        _ => return None,
    })
}

fn key(name: &str) -> Option<u32> {
    let bare = name.strip_prefix("key").or(name.strip_prefix("digit"));
    let bare = bare.filter(|rest| rest.len() == 1).unwrap_or(name);
    if let [one @ (b'a'..=b'z' | b'0'..=b'9')] = bare.as_bytes() {
        return Some(u32::from(one.to_ascii_uppercase()));
    }
    let number = |from: &str| name.strip_prefix(from)?.parse::<u32>().ok();
    if let Some(nth) = number("f").filter(|nth| (1..=24).contains(nth)) {
        return Some(0x6f + nth);
    }
    let pad = number("numpad").or(number("num"));
    if let Some(nth) = pad.filter(|nth| *nth < 10) {
        return Some(0x60 + nth);
    }
    Some(match name {
        "backspace" => 0x08,
        "tab" => 0x09,
        "enter" | "return" => 0x0d,
        "pause" => 0x13,
        "capslock" => 0x14,
        "escape" | "esc" => 0x1b,
        "space" => 0x20,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "arrowleft" | "left" => 0x25,
        "arrowup" | "up" => 0x26,
        "arrowright" | "right" => 0x27,
        "arrowdown" | "down" => 0x28,
        "printscreen" => 0x2c,
        "insert" => 0x2d,
        "delete" => 0x2e,
        "numpadmultiply" | "nummultiply" => 0x6a,
        "numpadadd" | "numadd" | "numplus" => 0x6b,
        "numpadsubtract" | "numsubtract" => 0x6d,
        "numpaddecimal" | "numdecimal" => 0x6e,
        "numpaddivide" | "numdivide" => 0x6f,
        "numlock" => 0x90,
        "scrolllock" => 0x91,
        "volumemute" | "audiovolumemute" => 0xad,
        "volumedown" | "audiovolumedown" => 0xae,
        "volumeup" | "audiovolumeup" => 0xaf,
        "mediatracknext" => 0xb0,
        "mediatrackprevious" | "mediatrackprev" => 0xb1,
        "mediastop" => 0xb2,
        "mediaplaypause" => 0xb3,
        ";" | "semicolon" => 0xba,
        "=" | "equal" => 0xbb,
        "," | "comma" => 0xbc,
        "-" | "minus" => 0xbd,
        "." | "period" => 0xbe,
        "/" | "slash" => 0xbf,
        "`" | "backquote" => 0xc0,
        "[" | "bracketleft" => 0xdb,
        "\\" | "backslash" => 0xdc,
        "]" | "bracketright" => 0xdd,
        "'" | "quote" => 0xde,
        _ => return None,
    })
}

impl FromStr for Shortcut {
    type Err = ();
    fn from_str(text: &str) -> Result<Self, ()> {
        let text = text.to_lowercase();
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let last = parts.pop().ok_or(())?;
        let mut mods = 0;
        for part in parts {
            mods |= held(part).ok_or(())?;
        }
        let key = key(last).ok_or(())?;
        Ok(Self { mods, key })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_is_what_windows_calls_it() {
        let of = |text: &str| text.parse::<Shortcut>().ok().map(|one| (one.mods, one.key));
        assert_eq!(of("Ctrl+Alt+Space"), Some((3, 0x20)));
        assert_eq!(of("Super+Shift+g"), Some((12, 0x47)));
        assert_eq!(of("Alt+1"), Some((1, 0x31)));
        assert_eq!(of("Alt+Digit1"), Some((1, 0x31)));
        assert_eq!(of("F12"), Some((0, 0x7b)));
        assert_eq!(of("Ctrl+F25"), None);
        for wrong in ["", "Ctrl", "Ctrl+", "Ctrl+Nonsense", "Foo+A", "Ctrl+A+B"] {
            assert_eq!(of(wrong), None, "{wrong}");
        }
    }
}
