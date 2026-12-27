//! From how loud something is to how high its bars are.

/// The loudest there was lately: a quiet song dances as much as a loud one, and
/// each of them follows its own quiet and loud parts.
#[derive(Default)]
pub(crate) struct Loudness {
    most: f32,
    last: f32,
}
impl Loudness {
    pub(crate) fn hear(&mut self, peak: f32) -> f32 {
        // Almost nothing is silence, and not a quiet song.
        const LEAST: f32 = 0.02;
        let peak = peak.clamp(0.0, 1.0);
        self.most = (self.most * 0.995).max(peak).max(LEAST);
        let now = if peak < 0.003 { 0.0 } else { peak / self.most };
        // It goes up at once and comes down as a ball does.
        self.last = if now > self.last {
            now
        } else {
            self.last + (now - self.last) * 0.45
        };
        (self.last * 50.0).round() / 50.0
    }
}

/// How high each bar is: together they are as loud as it sounds, and none goes
/// with the next.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn bars<const N: usize>(level: f32, seconds: f32) -> [f32; N] {
    const PACES: [f32; 5] = [7.3, 9.1, 5.9, 8.2, 6.6];
    std::array::from_fn(|nth| {
        let turn = (seconds * PACES[nth % 5] + nth as f32 * 1.7).sin();
        // The middle ones are higher.
        let far = (nth as f32 - (N as f32 - 1.0) / 2.0).abs() / N as f32;
        let part = level * (1.0 - far * 0.5) * (0.72 + 0.28 * turn);
        (0.14 + 0.86 * part).clamp(0.14, 1.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_song_dances_too_and_silence_does_not() {
        let mut quiet = Loudness::default();
        let most = (0..50)
            .map(|nth| quiet.hear(if nth % 5 == 0 { 0.08 } else { 0.03 }))
            .fold(0.0, f32::max);
        assert!(most > 0.9);
        let mut last = 1.0;
        for _ in 0..30 {
            last = quiet.hear(0.0);
        }
        assert_eq!(last, 0.0);
        assert_eq!(bars::<5>(0.0, 3.0), [0.14; 5]);
    }

    #[test]
    fn louder_is_higher() {
        let tall = |level: f32| bars::<5>(level, 1.0).iter().sum::<f32>();
        assert!(tall(1.0) > tall(0.5) && tall(0.5) > tall(0.1));
        assert!(bars::<5>(1.0, 9.0)
            .iter()
            .all(|bar| (0.14..=1.0).contains(bar)));
    }
}
