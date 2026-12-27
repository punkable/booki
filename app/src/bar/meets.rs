//! The meetings Anarlog kept: what came out of each, and what is left to do,
//! to have it among the tasks.
use super::gauge::{button, label, nothing, said, INNER, PAD};
use super::sheet::{Act, Cell, Kind, Look};
use super::words::{Now, Words};
use crate::kin::meets::{Meeting, Told, Why};

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Meet {
    Unfold(String),
    /// What is left to do of it goes to the tasks.
    Tasks,
    Copy,
    Look,
}

#[derive(Default)]
pub(crate) struct Meets {
    /// None until it answers.
    pub all: Option<Result<Vec<Meeting>, Why>>,
    pub open: Option<String>,
    pub told: Option<Result<Told, Why>>,
    /// Its tasks were taken.
    pub taken: bool,
}

/// About how tall a text is in the panel.
fn tall(text: &str) -> f32 {
    let lines = text
        .lines()
        .map(|line| line.chars().count().div_ceil(44).max(1));
    lines.sum::<usize>().min(24) as f32 * 17.0 + 2.0
}

impl Meets {
    pub(crate) fn cells(
        &self,
        cells: &mut Vec<Cell>,
        mut y: f32,
        (words, now): (&Words, &Now),
    ) -> f32 {
        let all = match &self.all {
            None => return nothing(cells, y, words.get("overhaul.loading")),
            Some(Err(why)) => {
                let absent = *why == Why::Absent;
                let says = if absent { "meets.absent" } else { "meets.shut" };
                let place = [PAD + 4.0, y, INNER - 8.0, 72.0];
                cells.push(Cell::new(
                    place,
                    said(12.5, false, true, false),
                    words.get(says),
                ));
                let place = [PAD, y + 80.0, INNER, 34.0];
                let site = Act::Launch("https://anarlog.so".into(), Vec::new());
                cells.push(if absent {
                    button(place, "external", Kind::Primary, words.get("meets.see")).does(site)
                } else {
                    button(place, "refresh", Kind::Plain, words.get("mail.again"))
                        .does(Act::Meet(Meet::Look))
                });
                return y + 124.0;
            }
            Some(Ok(all)) if all.is_empty() => {
                let bed = [PAD + (INNER - 64.0) / 2.0, y + 2.0, 64.0, 64.0];
                cells.push(Cell::new(bed, Look::Logo("brand:asleep"), ""));
                return nothing(cells, y + 48.0, words.get("meets.none"));
            }
            Some(Ok(all)) => all,
        };
        for one in all {
            const TALL: f32 = 40.0;
            let open = self.open.as_ref() == Some(&one.id);
            let title = match one.title.as_str() {
                "" => words.get("meets.untitled"),
                title => title,
            };
            let row = Cell::new([PAD, y, INNER, TALL], Look::Plate, title).chosen(open);
            cells.push(row.does(Act::Meet(Meet::Unfold(one.id.clone()))));
            let when = words.moment(one.at + now.offset(), now.ms / 1000 + now.offset());
            let long = when.chars().count() as f32 * 6.4 + 6.0;
            let end = PAD + INNER - 12.0;
            cells.push(Cell::new([end - long, y, long, TALL], Look::Side, when));
            let place = [PAD + 12.0, y + 6.0, end - long - PAD - 18.0, TALL - 12.0];
            cells.push(Cell::new(place, said(13.0, open, false, false), title));
            y += TALL + 5.0;
            if open {
                y = self.one(cells, y, words);
            }
        }
        y
    }

    fn one(&self, cells: &mut Vec<Cell>, mut y: f32, words: &Words) -> f32 {
        let told = match &self.told {
            None => return nothing(cells, y, words.get("overhaul.loading")),
            Some(Err(_)) => return nothing(cells, y, words.get("meets.shut")),
            Some(Ok(told)) => told,
        };
        let text = |cells: &mut Vec<Cell>, y: &mut f32, says: &str, quiet: bool| {
            let tall = tall(says);
            let place = [PAD + 12.0, *y, INNER - 24.0, tall];
            cells.push(Cell::new(place, said(12.5, false, quiet, false), says));
            *y += tall + 6.0;
        };
        if !told.people.is_empty() {
            text(cells, &mut y, &told.people.join(", "), true);
        }
        match told.summary.as_str() {
            "" => text(cells, &mut y, words.get("meets.empty"), true),
            summary => text(cells, &mut y, summary, false),
        }
        if !told.tasks.is_empty() {
            y = label(cells, y, words.get("meets.todo"));
            for task in &told.tasks {
                text(cells, &mut y, &format!("• {task}"), false);
            }
            let place = [PAD, y, INNER, 32.0];
            let many = told.tasks.len().to_string();
            let own = match self.taken {
                true => button(place, "check", Kind::Plain, words.get("meets.taken")),
                false => button(
                    place,
                    "plus",
                    Kind::Primary,
                    &words.with("meets.take", "n", &many),
                )
                .does(Act::Meet(Meet::Tasks)),
            };
            cells.push(own);
            y += 38.0;
        }
        if !told.summary.is_empty() {
            let place = [PAD, y, INNER, 32.0];
            let copy = button(place, "copy", Kind::Plain, words.get("meets.copy"));
            cells.push(copy.does(Act::Meet(Meet::Copy)));
            y += 38.0;
        }
        y + 6.0
    }
}

#[cfg(test)]
mod tests {
    use super::super::words::words;
    use super::*;

    #[test]
    fn what_is_left_to_do_is_taken_once() {
        let one = |id: &str| Meeting {
            id: id.into(),
            title: id.to_uppercase(),
            at: 1_798_360_000,
        };
        let mut meets = Meets {
            all: Some(Ok(vec![one("a"), one("b")])),
            open: Some("a".into()),
            told: Some(Ok(Told {
                summary: "We ship on Friday.".into(),
                tasks: vec!["Tell Ana".into(), "Book a room".into()],
                people: vec!["Ana".into()],
            })),
            taken: false,
        };
        let acts = |meets: &Meets| -> Vec<Meet> {
            let now = Now {
                year: 2026,
                month: 12,
                day: 27,
                ms: 1_798_365_600_000,
                ..Default::default()
            };
            let mut cells = Vec::new();
            let end = meets.cells(&mut cells, 0.0, (words("de"), &now));
            assert!(cells.iter().all(|cell| cell.at[1] + cell.at[3] <= end));
            let acts = cells.into_iter().filter_map(|cell| match cell.act {
                Some(Act::Meet(meet)) => Some(meet),
                _ => None,
            });
            acts.collect()
        };
        let (a, b) = (Meet::Unfold("a".into()), Meet::Unfold("b".into()));
        assert_eq!(
            acts(&meets),
            [a.clone(), Meet::Tasks, Meet::Copy, b.clone()]
        );
        meets.taken = true;
        assert_eq!(acts(&meets), [a, Meet::Copy, b]);
        meets.all = Some(Err(Why::Shut));
        assert_eq!(acts(&meets), [Meet::Look]);
    }
}
