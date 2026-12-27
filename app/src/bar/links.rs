//! The panels of what this PC is connected to: Wi-Fi, Bluetooth with its
//! headphones, the pages of Windows' settings and the lights.
use super::cards::Readings;
use super::gauge::{button, label, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::Words;
use crate::connectivity::{AudioDevice, WifiNetwork};

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Link {
    /// The radio of Bluetooth.
    Radio(bool),
    /// Headphones or speakers, by their address: connected or not.
    Audio(String, bool),
    /// A profile of the lights; None puts them out.
    Light(Option<String>),
    /// The program of the lights.
    Lamps,
    /// What can be seen and changed of a device, by its name: open or shut.
    More(String),
    /// Another speed of its pointer, and whether its wheel turns freely.
    Speed(String, u32),
    Wheel(String, bool),
}

/// What was asked of Windows for them. None until it answers.
#[derive(Default)]
pub(crate) struct Links {
    pub networks: Option<Vec<WifiNetwork>>,
    pub audio: Option<Vec<AudioDevice>>,
    pub lights: Option<Result<Vec<String>, String>>,
    /// What is being done, and what did not answer.
    pub busy: Option<String>,
    pub failed: Option<String>,
    /// What OpenLogi knows of each device, and the one that is open.
    pub fine: Option<Vec<crate::kin::logi::Fine>>,
    pub more: Option<String>,
}

const PAGES: [(&str, &str, &str); 9] = [
    ("settings", "conn.page.home", "ms-settings:"),
    ("wifi", "conn.page.network", "ms-settings:network"),
    ("bluetooth", "conn.page.devices", "ms-settings:bluetooth"),
    ("sun", "conn.page.display", "ms-settings:display"),
    ("volume", "conn.page.sound", "ms-settings:sound"),
    (
        "palette",
        "conn.page.personalize",
        "ms-settings:personalization",
    ),
    ("app", "conn.page.apps", "ms-settings:appsfeatures"),
    ("battery", "conn.page.power", "ms-settings:powersleep"),
    ("refresh", "conn.page.update", "ms-settings:windowsupdate"),
];

fn opens(page: &str) -> Act {
    Act::Launch(page.into(), Vec::new())
}

/// Two buttons side by side.
fn pair(cells: &mut Vec<Cell>, y: f32, both: [(&str, Act); 2]) -> f32 {
    let wide = (INNER - 8.0) / 2.0;
    for (at, (says, act)) in both.into_iter().enumerate() {
        let place = [PAD + at as f32 * (wide + 8.0), y, wide, 34.0];
        cells.push(button(place, "", Kind::Plain, says).does(act));
    }
    y + 42.0
}

impl Links {
    pub(crate) fn wifi(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        seen: &Readings,
        words: &Words,
    ) -> f32 {
        let now = match &seen.wifi {
            None => words.get("overhaul.loading").to_string(),
            Some(wifi) if !wifi.adapter => words.get("conn.noAdapter").into(),
            Some(wifi) if !wifi.connected => words.get("conn.offline").into(),
            Some(wifi) if wifi.ssid.is_empty() => words.get("conn.on").into(),
            Some(wifi) => format!("{} · {:.0}%", wifi.ssid, wifi.signal),
        };
        cells.push(Cell::new(
            [PAD, y, INNER, 30.0],
            said(15.0, true, false, false),
            now,
        ));
        y += 38.0;
        y = label(cells, y, words.get("conn.nearby"));
        match &self.networks {
            None => y = nothing(cells, y, words.get("overhaul.loading")),
            Some(all) if all.is_empty() => {
                y = nothing(cells, y, words.get("conn.noneNearby"));
            }
            Some(all) => {
                for one in all {
                    let glyph = [PAD + 4.0, y + 8.0, 16.0, 16.0];
                    cells.push(Cell::new(glyph, Look::Mark("wifi", Kind::Quiet), ""));
                    let name = [PAD + 32.0, y, INNER - 90.0, 32.0];
                    cells.push(Cell::new(name, said(13.0, false, false, false), &*one.ssid));
                    let level = [PAD + INNER - 54.0, y, 50.0, 32.0];
                    cells.push(Cell::new(level, Look::Side, format!("{}%", one.signal)));
                    y += 32.0;
                }
                y += 4.0;
            }
        }
        // Booki never joins a network itself: Windows' own list does that.
        pair(
            cells,
            y + 4.0,
            [
                (words.get("conn.connect"), opens("ms-availablenetworks:")),
                (
                    words.get("conn.wifiSettings"),
                    opens("ms-settings:network-wifi"),
                ),
            ],
        )
    }

    pub(crate) fn bluetooth(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        seen: &Readings,
        words: &Words,
    ) -> f32 {
        let name = words.get("w.bluetooth");
        match seen.bluetooth {
            None => y = nothing(cells, y, words.get("overhaul.loading")),
            Some(None) => y = nothing(cells, y, words.get("conn.noAdapter")),
            Some(Some(on)) => {
                cells.push(Cell::new([PAD, y, INNER, 44.0], Look::Plate, ""));
                let text = [PAD + 12.0, y, INNER - 80.0, 44.0];
                cells.push(Cell::new(text, said(13.0, true, false, false), name));
                let place = [PAD + INNER - 52.0, y + 12.0, 40.0, 20.0];
                let switch = Cell::new(place, Look::Switch, name).chosen(on);
                cells.push(switch.does(Act::Link(Link::Radio(!on))));
                y += 54.0;
            }
        }
        y = self.headphones(cells, y, words);
        pair(
            cells,
            y,
            [
                (
                    words.get("conn.btAdd"),
                    opens("ms-settings:connecteddevices"),
                ),
                (words.get("conn.btSettings"), opens("ms-settings:bluetooth")),
            ],
        )
    }

    /// Those paired over Bluetooth, each with what can be done now.
    pub(crate) fn headphones(&self, cells: &mut Vec<Cell>, mut y: f32, words: &Words) -> f32 {
        let Some(all) = self.audio.as_ref().filter(|all| !all.is_empty()) else {
            return y;
        };
        y = label(cells, y, words.get("conn.audio"));
        for one in all {
            let busy = self.busy.as_ref() == Some(&one.address);
            let state = match one.connected {
                true if busy => "conn.disconnecting",
                false if busy => "conn.connecting",
                _ if self.failed.as_ref() == Some(&one.address) => "conn.noAnswer",
                true => "conn.connected",
                false => "conn.notConnected",
            };
            cells.push(Cell::new([PAD, y, INNER, 48.0], Look::Plate, ""));
            let glyph = [PAD + 12.0, y + 16.0, 16.0, 16.0];
            cells.push(Cell::new(glyph, Look::Mark("headphones", Kind::Plain), ""));
            let room = INNER - 150.0;
            let name = [PAD + 38.0, y + 6.0, room, 18.0];
            cells.push(Cell::new(name, said(13.0, true, false, false), &*one.name));
            let sub = [PAD + 38.0, y + 24.0, room, 16.0];
            cells.push(Cell::new(
                sub,
                said(11.5, false, true, false),
                words.get(state),
            ));
            if !busy {
                let says = words.get(if one.connected {
                    "conn.disconnect"
                } else {
                    "conn.connect"
                });
                let place = [PAD + INNER - 104.0, y + 9.0, 96.0, 30.0];
                let act = Act::Link(Link::Audio(one.address.clone(), !one.connected));
                cells.push(
                    button(place, "", Kind::Plain, says)
                        .does(act)
                        .says(&*one.name),
                );
            }
            y += 54.0;
        }
        y + 2.0
    }

    pub(crate) fn lights(&self, cells: &mut Vec<Cell>, mut y: f32, words: &Words) -> f32 {
        let known = match &self.lights {
            None => return nothing(cells, y, words.get("overhaul.loading")),
            Some(Err(_)) => {
                // It is a complement, which has its page.
                y = nothing(cells, y, words.get("widget.lightingDesc"));
                let page = Act::Settings(Some("plugins".into()));
                let says = words.get("plugins.turnOn");
                let place = [PAD, y, INNER, 34.0];
                cells.push(button(place, "", Kind::Primary, says).does(page));
                return y + 42.0;
            }
            Some(Ok(known)) => known,
        };
        if known.is_empty() {
            y = nothing(cells, y, words.get("rgb.none"));
        }
        let mut row = |y: f32, glyph, says: &str, act: Act, key: &str| {
            let busy = self.busy.as_deref() == Some(key);
            let look = Look::Row {
                glyph,
                kind: Kind::Plain,
                next: false,
            };
            let cell = Cell::new([PAD - 4.0, y, INNER + 8.0, 34.0], look, says);
            cells.push(if busy {
                cell.says("…")
            } else {
                cell.does(act)
            });
        };
        for name in known {
            let act = Act::Link(Link::Light(Some(name.clone())));
            row(y, "lightbulb", name, act, name);
            y += 36.0;
        }
        row(
            y,
            "moon",
            words.get("rgb.off"),
            Act::Link(Link::Light(None)),
            "",
        );
        row(
            y + 36.0,
            "external",
            words.get("rgb.open"),
            Act::Link(Link::Lamps),
            "__open",
        );
        y + 74.0
    }
}

/// The pages of Windows' settings people go to most.
pub(crate) fn pages(cells: &mut Vec<Cell>, y: f32, words: &Words) -> f32 {
    let side = (INNER - 12.0) / 3.0;
    const TALL: f32 = 78.0;
    for (at, (glyph, says, page)) in PAGES.into_iter().enumerate() {
        let place = [
            PAD + (at % 3) as f32 * (side + 6.0),
            y + (at / 3) as f32 * (TALL + 6.0),
            side,
            TALL,
        ];
        let cell = Cell::new(place, Look::Door(glyph), words.get(says));
        cells.push(cell.does(opens(page)));
    }
    y + 3.0 * (TALL + 6.0)
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    fn says(cells: &[Cell]) -> Vec<&str> {
        cells.iter().map(|cell| cell.name.as_str()).collect()
    }

    #[test]
    fn headphones_offer_the_other_thing_and_wait_while_they_answer() {
        let device = |address: &str, connected| AudioDevice {
            name: address.to_uppercase(),
            address: address.into(),
            connected,
        };
        let mut links = Links {
            audio: Some(vec![device("a", true), device("b", false)]),
            ..Default::default()
        };
        let drawn = |links: &Links| {
            let mut cells = Vec::new();
            links.headphones(&mut cells, 0.0, words("en"));
            cells
        };
        let acts = |cells: &[Cell]| -> Vec<Act> {
            cells.iter().filter_map(|cell| cell.act.clone()).collect()
        };
        assert_eq!(
            acts(&drawn(&links)),
            [
                Act::Link(Link::Audio("a".into(), false)),
                Act::Link(Link::Audio("b".into(), true))
            ]
        );
        links.busy = Some("a".into());
        links.failed = Some("b".into());
        let cells = drawn(&links);
        assert_eq!(acts(&cells).len(), 1, "one that is busy is left alone");
        let said = says(&cells);
        assert!(said.contains(&"Disconnecting…"), "{said:?}");
        assert!(said.contains(&"No answer. Is it on and nearby?"));
    }

    #[test]
    fn without_an_adapter_there_is_nothing_to_turn_on() {
        let links = Links::default();
        let mut seen = Readings {
            bluetooth: Some(None),
            ..Default::default()
        };
        let switch = |seen: &Readings| {
            let mut cells = Vec::new();
            links.bluetooth(&mut cells, 0.0, seen, words("es"));
            cells.into_iter().find(|cell| cell.look == Look::Switch)
        };
        assert!(switch(&seen).is_none());
        seen.bluetooth = Some(Some(true));
        let switch = switch(&seen).unwrap();
        assert_eq!(switch.on, Some(true));
        assert_eq!(switch.act, Some(Act::Link(Link::Radio(false))));
    }

    #[test]
    fn every_page_of_windows_has_its_door() {
        let mut cells = Vec::new();
        pages(&mut cells, 0.0, words("de"));
        assert_eq!(cells.len(), 9);
        assert!(cells.iter().all(|cell| !cell.name.is_empty()));
    }
}
