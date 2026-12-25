//! The panel of OpenCode: what it is doing, what is left of its plan and what
//! it used each day. What it does not say is not guessed.
use super::cards::{local, tokens, Coding, Readings};
use super::gauge::{button, label, load_tone, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::{Now, Words};
use crate::colour::Rgb;

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Mind {
    /// To its window.
    Go(isize),
    /// Look again.
    Look,
}

#[derive(Default)]
pub(crate) struct Minds {
    pub windows: Vec<isize>,
    /// One of them asks for attention.
    pub calls: bool,
    /// The window that was chosen is not there any more.
    pub gone: bool,
}

/// Its own black, whatever the theme: the mark on it is always seen.
pub(crate) const GROUND: Rgb = [24, 24, 24];

/// "3 min", or what it comes to.
pub(crate) fn lasted(ms: i64) -> String {
    match (ms / 60_000).max(0) {
        0 => "< 1 min".to_string(),
        minutes @ 1..60 => format!("{minutes} min"),
        minutes if minutes % 60 == 0 => format!("{} h", minutes / 60),
        minutes => format!("{} h {} min", minutes / 60, minutes % 60),
    }
}

/// Hundredths of a cent as they are read: "$0.42", or nothing for nothing.
pub(crate) fn dollars(cost: u64) -> Option<String> {
    let whole = cost as f64 / 10_000.0;
    match whole {
        whole if whole <= 0.0 => None,
        whole if whole < 0.01 => Some("< $0.01".into()),
        whole => Some(format!("${whole:.2}")),
    }
}

/// What it is doing, in a line, and whether that asks to be looked at.
pub(crate) fn state(seen: &Readings, now: &Now, words: &Words) -> (String, bool) {
    let (state, since) = (&*seen.works.0, seen.works.1);
    match state {
        "working" => {
            let time = lasted(now.ms - since);
            (words.with("opencode.working", "time", &time), false)
        }
        "error" => (words.get("opencode.stopped").into(), true),
        _ if seen.coding.last > 0 => {
            let when = words.ago(now.ms, seen.coding.last * 1000);
            (words.with("opencode.lastAt", "time", &when), false)
        }
        _ => (words.get("opencode.idle").into(), false),
    }
}

impl Minds {
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        y: f32,
        (seen, now): (&Readings, &Now),
        measure: &dyn Fn(&str) -> f32,
        words: &Words,
    ) -> f32 {
        let y = self.itself(cells, y, (seen, now), words);
        let y = plan(cells, y, (&seen.coding, now), measure, words);
        let y = used(cells, y, (&seen.coding, now), measure, words);
        lines(cells, y, words.get("opencode.source"), measure)
    }

    fn itself(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        (seen, now): (&Readings, &Now),
        words: &Words,
    ) -> f32 {
        if self.gone {
            y = nothing(cells, y, words.get("sessions.gone"));
        }
        let (mut says, mut loud) = state(seen, now, words);
        if self.calls {
            (says, loud) = (words.get("dock.attention").into(), true);
        }
        let place = [PAD, y, INNER, 54.0];
        let card = Cell::new(place, Look::Plate, format!("OpenCode · {says}"));
        let window = self.windows.first();
        cells.push(match window {
            Some(window) => card
                .says(words.get("sessions.return"))
                .does(Act::Mind(Mind::Go(*window))),
            None => card,
        });
        let chip = [PAD + 11.0, y + 11.0, 32.0, 32.0];
        cells.push(Cell::new(chip, Look::Emblem("ai-opencode", GROUND), ""));
        let room = INNER - 92.0;
        let place = [PAD + 54.0, y + 9.0, room, 18.0];
        cells.push(Cell::new(place, said(13.5, true, false, false), "OpenCode"));
        let place = [PAD + 54.0, y + 28.0, room, 17.0];
        cells.push(Cell::new(place, said(12.0, loud, !loud, false), says));
        if window.is_some() {
            let place = [PAD + INNER - 28.0, y + 20.0, 14.0, 14.0];
            cells.push(Cell::new(place, Look::Mark("external", Kind::Quiet), ""));
        }
        y + 64.0
    }
}

fn plan(
    cells: &mut Vec<Cell>,
    y: f32,
    (coding, now): (&Coding, &Now),
    measure: &dyn Fn(&str) -> f32,
    words: &Words,
) -> f32 {
    let mut y = label(cells, y, words.get("opencode.plan"));
    if coding.windows.is_empty() && coding.key {
        return lines(cells, y, words.get("opencode.noPlan"), measure) + 4.0;
    }
    if coding.windows.is_empty() {
        y = lines(cells, y, words.get("opencode.connectHint"), measure);
        let page = Act::Settings(Some("assistant".into()));
        let place = [PAD, y, INNER, 34.0];
        let says = words.get("opencode.connect");
        cells.push(button(place, "sparkles", Kind::Plain, says).does(page));
        return y + 46.0;
    }
    let tall = 12.0 + coding.windows.len() as f32 * 40.0;
    cells.push(Cell::new([PAD, y, INNER, tall], Look::Plate, ""));
    for (nth, one) in coding.windows.iter().enumerate() {
        let y = y + 11.0 + nth as f32 * 40.0;
        let of = match one.label.as_str() {
            "week" => words.get("w.aiWeek"),
            "month" => words.get("w.aiMonth"),
            other => other,
        };
        let place = [PAD + 12.0, y, 70.0, 17.0];
        cells.push(Cell::new(place, said(12.5, true, false, false), of));
        if let Some(when) = local(one.resets_at, now) {
            let when = words.with("w.aiResets", "time", &words.weekday_time(&when));
            let place = [PAD + 82.0, y, INNER - 190.0, 17.0];
            cells.push(Cell::new(place, said(11.5, false, true, false), when));
        }
        let left = (100.0 - one.percent).clamp(0.0, 100.0);
        let says = format!("{left:.0}% {}", words.get("w.aiRemaining"));
        let place = [PAD + INNER - 122.0, y, 110.0, 17.0];
        cells.push(Cell::new(place, Look::Side, says));
        let bar = Look::Bar(left / 100.0, Some(load_tone(one.percent)));
        let place = [PAD + 12.0, y + 22.0, INNER - 24.0, 6.0];
        cells.push(Cell::new(place, bar, ""));
    }
    y + tall + 12.0
}

fn used(
    cells: &mut Vec<Cell>,
    y: f32,
    (coding, now): (&Coding, &Now),
    measure: &dyn Fn(&str) -> f32,
    words: &Words,
) -> f32 {
    const TALL: f32 = 128.0;
    let y = label(cells, y, words.get("opencode.week"));
    let Some(today) = coding.days.last() else {
        return lines(cells, y, words.get("opencode.notHere"), measure) + 4.0;
    };
    cells.push(Cell::new([PAD, y, INNER, TALL], Look::Plate, ""));
    let counted = |n: u64| words.with("w.aiTokens", "n", &tokens(n));
    let told = |day: &super::cards::Day| {
        let answers = words.with("opencode.answers", "n", &day.answers.to_string());
        let all = [Some(counted(day.tokens)), Some(answers), dollars(day.cost)];
        all.into_iter().flatten().collect::<Vec<_>>().join(" · ")
    };
    let sums = coding.days.iter().fold(Default::default(), |all, day| {
        let super::cards::Day {
            answers,
            tokens,
            cost,
        } = all;
        super::cards::Day {
            answers: answers + day.answers,
            tokens: tokens + day.tokens,
            cost: cost + day.cost,
        }
    });
    for (nth, (says, of)) in [("opencode.today", today), ("opencode.sevenDays", &sums)]
        .into_iter()
        .enumerate()
    {
        let y = y + 9.0 + nth as f32 * 19.0;
        let place = [PAD + 12.0, y, 76.0, 17.0];
        let name = said(12.0, true, false, false);
        cells.push(Cell::new(place, name, words.get(says)));
        let place = [PAD + 88.0, y, INNER - 100.0, 17.0];
        cells.push(Cell::new(place, said(12.0, false, true, false), told(of)));
    }
    let most = coding.days.iter().map(|day| day.tokens).max().unwrap_or(0);
    let parts = coding.days.iter();
    let parts = parts.map(|day| day.tokens as f32 / most.max(1) as f32);
    let place = [PAD + 12.0, y + 52.0, INNER - 24.0, 50.0];
    cells.push(Cell::new(place, Look::Columns(parts.collect()), ""));
    let wide = (INNER - 24.0) / coding.days.len() as f32;
    for nth in 0..coding.days.len() {
        let ago = coding.days.len() - 1 - nth;
        let day = (usize::from(now.weekday) + 7 - ago % 7) % 7;
        let name: String = words.weekday_name(day as u8).chars().take(2).collect();
        let place = [PAD + 12.0 + nth as f32 * wide, y + 105.0, wide, 15.0];
        cells.push(Cell::new(place, said(10.5, ago == 0, ago > 0, true), name));
    }
    y + TALL + 10.0
}

/// A quiet text in as many lines as it takes.
fn lines(cells: &mut Vec<Cell>, y: f32, says: &str, measure: &dyn Fn(&str) -> f32) -> f32 {
    // It is measured a little bigger than it is written: there is room.
    let many = (measure(says) / (INNER - 20.0)).ceil().max(1.0);
    let tall = many * 17.0 + 4.0;
    let look = said(12.0, false, true, false);
    cells.push(Cell::new([PAD + 2.0, y, INNER - 4.0, tall], look, says));
    y + tall + 6.0
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;
    use serde_json::json;

    fn told(coding: serde_json::Value, works: &str) -> Vec<Cell> {
        let now = super::super::words::tests::NOW;
        let seen = Readings {
            coding: serde_json::from_value(coding).unwrap(),
            works: (works.into(), now.ms - 125_000),
            ..Default::default()
        };
        let mut cells = Vec::new();
        let measure = |text: &str| text.chars().count() as f32 * 7.0;
        Minds::default().cells(&mut cells, 0.0, (&seen, &now), &measure, words("en"));
        cells
    }

    #[test]
    fn what_is_left_and_what_was_used_are_told_and_nothing_is_made_up() {
        let mut days = vec![json!({}); 7];
        days[5] = json!({ "answers": 4, "tokens": 2_000, "cost": 9_000 });
        days[6] = json!({ "answers": 2, "tokens": 1_000, "cost": 3_300 });
        let all = json!({ "here": true, "key": true, "days": days,
            "windows": [{ "label": "5h", "percent": 38 }, { "label": "week", "percent": 90 }] });
        let cells = told(all, "working");
        let has = |says: &str| cells.iter().any(|cell| cell.name.contains(says));
        for says in [
            "Working · 2 min",
            "62% left",
            "10% left",
            "1 K tokens · 2 answers · $0.33",
            "3 K tokens · 6 answers · $1.23",
        ] {
            assert!(has(says), "{says}: {cells:?}");
        }
        assert!(cells
            .iter()
            .any(|cell| cell.look == Look::Columns(vec![0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.5])));
    }

    #[test]
    fn without_a_key_or_sessions_it_says_so_and_offers_the_way() {
        let cells = told(json!({}), "");
        let goes = Act::Settings(Some("assistant".into()));
        assert!(cells.iter().any(|cell| cell.act.as_ref() == Some(&goes)));
        assert!(!cells.iter().any(|cell| cell.name.contains('%')));
        let with = told(json!({ "key": true }), "");
        assert!(!with.iter().any(|cell| cell.act.as_ref() == Some(&goes)));
    }

    #[test]
    fn money_and_time_are_short() {
        assert_eq!(dollars(0), None);
        assert_eq!(dollars(12).as_deref(), Some("< $0.01"));
        assert_eq!(dollars(12_345).as_deref(), Some("$1.23"));
        assert_eq!(
            [lasted(5), lasted(3_600_000), lasted(5_400_000)],
            ["< 1 min", "1 h", "1 h 30 min"]
        );
    }
}
