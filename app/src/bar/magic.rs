//! The Assistant puts the dock right before the eyes: the light, the sparks and
//! the tiles that fly, as spell.rs says where each of them is.
use super::paint::Paint;
use super::screen::Stage;
use super::spell::{cast, ground, light, spark, step_aside, Cast, Part, FLIGHT, MOVES, WAVE};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::UI::Composition::{CompositionSurfaceBrush, ContainerVisual, SpriteVisual};
use windows_numerics::{Vector2, Vector3};

/// One that leaves the dock.
const LEAVES: f32 = 0.24;
/// The change that was asked for arrives before this, or it is another one.
const AWAITED: Duration = Duration::from_secs(4);

pub(super) struct Spell {
    began: Instant,
    parts: HashMap<String, Part>,
    /// Only the light, for as long as it takes.
    loops: bool,
    /// No light: somebody changed the dock by hand.
    plain: bool,
    /// The light and the sparks, over the dock.
    over: ContainerVisual,
    beam: SpriteVisual,
    sparks: Vec<SpriteVisual>,
    /// How far along the bar its beginning was, and how long it was, in parts
    /// of what it is now.
    ground: Option<(f32, f32)>,
    /// What left the dock, on its way out.
    pub gone: Vec<SpriteVisual>,
}

const BEAM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><defs><radialGradient id="g"><stop offset="0" stop-color="#fff3d6" stop-opacity=".85"/><stop offset=".45" stop-color="#f2b035" stop-opacity=".34"/><stop offset="1" stop-color="#f2b035" stop-opacity="0"/></radialGradient></defs><ellipse cx="100" cy="50" rx="100" ry="50" fill="url(#g)"/></svg>"##;
/// Of her orange, of her pond and of her sky.
const SPARKS: [&str; 3] = ["#f2b035", "#7fc4b4", "#fff3d6"];

fn picture(paint: &Paint, svg: &str, size: [f32; 2]) -> Result<CompositionSurfaceBrush> {
    let surface = paint.surface(size)?;
    paint.draw(&surface, 1.0, |pen| {
        pen.svg(svg, [0.0, 0.0, size[0], size[1]], 1.0)
    })?;
    paint.compositor.CreateSurfaceBrushWithSurface(&surface)
}

impl Spell {
    /// `icon`: how large one is, in pixels.
    fn new(paint: &Paint, on: &ContainerVisual, icon: f32, sparks: usize) -> Result<Self> {
        let compositor = &paint.compositor;
        let over = compositor.CreateContainerVisual()?;
        let sprite = |brush: &CompositionSurfaceBrush, size: [f32; 2]| -> Result<SpriteVisual> {
            let visual = compositor.CreateSpriteVisual()?;
            visual.SetSize(Vector2::new(size[0], size[1]))?;
            visual.SetBrush(brush)?;
            visual.SetOpacity(0.0)?;
            visual.SetCenterPoint(Vector3::new(size[0] / 2.0, size[1] / 2.0, 0.0))?;
            over.Children()?.InsertAtTop(&visual)?;
            Ok(visual)
        };
        let size = [icon * 3.2, icon * 1.9].map(f32::ceil);
        let beam = sprite(&picture(paint, BEAM, size)?, size)?;
        let side = [(icon * 0.34).ceil(); 2];
        let mut all = Vec::new();
        if sparks > 0 {
            let star = |colour: &str| {
                let shape = "M20 0C21.500 13 27 18.500 40 20C27 21.500 21.500 27 20 40C18.500 27 13 21.500 0 20C13 18.500 18.500 13 20 0Z";
                format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><path d="{shape}" fill="{colour}"/></svg>"#
                )
            };
            let brushes = SPARKS.map(|colour| picture(paint, &star(colour), side));
            for nth in 0..sparks {
                if let Ok(brush) = &brushes[nth % brushes.len()] {
                    all.push(sprite(brush, side)?);
                }
            }
        }
        on.Children()?.InsertAtTop(&over)?;
        Ok(Self {
            began: Instant::now(),
            parts: HashMap::new(),
            loops: sparks == 0,
            plain: false,
            over,
            beam,
            sparks: all,
            ground: None,
            gone: Vec::new(),
        })
    }

    fn lasts(&self) -> f32 {
        match self.plain {
            true => MOVES,
            false => WAVE + FLIGHT + 0.25,
        }
    }

    pub(super) fn only_light(&self) -> bool {
        self.loops
    }

    pub(super) fn of(&self, id: &str) -> Option<Cast> {
        let t = self.began.elapsed().as_secs_f32();
        let part = self.parts.get(id)?;
        Some(match self.plain {
            true => step_aside(*part, t),
            false => cast(*part, t),
        })
    }
}

impl Stage {
    /// The Assistant is about to change the dock: it will be seen.
    pub(super) fn enchant(&mut self) {
        self.casts = Some(Instant::now() + AWAITED);
        if !self.out {
            let next = self.comings.preview(Instant::now());
            self.follow(next);
        }
        self.wake();
    }

    /// Whether what is new now is what she did.
    pub(super) fn enchanted(&mut self, changes: bool) -> bool {
        let now = Instant::now();
        let hers = self.casts.is_some_and(|until| now < until);
        if hers && changes {
            self.casts = None;
        }
        hers && changes && self.out && self.world.animations
    }

    /// Every tile is where it goes; from here on it is seen to get there.
    /// `born`: the ones that were not on the dock.
    /// `plain`: it was changed by hand, and nothing shines.
    pub(super) fn begin_spell(&mut self, born: &[String], gone: Vec<SpriteVisual>, plain: bool) {
        self.end_spell();
        let many = self.shown.len();
        let sparks = if plain { 0 } else { (many * 2).clamp(8, 28) };
        let icon = self.layout.size * self.scale;
        let mut spell = match Spell::new(&self.paint, &self.root, icon, sparks) {
            Ok(spell) => spell,
            Err(error) => {
                log::debug!("bar: the light was not made: {error}");
                self.drop_gone(gone);
                return;
            }
        };
        (spell.plain, spell.loops) = (plain, false);
        // The row went to its new place already: what leaves does not.
        if let Some(moved) = self.slides {
            let by = moved * self.scale;
            for visual in &gone {
                if let Ok(at) = visual.Offset() {
                    let to = match self.vertical() {
                        true => Vector3::new(at.X, at.Y + by, at.Z),
                        false => Vector3::new(at.X + by, at.Y, at.Z),
                    };
                    let _ = visual.SetOffset(to);
                }
            }
        }
        let last = many.saturating_sub(1).max(1) as f32;
        for (at, shown) in self.shown.iter().enumerate() {
            let part = Part {
                from: shown.shift,
                turn: at as f32 / last,
                born: born.contains(&shown.tile.id),
            };
            spell.parts.insert(shown.tile.id.clone(), part);
        }
        spell.gone = gone;
        let along = usize::from(self.vertical());
        let (was, now) = (self.bar_was, self.bar);
        // One that was somewhere else does not come from there.
        let same = (was[1 - along] - now[1 - along]).abs() < 2.0 && was[2 + along] > 0.0;
        spell.ground = (same && was != now).then(|| {
            let part = was[2 + along] / now[2 + along].max(1.0);
            (was[along] - now[along], part)
        });
        self.spell = Some(spell);
        self.wake();
    }

    fn drop_gone(&self, gone: Vec<SpriteVisual>) {
        if let Ok(children) = self.row.Children() {
            for visual in gone {
                let _ = children.Remove(&visual);
            }
        }
    }

    pub(super) fn end_spell(&mut self) {
        let Some(spell) = self.spell.take() else {
            return;
        };
        if let Ok(children) = self.root.Children() {
            let _ = children.Remove(&spell.over);
        }
        self.drop_gone(spell.gone);
        if spell.ground.is_some() {
            self.stretch_ground(0.0, 1.0);
        }
        for shown in &mut self.shown {
            let _ = shown.visual.SetOpacity(1.0);
            // `pose` says again how much of it is seen.
            shown.part = f32::NAN;
            let _ = shown.visual.SetRotationAngleInDegrees(0.0);
        }
    }

    /// The light goes on while she prepares the changes.
    fn follow_light(&mut self) {
        let works = self.desk.chat.works() && self.out && self.world.animations;
        let loops = self.spell.as_ref().is_some_and(|spell| spell.loops);
        if works && self.spell.is_none() {
            let icon = self.layout.size * self.scale;
            self.spell = Spell::new(&self.paint, &self.root, icon, 0).ok();
        } else if loops && !works {
            self.end_spell();
        }
    }

    /// A little further. True when there is nothing of it left.
    pub(super) fn step_spell(&mut self) -> bool {
        self.follow_light();
        let Some(spell) = &self.spell else {
            return true;
        };
        let t = spell.began.elapsed().as_secs_f32();
        if !spell.loops && t > spell.lasts() {
            self.end_spell();
            return true;
        }
        let vertical = self.vertical();
        let scale = self.scale;
        let icon = self.layout.size * scale;
        let around = (super::screen::REACH * scale).ceil();
        let [wide, tall] = [self.bar[2], self.bar[3]];
        let long = if vertical { tall } else { wide };
        let far = matches!(self.cfg.edge.as_str(), "top" | "left");
        // From a place along the dock and off its middle, to the window.
        let put = |visual: &SpriteVisual, along: f32, off: f32, size: [f32; 2]| {
            let off = if far { off } else { -off };
            let middle = if vertical {
                [around + wide / 2.0 + off, around + along * long]
            } else {
                [around + along * long, around + tall / 2.0 + off]
            };
            let at = [middle[0] - size[0] / 2.0, middle[1] - size[1] / 2.0];
            let _ = visual.SetOffset(Vector3::new(at[0], at[1], 0.0));
        };
        if !spell.plain {
            let (along, strong) = light(t, spell.loops);
            put(&spell.beam, along, 0.0, [icon * 3.2, icon * 1.9]);
            let _ = spell.beam.SetOpacity(strong);
        }
        for (nth, visual) in spell.sparks.iter().enumerate() {
            let Some([along, up, size, turn]) = spark(nth, spell.sparks.len(), t) else {
                let _ = visual.SetOpacity(0.0);
                continue;
            };
            put(visual, along, up * icon, [icon * 0.34; 2]);
            let _ = visual.SetOpacity(size.min(1.0));
            let _ = visual.SetScale(Vector3::new(size, size, 1.0));
            let _ = visual.SetRotationAngleInDegrees(turn);
        }
        let left = (1.0 - t / LEAVES).clamp(0.0, 1.0);
        for visual in &spell.gone {
            let _ = visual.SetOpacity(left);
            let _ = visual.SetScale(Vector3::new(0.4 + 0.6 * left, 0.4 + 0.6 * left, 1.0));
        }
        if let Some((left, part)) = spell.ground {
            let still = 1.0
                - match spell.plain {
                    true => super::motion::spring(t / MOVES),
                    false => ground(t),
                };
            self.stretch_ground(left * still, 1.0 + (part - 1.0) * still);
        }
        let Some(spell) = &self.spell else {
            return true;
        };
        if !spell.loops {
            for shown in &mut self.shown {
                if let Some(cast) = spell.of(&shown.tile.id) {
                    shown.shift = cast.shift;
                }
            }
        }
        false
    }
}
