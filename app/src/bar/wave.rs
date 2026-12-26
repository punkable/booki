//! The wave: icons near the pointer grow and their neighbours step aside, so
//! the one that is pointed at stays where it is. The same rules as the page's
//! (src/dock/magnify.js), worked out once per frame.

/// How hard it pulls when it does not bounce: there in about a seventh of a
/// second, and turned round half way it keeps the speed it had.
const PULL: f32 = 34.0;
/// What is held down gives this much.
const PRESSED: f32 = 0.92;
const STIFFNESS: f32 = 520.0;
/// About half of critical: one bounce that is seen.
const DAMPING: f32 = 24.0;
const STEP: f32 = 1.0 / 240.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Item {
    /// Its middle, along the bar.
    pub center: f32,
    pub length: f32,
    /// Widgets and lines stay as they are.
    pub grows: bool,
}

/// How an icon is shown: `push` along the bar, `lift` away from the edge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Pose {
    pub scale: f32,
    pub lift: f32,
    pub push: f32,
}
const REST: Pose = Pose {
    scale: 1.0,
    lift: 0.0,
    push: 0.0,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Manner {
    /// The icon's side.
    pub size: f32,
    pub zoom: f32,
    /// Momentum carries it a little past, and back.
    pub springy: bool,
    /// Motion is reduced: only the one pointed at grows, a little, at once.
    pub calm: bool,
}

pub(crate) struct Wave {
    items: Vec<Item>,
    now: Vec<(Pose, Pose)>,
    /// The one that is held down.
    pub(crate) pressed: Option<usize>,
}

impl Wave {
    pub(crate) fn new(items: Vec<Item>) -> Self {
        let still = Pose { scale: 0.0, ..REST };
        Self {
            now: vec![(REST, still); items.len()],
            items,
            pressed: None,
        }
    }

    pub(crate) fn poses(&self) -> impl Iterator<Item = Pose> + '_ {
        self.now.iter().map(|(pose, _)| *pose)
    }

    /// Where everything would be with the pointer there for ever.
    fn wanted(&self, pointer: Option<f32>, how: Manner) -> Vec<Pose> {
        let zoom = how.zoom.max(1.0);
        let zoom = if how.calm { zoom.min(1.12) } else { zoom };
        let spread = how.size * if how.calm { 0.6 } else { 2.0 };
        let near: Vec<f32> = self
            .items
            .iter()
            .map(|item| match pointer {
                Some(x) if item.grows => {
                    (1.0 - ((item.center - x).abs() / spread).powi(2)).max(0.0)
                }
                _ => 0.0,
            })
            .collect();
        // How much everything before a point has grown.
        let grown = |x: f32| -> f32 {
            let part = |(item, near): (&Item, &f32)| {
                let before = ((x - item.center) / item.length + 0.5).clamp(0.0, 1.0);
                (zoom - 1.0) * near * item.length * before
            };
            self.items.iter().zip(&near).map(part).sum()
        };
        let origin = match pointer {
            Some(x) if !how.calm => grown(x),
            _ => 0.0,
        };
        self.items
            .iter()
            .zip(&near)
            .map(|(item, &near)| Pose {
                scale: 1.0 + (zoom - 1.0) * near,
                lift: if how.calm { 0.0 } else { near * 5.0 },
                push: if how.calm || near == 0.0 {
                    0.0
                } else {
                    (grown(item.center) - origin) * 0.8 * near
                },
            })
            .collect()
    }

    /// Move everything `dt` seconds on. True once all of it rests.
    pub(crate) fn step(&mut self, pointer: Option<f32>, how: Manner, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.1);
        let mut rests = true;
        let mut wanted = self.wanted(pointer, how);
        if let Some(pose) = self.pressed.and_then(|at| wanted.get_mut(at)) {
            pose.scale *= PRESSED;
        }
        for ((pose, speed), target) in self.now.iter_mut().zip(wanted) {
            for (value, speed, target, near) in [
                (&mut pose.scale, &mut speed.scale, target.scale, 0.002),
                (&mut pose.lift, &mut speed.lift, target.lift, 0.2),
                (&mut pose.push, &mut speed.push, target.push, 0.2),
            ] {
                if how.springy && !how.calm {
                    let mut left = dt;
                    while left > 1e-6 {
                        let step = left.min(STEP);
                        *speed += (STIFFNESS * (target - *value) - DAMPING * *speed) * step;
                        *value += *speed * step;
                        left -= STEP;
                    }
                } else if how.calm {
                    (*value, *speed) = (target, 0.0);
                } else {
                    // The spring that does not go past, exactly: it is the same
                    // however many pictures a second there are.
                    let off = *value - target;
                    let push = *speed + PULL * off;
                    let left = (-PULL * dt).exp();
                    *value = target + (off + push * dt) * left;
                    *speed = (push - PULL * (off + push * dt)) * left;
                }
                // At rest is there and no longer moving: a spring crosses it.
                if (target - *value).abs() > near || speed.abs() > near * 20.0 {
                    rests = false;
                } else {
                    *value = target;
                    *speed = 0.0;
                }
            }
        }
        rests
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> Vec<Item> {
        (0..7)
            .map(|n| Item {
                center: 24.0 + n as f32 * 54.0,
                length: 48.0,
                grows: n != 5,
            })
            .collect()
    }
    const HOW: Manner = Manner {
        size: 48.0,
        zoom: 1.25,
        springy: false,
        calm: false,
    };
    fn settle(wave: &mut Wave, pointer: Option<f32>, how: Manner) -> usize {
        (1..600)
            .find(|_| wave.step(pointer, how, 1.0 / 60.0))
            .expect("it settles")
    }

    #[test]
    fn the_one_under_the_pointer_grows_most_and_stays() {
        let mut wave = Wave::new(bar());
        settle(&mut wave, Some(24.0 + 2.0 * 54.0), HOW);
        let poses: Vec<Pose> = wave.poses().collect();
        assert!((poses[2].scale - 1.25).abs() < 0.01 && poses[2].push.abs() < 0.01);
        assert!(
            poses[1].push < 0.0 && poses[3].push > 0.0,
            "they step aside"
        );
        assert!(poses[1].scale < poses[2].scale && poses[6] == REST);
        assert_eq!(poses[5], REST, "a widget does not grow");
        // And back to rest, exactly.
        settle(&mut wave, None, HOW);
        assert!(wave.poses().all(|pose| pose == REST));
    }

    #[test]
    fn it_is_as_quick_on_every_screen() {
        let after = |rate: f32| {
            let mut wave = Wave::new(bar());
            for _ in 0..(rate * 0.1) as usize {
                wave.step(Some(132.0), HOW, 1.0 / rate);
            }
            let pose = wave.poses().nth(2).unwrap();
            pose.scale
        };
        assert!((after(60.0) - after(240.0)).abs() < 0.005);
    }

    #[test]
    fn what_is_held_down_gives_and_comes_back_with_no_jump() {
        let mut wave = Wave::new(bar());
        wave.pressed = Some(5);
        let mut before = 1.0;
        let mut turn = |wave: &mut Wave, pictures: usize| {
            for _ in 0..pictures {
                wave.step(None, HOW, 1.0 / 60.0);
                let now = wave.poses().nth(5).unwrap().scale;
                assert!((now - before).abs() < 0.03, "{before} {now}");
                before = now;
            }
            before
        };
        assert!(turn(&mut wave, 3) < 0.98, "at once, a widget too");
        wave.pressed = None;
        assert!(turn(&mut wave, 30) == 1.0);
    }

    #[test]
    fn a_spring_goes_past_and_comes_back() {
        let springy = Manner {
            springy: true,
            ..HOW
        };
        let mut wave = Wave::new(bar());
        let most = (0..60)
            .map(|_| {
                wave.step(Some(132.0), springy, 1.0 / 60.0);
                wave.poses().nth(2).unwrap().scale
            })
            .fold(0.0, f32::max);
        assert!(most > 1.26, "{most}");
        settle(&mut wave, Some(132.0), springy);
        assert!((wave.poses().nth(2).unwrap().scale - 1.25).abs() < 0.01);
    }

    #[test]
    fn reduced_motion_only_marks_what_is_pointed_at() {
        let calm = Manner { calm: true, ..HOW };
        let mut wave = Wave::new(bar());
        assert!(wave.step(Some(132.0), calm, 0.0), "at once");
        let poses: Vec<Pose> = wave.poses().collect();
        assert!((poses[2].scale - 1.12).abs() < 0.001);
        assert!(poses
            .iter()
            .all(|pose| pose.push == 0.0 && pose.lift == 0.0));
        assert_eq!(poses[1], REST);
    }
}
