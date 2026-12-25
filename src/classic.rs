// MIT License
//
// Copyright (c) 2026-Present O!Lib
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! Scores of the time before lazer.

use crate::{
    map::{Beatmap, Mode, Settings},
    mods::{Mod, Mods},
};

/// The points that a perfect play got before lazer. Without the bonus it is `accuracy + combo * multiplier`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClassicScore {
    /// Points that don't depend on combo.
    pub accuracy: i64,
    /// Points that grow with combo.
    pub combo: i64,
    /// Points for spinning on.
    pub bonus: i64,
    /// What a bonus point is worth in lazer.
    pub bonus_ratio: f64,
    /// The highest possible combo. It isn't known for mania.
    pub max_combo: u32,
    /// What the mods multiply a score with.
    pub multiplier: f64,
}

/// Adds up a [`ClassicScore`].
#[derive(Default)]
pub(crate) struct Tally {
    pub score: ClassicScore,
    lazer_bonus: i64,
}

impl Tally {
    /// Points for a hit that breaks no combo.
    pub fn plain(&mut self, points: i64, combo: bool) {
        self.score.accuracy += points;
        self.score.max_combo += u32::from(combo);
    }

    /// Parts of a slider.
    pub fn parts(&mut self, count: u32, points: i64) {
        self.score.accuracy += i64::from(count) * points;
        self.score.max_combo += count;
    }

    /// Points that don't count for combo or accuracy, and what they are worth in lazer.
    pub fn bonus(&mut self, points: i64, in_lazer: i64) {
        self.score.bonus += points;
        self.lazer_bonus += in_lazer;
    }

    /// The finished score, with the share of the bonus that is left in lazer.
    pub fn finish(mut self) -> ClassicScore {
        if self.score.bonus != 0 {
            self.score.bonus_ratio = self.lazer_bonus as f64 / self.score.bonus as f64;
        }
        self.score
    }
}

/// What a score is multiplied with. Mania also looks at the number of keys, see there.
pub(crate) fn multiplier(mods: &Mods, mode: Mode) -> f64 {
    use {Mod::*, Mode::*};
    let v2 = mods.has(ScoreV2);
    let mut total = 1.0;
    for one in mods.iter() {
        total *= match (one, mode) {
            (NoFail, _) if v2 => 1.0,
            (NoFail | Easy, _) | (HalfTime | Daycore, Mania) => 0.5,
            (_, Mania) => 1.0,
            (HalfTime | Daycore, _) => 0.3,
            (Hidden, Catch) if v2 => 1.0,
            (Hidden, _) => 1.06,
            (HardRock, Osu) if v2 => 1.10,
            (HardRock, Osu | Taiko) => 1.06,
            (DoubleTime | Nightcore, Osu) if v2 => 1.20,
            (DoubleTime | Nightcore, Catch) => 1.06,
            (HardRock | DoubleTime | Nightcore | Flashlight, _) => 1.12,
            (SpunOut, _) => 0.9,
            (Relax | Autopilot, _) => return 0.0,
            _ => 1.0,
        };
    }
    total
}

/// The number of stars that a map had in the first years of osu!, from 0 to 5. Scores still depend on it.
pub(crate) fn old_stars(map: &Beatmap, settings: &Settings) -> i64 {
    /// Everything is counted in steps of 1e-24, because decimals are exact there.
    const ONE: i128 = 10_i128.pow(24);
    let drain = drain_seconds(map);
    let ratio = match drain {
        0 => 16 * ONE,
        _ => (map.objects.len() as i128 * 8 * ONE / i128::from(drain)).clamp(0, 16 * ONE),
    };
    let sum = (decimal(settings.hp) + decimal(settings.od) + decimal(settings.cs) + ratio) * 5;
    let (whole, rest) = (sum / (38 * ONE), sum % (38 * ONE));
    let up = rest > 19 * ONE || rest == 19 * ONE && whole % 2 == 1;
    whole as i64 + i64::from(up)
}

/// A setting with 15 digits, in steps of 1e-24.
fn decimal(setting: f32) -> i128 {
    let text = format!("{:.14e}", f64::from(setting));
    let (digits, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let digits: i128 = digits.replace('.', "").parse().unwrap_or(0);
    let shift = exponent.parse().unwrap_or(0) + 10;
    if shift < 0 { 0 } else { digits * 10_i128.pow(shift as u32) }
}

/// How many whole seconds are between the first and the last object, without breaks.
fn drain_seconds(map: &Beatmap) -> i64 {
    let round = |time: f64| time.round_ties_even() as i64;
    let (Some(first), Some(last)) = (map.objects.first(), map.objects.last()) else { return 0 };
    let pauses: i64 = map.breaks.iter().map(|pause| round(pause.end) - round(pause.start)).sum();
    (round(last.time) - round(first.time) - pauses) / 1000
}
