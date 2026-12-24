//! The temperatures and fans of this PC, in the panel of the system: what
//! LibreHardwareMonitor reads, or how it is turned on.
use super::gauge::{button, label, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::Words;
use crate::colour::Rgb;
use crate::sensors::Sensor;

#[derive(Default)]
pub(crate) struct Warmth {
    /// None until it answers; then nothing when it does not.
    pub read: Option<Option<Vec<Sensor>>>,
    /// The program is on this PC.
    pub there: bool,
    /// It was turned on and its first readings come.
    pub waits: bool,
    pub error: Option<String>,
}

fn heat(celsius: f64) -> Rgb {
    match celsius {
        hot if hot >= 80.0 => [0xe5, 0x48, 0x4d],
        warm if warm >= 65.0 => [0xf5, 0xa5, 0x24],
        _ => [0x30, 0xa4, 0x6c],
    }
}

impl Warmth {
    pub(crate) fn cells(&self, cells: &mut Vec<Cell>, mut y: f32, words: &Words) -> f32 {
        let Some(read) = &self.read else { return y };
        y = label(
            cells,
            y + 2.0,
            words.get("plugins.librehardwaremonitor.gain"),
        );
        let line = |cells: &mut Vec<Cell>, y: f32, says: &str, tall: f32| {
            let look = said(12.5, false, true, false);
            cells.push(Cell::new([PAD + 2.0, y, INNER - 4.0, tall], look, says));
            y + tall + 8.0
        };
        if self.waits {
            return line(cells, y, words.get("sensors.waiting"), 20.0);
        }
        let Some(all) = read else {
            if let Some(error) = &self.error {
                y = line(cells, y, error, 36.0);
            }
            let (says, key, act) = if self.there {
                ("sensors.off", "sensors.start", Act::Warm)
            } else {
                let page = Act::Settings(Some("plugins".into()));
                ("plugins.librehardwaremonitor.desc", "plugins.turnOn", page)
            };
            y = line(cells, y, words.get(says), 54.0);
            let place = [PAD, y, INNER, 34.0];
            cells.push(button(place, "thermometer", Kind::Plain, words.get(key)).does(act));
            return y + 42.0;
        };
        if all.is_empty() {
            return line(cells, y, words.get("sensors.none"), 20.0);
        }
        for one in all {
            let glyph = match one.part {
                "cpu" | "gpu" | "disk" => one.part,
                "board" => "memory",
                _ => "thermometer",
            };
            cells.push(Cell::new([PAD, y, INNER, 44.0], Look::Plate, ""));
            let mark = [PAD + 12.0, y + 14.0, 16.0, 16.0];
            cells.push(Cell::new(mark, Look::Mark(glyph, Kind::Plain), ""));
            let fans = one
                .fans
                .iter()
                .map(|turns| words.with("sensors.fans", "n", &format!("{turns:.0}")));
            let fans = fans.collect::<Vec<_>>().join(" · ");
            let room = INNER - 116.0;
            let name = said(13.0, true, false, false);
            let (top, tall) = if fans.is_empty() {
                (0.0, 44.0)
            } else {
                (5.0, 18.0)
            };
            cells.push(Cell::new(
                [PAD + 38.0, y + top, room, tall],
                name,
                &*one.name,
            ));
            if !fans.is_empty() {
                let place = [PAD + 38.0, y + 22.0, room, 16.0];
                cells.push(Cell::new(place, said(11.5, false, true, false), fans));
            }
            if let Some(celsius) = one.celsius {
                let dot = [PAD + INNER - 20.0, y + 17.0, 10.0, 10.0];
                cells.push(Cell::new(dot, Look::Swatch(heat(celsius)), ""));
                let place = [PAD + INNER - 86.0, y, 60.0, 44.0];
                cells.push(Cell::new(place, Look::Side, format!("{celsius:.0} °C")));
            }
            y += 52.0;
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    #[test]
    fn it_tells_the_readings_or_how_to_have_them() {
        let told = |warmth: &Warmth| {
            let mut cells = Vec::new();
            warmth.cells(&mut cells, 0.0, words("en"));
            cells
        };
        let mut warmth = Warmth::default();
        assert!(told(&warmth).is_empty(), "nothing before it is known");
        warmth.read = Some(None);
        let act = |cells: &[Cell]| cells.iter().find_map(|cell| cell.act.clone());
        assert!(matches!(act(&told(&warmth)), Some(Act::Settings(_))));
        warmth.there = true;
        assert_eq!(act(&told(&warmth)), Some(Act::Warm));
        warmth.read = Some(Some(vec![Sensor {
            name: "Ryzen".into(),
            part: "cpu",
            celsius: Some(54.4),
            fans: vec![890.0],
        }]));
        let cells = told(&warmth);
        for says in ["Ryzen", "54 °C", "890 RPM"] {
            assert!(cells.iter().any(|cell| cell.name == says), "{says}");
        }
    }
}
