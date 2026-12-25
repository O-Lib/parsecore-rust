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

//! From difficulty and a score to performance points.

use super::Difficulty;
use crate::{
    math::{ROOT_2, cube, erf, erf_inv, logistic, pow, pow_whole, progress, sure_share},
    mods::Mod,
    score::Score,
};

/// What a play is worth in osu!taiko.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Performance {
    /// All of it.
    pub pp: f64,
    /// For the difficulty of the map.
    pub difficulty: f64,
    /// For hitting exactly.
    pub accuracy: f64,
    /// How far the hits probably were apart, ten times in milliseconds.
    pub unstable_rate: Option<f64>,
}

/// Works out what a play is worth.
pub(super) fn performance(map: &Difficulty, score: &Score) -> Performance {
    let has = |one| map.mods.has(one);
    let hits = &score.hits;
    let total = f64::from(hits.great) + f64::from(hits.ok) + f64::from(hits.meh) + f64::from(hits.miss);
    let window = super::great_window(map.settings.od) / map.mods.rate();
    if hits.great == 0 || window <= 0.0 {
        return Performance::default();
    }
    let unstable = |share: f64| window / (ROOT_2 * erf_inv(sure_share(total, share))) * 10.0;
    let rate = unstable(f64::from(hits.great) / total);
    let hard = total * map.consistency;
    let longer = |by: f64| 1.0 + by * hard / (hard + 4000.0);

    let mut difficulty = 0.0;
    if hard != 0.0 {
        let (perfect, bad) = (unstable(1.0), unstable(0.8));
        let rhythm = cube(progress(map.rhythm / map.stars, 0.15, 0.4));
        let sloppy = 1.0 - logistic(rate, (perfect + bad) / 2.0, 10.0 / (bad - perfect), 0.25 * rhythm);
        let base = 5.0 * (map.stars * sloppy / 0.110).max(1.0) - 4.0;
        difficulty = (cube(base) / 69052.51).min(pow(base, 2.25) / 1250.0);
        difficulty *= 1.0 + 0.10 * (map.stars - 10.0).max(0.0);
        difficulty *= longer(0.25);
        difficulty *= pow_whole(0.97 + 0.03 * hard / (hard + 1500.0), hits.miss);
        if has(Mod::Hidden) {
            let mut bonus = if map.convert { 0.025 } else { 0.1 };
            if !has(Mod::Flashlight) {
                if !has(Mod::Classic) {
                    bonus *= 0.2;
                } else if has(Mod::Easy) {
                    bonus *= 0.5;
                }
            }
            difficulty *= 1.0 + bonus;
        }
        if has(Mod::Flashlight) {
            difficulty *= (1.050 - (map.mono_stamina / 50.0).min(1.0) * longer(0.25)).max(1.0);
        }
        let shift = 500.0 - 100.0 * (map.mono_stamina * 3.0);
        difficulty *= pow(erf(shift / (ROOT_2 * rate)), 2.0 + map.mono_stamina);
    }
    difficulty *= 1.08;

    let mut accuracy = 470.0 * pow(0.9885, rate);
    accuracy *= 1.0 + (50.0 / rate) * (50.0 / rate) * pow(map.stars, 2.8) / 600.0;
    if has(Mod::Hidden) && !map.convert {
        accuracy *= 1.075;
    }
    accuracy *= longer(0.3);
    if has(Mod::Flashlight) && has(Mod::Hidden) && !map.convert {
        accuracy *= (1.05 * pow(total / 1500.0, 0.3).min(1.15)).max(1.0);
    }
    accuracy *= 1.1;
    Performance { pp: difficulty + accuracy, difficulty, accuracy, unstable_rate: Some(rate) }
}
