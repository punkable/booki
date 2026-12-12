//! Bounded look-ahead from consecutive physical cursor samples.
use std::time::Instant;
#[derive(Default)]
pub(crate) struct Approach(Option<(Instant, i32)>);

impl Approach {
    pub fn near(&mut self, distance: i32, pad: i32, predict: bool, now: Instant) -> bool {
        let previous = self.0.replace((now, distance));
        if distance <= pad {
            return true;
        }
        if !predict || distance > pad * 3 {
            return false;
        }
        let Some((last, old)) = previous else {
            return false;
        };
        let elapsed = now.saturating_duration_since(last).as_millis() as i64;
        let delta = i64::from(old) - i64::from(distance);
        // Ignore monitor jumps, stalled samples and motion along the edge.
        (8..=350).contains(&elapsed)
            && delta > 0
            && delta <= i64::from(pad) * 10
            && delta * 90 >= i64::from(distance - pad) * elapsed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn only_predicts_short_continuous_approaches() {
        let now = Instant::now();
        for (start, end, ms, enabled, expected) in [
            (150, 65, 100, true, true),
            (65, 70, 100, true, false),
            (150, 65, 100, false, false),
            (2000, 65, 50, true, false),
            (150, 65, 450, true, false),
            (190, 35, 500, false, true),
        ] {
            let mut tracker = Approach::default();
            tracker.near(start, 40, enabled, now);
            assert_eq!(
                tracker.near(end, 40, enabled, now + Duration::from_millis(ms)),
                expected
            );
        }
    }
}
