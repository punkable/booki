//! The panel of the AI tools: their windows and what each one is doing, and
//! how much of a plan is used. What this PC's records do not say is not
//! guessed.
use super::cards::{agent_colour, agent_glyph, local, tokens, Provider, Readings, Style};
use super::gauge::{label, load_tone, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::{Now, Words};

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Mind {
    /// To the window of one of them.
    Go(String, isize),
    /// Look again.
    Look,
    /// How they are found, told or not.
    How,
}

#[derive(Default)]
pub(crate) struct Minds {
    /// Whose windows are open, and the ones that ask for attention.
    pub windows: Option<Vec<(String, isize)>>,
    pub calls: Vec<isize>,
    /// The window that was chosen is not there any more.
    pub gone: bool,
    pub how: bool,
}

#[derive(Clone, PartialEq, Debug)]
struct Session {
    of: String,
    state: String,
    window: Option<isize>,
    number: Option<usize>,
}

pub(crate) fn name_of(id: &str) -> String {
    match id {
        "claude-app" => "Claude".into(),
        "claude" => "Claude Code".into(),
        "chatgpt" => "ChatGPT".into(),
        "opencode" => "OpenCode".into(),
        "hermes" => "Hermes Agent".into(),
        id => {
            let mut letters = id.chars();
            let first = letters.next().map(char::to_uppercase);
            first.into_iter().flatten().chain(letters).collect()
        }
    }
}

fn rank(state: &str) -> u8 {
    match state {
        "attention" | "waiting" => 0,
        "error" => 1,
        "working" => 2,
        "done" => 3,
        _ => 4,
    }
}

/// What a tool says is not of one of its windows. With several, its state goes
/// over a numbered list instead of a guess.
fn sessions(
    windows: &[(String, isize)],
    states: &[(String, String)],
    only: &str,
    calls: &[isize],
) -> Vec<Session> {
    let mut all: Vec<(String, Vec<isize>, String)> = Vec::new();
    let mut of = |id: &str| -> usize {
        let at = all.iter().position(|(own, ..)| own == id);
        at.unwrap_or_else(|| {
            all.push((id.into(), Vec::new(), "idle".into()));
            all.len() - 1
        })
    };
    let windows: Vec<(usize, isize)> = windows.iter().map(|(id, one)| (of(id), *one)).collect();
    let states = states.iter().filter(|(_, state)| state != "idle");
    let states: Vec<(usize, &String)> = states.map(|(id, state)| (of(id), state)).collect();
    for (at, window) in windows {
        if window != 0 && !all[at].1.contains(&window) {
            all[at].1.push(window);
        }
    }
    for (at, state) in states {
        all[at].2.clone_from(state);
    }
    all.retain(|(id, ..)| {
        only.is_empty() || id == only || (only == "claude" && id == "claude-app")
    });
    let mut rows = Vec::new();
    for (id, windows, state) in all {
        let several = windows.len() > 1;
        if windows.is_empty() || (several && state != "idle") {
            rows.push(Session {
                of: id.clone(),
                state: state.clone(),
                window: None,
                number: None,
            });
        }
        for (nth, window) in windows.into_iter().enumerate() {
            let own = if several { "idle" } else { &state };
            let calls = calls.contains(&window) && rank(own) > 1;
            rows.push(Session {
                of: id.clone(),
                state: if calls { "attention" } else { own }.into(),
                window: Some(window),
                number: several.then_some(nth + 1),
            });
        }
    }
    rows.sort_by_key(|row| rank(&row.state));
    rows
}

impl Minds {
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        (style, seen, now): (&Style, &Readings, &Now),
        measure: &dyn Fn(&str) -> f32,
        words: &Words,
    ) -> f32 {
        let view = style.text("aiView");
        let only = style.text("provider");
        if matches!(view, "activity" | "both") {
            y = label(cells, y, words.get("sessions.activity"));
            if self.gone {
                y = nothing(cells, y, words.get("sessions.gone"));
            }
            let private = style.on("privateActivity");
            y = match &self.windows {
                None => nothing(cells, y, words.get("overhaul.loading")),
                Some(windows) => {
                    let all = sessions(windows, &seen.agents, only, &self.calls);
                    activity(cells, y, &all, private, words)
                }
            };
        }
        if view == "activity" {
            return y;
        }
        if view == "both" {
            y = label(cells, y + 4.0, words.get("w.ai"));
        }
        let plans = seen.plans.iter();
        let plans: Vec<&Provider> = plans
            .filter(|plan| only.is_empty() || plan.id == only)
            .collect();
        y = usage(
            cells,
            y,
            (&plans, style.on("quotaOnly")),
            now,
            measure,
            words,
        );
        let glyph = if self.how {
            "chevron-up"
        } else {
            "chevron-down"
        };
        let title = words.get("panelFlow.aiDetection");
        let look = Look::Button {
            glyph,
            kind: Kind::Quiet,
        };
        cells.push(Cell::new([PAD, y, INNER, 32.0], look, title).does(Act::Mind(Mind::How)));
        y += 36.0;
        if self.how {
            for key in ["panelFlow.aiSources", "w.aiLocal"] {
                y = lines(cells, y, words.get(key), measure);
            }
        }
        y
    }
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

fn activity(
    cells: &mut Vec<Cell>,
    mut y: f32,
    all: &[Session],
    private: bool,
    words: &Words,
) -> f32 {
    if all.is_empty() {
        return nothing(cells, y, words.get("sessions.none"));
    }
    for row in all {
        let name = name_of(&row.of);
        let key = match row.state.as_str() {
            "working" => "notch.agentWorking",
            "waiting" => "notch.agentPaused",
            "error" => "notch.agentError",
            "done" => "notch.agentDone",
            "attention" => "dock.attention",
            _ => "sessions.idle",
        };
        let mut state = words.with(key, "agent", "").trim().to_string();
        if let Some(number) = row.number {
            state += &format!(" · {number}");
        }
        let place = [PAD, y, INNER, 50.0];
        let says = format!("{name} · {state}");
        let card = Cell::new(place, Look::Plate, says);
        cells.push(match row.window {
            Some(window) => card
                .says(words.get("sessions.return"))
                .does(Act::Mind(Mind::Go(row.of.clone(), window))),
            None => card,
        });
        let chip = [PAD + 10.0, y + 10.0, 30.0, 30.0];
        let look = Look::Emblem(agent_glyph(&row.of), agent_colour(&row.of));
        cells.push(Cell::new(chip, look, ""));
        let room = INNER - 90.0;
        let mut top = y + 16.0;
        if !private {
            let place = [PAD + 52.0, y + 7.0, room, 18.0];
            cells.push(Cell::new(place, said(13.0, true, false, false), name));
            top = y + 26.0;
        }
        let loud = rank(&row.state) < 2;
        let place = [PAD + 52.0, top, room, 17.0];
        cells.push(Cell::new(place, said(12.0, loud, !loud, false), state));
        if row.window.is_some() {
            let place = [PAD + INNER - 28.0, y + 18.0, 14.0, 14.0];
            cells.push(Cell::new(place, Look::Mark("external", Kind::Quiet), ""));
        }
        y += 58.0;
    }
    y
}

fn usage(
    cells: &mut Vec<Cell>,
    mut y: f32,
    (plans, only_quota): (&[&Provider], bool),
    now: &Now,
    measure: &dyn Fn(&str) -> f32,
    words: &Words,
) -> f32 {
    let names = |some: &[&Provider]| {
        let all: Vec<&str> = some.iter().map(|plan| plan.name.as_str()).collect();
        all.join(", ")
    };
    let there = |plan: &&&Provider| plan.detected != Some(false);
    let silent = |plan: &&&Provider| plan.windows.is_empty();
    let hidden: Vec<&Provider> = plans.iter().filter(there).filter(silent).copied().collect();
    let shown: Vec<&Provider> = plans
        .iter()
        .filter(|plan| !only_quota || !plan.windows.is_empty())
        .copied()
        .collect();
    if only_quota && !hidden.is_empty() {
        let says = words.with("ai.hiddenNoQuota", "names", &names(&hidden));
        y = lines(cells, y, &says, measure);
    }
    if shown.is_empty() {
        return nothing(cells, y, words.get("w.aiNone"));
    }
    let missing: Vec<&Provider> = shown.iter().filter(|plan| !there(plan)).copied().collect();
    let counted = |n: u64| words.with("w.aiTokens", "n", &tokens(n));
    let resets = |says: String, at: i64| match local(at, now) {
        Some(when) => {
            let when = words.with("w.aiResets", "time", &words.weekday_time(&when));
            format!("{says} · {when}")
        }
        None => says,
    };
    let mut unknown = false;
    for plan in shown.iter().filter(there) {
        let most = plan
            .windows
            .iter()
            .map(|one| one.percent)
            .fold(0.0, f32::max);
        let week = words.with("w.aiWeekTokens", "n", &counted(plan.week_tokens));
        let (sub, value) = match &plan.block {
            _ if !plan.windows.is_empty() => {
                let left = (100.0 - most).max(0.0);
                (week, format!("{left:.0}% {}", words.get("w.aiRemaining")))
            }
            Some(block) => (
                resets(week, block.resets_at),
                format!("~{}", counted(block.tokens)),
            ),
            None if plan.week_tokens > 0 => (week, String::new()),
            None => (words.get("panelFlow.presenceOnly").into(), String::new()),
        };
        unknown |= plan.windows.is_empty() && (plan.block.is_some() || plan.week_tokens > 0);
        let tall = 54.0 + plan.windows.len() as f32 * 32.0;
        cells.push(Cell::new([PAD, y, INNER, tall], Look::Plate, ""));
        let chip = [PAD + 12.0, y + 12.0, 30.0, 30.0];
        let look = Look::Emblem(agent_glyph(&plan.id), agent_colour(&plan.id));
        cells.push(Cell::new(chip, look, ""));
        let end = measure(&value) + 12.0;
        let place = [PAD + 54.0, y + 9.0, INNER - 70.0 - end, 18.0];
        cells.push(Cell::new(
            place,
            said(13.0, true, false, false),
            &*plan.name,
        ));
        let place = [PAD + INNER - end - 10.0, y + 9.0, end, 18.0];
        cells.push(Cell::new(place, Look::Side, value));
        let place = [PAD + 54.0, y + 28.0, INNER - 64.0, 17.0];
        cells.push(Cell::new(place, said(11.5, false, true, false), sub));
        for (nth, one) in plan.windows.iter().enumerate() {
            let y = y + 50.0 + nth as f32 * 32.0;
            let of = match one.label.as_str() {
                "week" => words.get("w.aiWeek"),
                "month" => words.get("w.aiMonth"),
                other => other,
            };
            let says = format!("{of} · {}", words.get("panelFlow.used"));
            let place = [PAD + 12.0, y, INNER - 74.0, 16.0];
            let look = said(11.5, false, true, false);
            cells.push(Cell::new(place, look, resets(says, one.resets_at)));
            let place = [PAD + INNER - 62.0, y, 50.0, 16.0];
            cells.push(Cell::new(place, Look::Side, format!("{:.0}%", one.percent)));
            let bar = Look::Bar(
                (one.percent / 100.0).clamp(0.0, 1.0),
                Some(load_tone(one.percent)),
            );
            cells.push(Cell::new(
                [PAD + 12.0, y + 19.0, INNER - 24.0, 6.0],
                bar,
                "",
            ));
        }
        y += tall + 8.0;
    }
    if unknown {
        y = lines(cells, y, words.get("w.aiQuotaUnknown"), measure);
    }
    if !missing.is_empty() {
        let says = words.with("panelFlow.notFound", "names", &names(&missing));
        y = lines(cells, y, &says, measure);
    }
    y
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;
    use serde_json::json;

    fn own(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter()
            .map(|(a, b)| ((*a).into(), (*b).into()))
            .collect()
    }

    #[test]
    fn a_state_is_never_given_to_one_of_several_windows() {
        let windows = [
            ("codex".to_string(), 1),
            ("claude".into(), 2),
            ("claude".into(), 3),
        ];
        let all = sessions(
            &windows,
            &own(&[("claude", "waiting"), ("codex", "working")]),
            "",
            &[3],
        );
        let told: Vec<_> = all
            .iter()
            .map(|one| (one.state.as_str(), one.window, one.number))
            .collect();
        assert_eq!(
            told,
            [
                ("waiting", None, None),
                ("attention", Some(3), Some(2)),
                ("working", Some(1), None),
                ("idle", Some(2), Some(1)),
            ]
        );
        assert_eq!(sessions(&windows, &[], "codex", &[]).len(), 1);
    }

    #[test]
    fn what_is_not_known_of_a_plan_is_said_and_not_made_up() {
        let now = super::super::words::tests::NOW;
        let plans: Vec<Provider> = serde_json::from_value(json!([
            { "id": "codex", "name": "Codex", "windows": [{ "label": "5h", "percent": 30 }, { "label": "week", "percent": 62 }] },
            { "id": "claude", "name": "Claude", "block": { "tokens": 1200 }, "week_tokens": 5000 },
            { "id": "cursor", "name": "Cursor", "detected": false },
        ]))
        .unwrap();
        let seen = Readings {
            plans,
            ..Default::default()
        };
        let told = |style: serde_json::Value| {
            let mut cells = Vec::new();
            let what = (&Style::from(&style), &seen, &now);
            let measure = |text: &str| text.chars().count() as f32 * 7.0;
            Minds::default().cells(&mut cells, 0.0, what, &measure, words("en"));
            cells.into_iter().map(|cell| cell.name).collect::<Vec<_>>()
        };
        let all = told(json!({}));
        for says in [
            "38% remaining",
            "~1.2 K tokens",
            "Not found on this PC: Cursor",
        ] {
            assert!(
                all.iter()
                    .any(|one| one.to_lowercase() == says.to_lowercase()),
                "{says}: {all:?}"
            );
        }
        assert!(!told(json!({ "quotaOnly": true }))
            .iter()
            .any(|one| one == "Claude"));
        assert!(told(json!({ "aiView": "both" })).len() > all.len());
    }
}
