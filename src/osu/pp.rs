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

use super::{Difficulty, PREEMPT, harmonic_pp, together};
use crate::{
    classic::multiplier,
    map::Mode,
    math::{ROOT_2, between, blend, cube, erf, erf_inv, logistic, norm, pow, progress, setting_for, smooth, sure_share, within},
    mods::Mod,
    score::Score,
};

/// What a play is worth in osu!.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Performance {
    /// All of it.
    pub pp: f64,
    /// For aiming.
    pub aim: f64,
    /// For tapping fast.
    pub speed: f64,
    /// For hitting exactly.
    pub accuracy: f64,
    /// For playing in the dark, only with Flashlight.
    pub flashlight: f64,
    /// For seeing what comes next.
    pub reading: f64,
    /// Misses, and combo breaks that look like misses.
    pub effective_misses: f64,
    /// About how many misses would lead to this combo.
    pub misses_by_combo: f64,
    /// Only for scores with [`classic_points`](Score::classic_points).
    pub misses_by_points: Option<f64>,
    /// About how many combo breaks on sliders were hard to aim.
    pub aim_slider_breaks: f64,
    /// About how many combo breaks on sliders were hard to tap.
    pub speed_slider_breaks: f64,
    /// How far off the player was on fast notes, in milliseconds.
    pub speed_deviation: Option<f64>,
}

/// Everything about a play that more than one part asks for.
struct Play<'a> {
    map: &'a Difficulty,
    score: &'a Score,
    accuracy: f64,
    combo: f64,
    max_combo: f64,
    total: f64,
    ok: f64,
    meh: f64,
    miss: f64,
    imperfect: f64,
    tick_miss: f64,
    ends_missed: f64,
    classic: bool,
    v2: bool,
    windows: [f64; 3],
    od: f64,
    ar: f64,
    misses: f64,
}

/// Works out what a play is worth.
pub(super) fn performance(map: &Difficulty, score: &Score) -> Performance {
    let hits = &score.hits;
    let count = f64::from;
    let imperfect = count(hits.ok) + count(hits.meh) + count(hits.miss);
    let windows = super::windows(map.settings.od).map(|window| window / map.mods.rate());
    let mut play = Play {
        map,
        score,
        accuracy: within(score.accuracy, 0.0, 1.0),
        combo: count(score.combo.min(map.max_combo)),
        max_combo: count(map.max_combo),
        total: count(hits.great) + imperfect,
        ok: count(hits.ok),
        meh: count(hits.meh),
        miss: count(hits.miss),
        imperfect,
        tick_miss: count(hits.large_tick_miss),
        ends_missed: count(map.sliders) - count(hits.slider_tail_hit),
        classic: map.mods.is_classic(),
        v2: map.mods.has(Mod::ScoreV2),
        windows,
        od: (79.5 - windows[0]) / 6.0,
        ar: setting_for(between(f64::from(map.settings.ar), PREEMPT) / map.mods.rate(), PREEMPT),
        misses: 0.0,
    };
    play.rate()
}

impl Play<'_> {
    /// Whether a mod is on.
    fn has(&self, one: Mod) -> bool {
        self.map.mods.has(one)
    }

    /// Finds the misses that a score hides, and puts the parts together.
    fn rate(&mut self) -> Performance {
        let by_combo = self.misses_by_combo();
        let by_points = match self.score.classic_points {
            Some(points) if points > 0 && self.classic && !self.v2 => Some(self.misses_by_points(points as f64)),
            _ => None,
        };
        self.misses = by_points.unwrap_or(by_combo).max(self.miss).min(self.total).max(0.0);
        let (mut aim_breaks, mut speed_breaks) = (0.0, 0.0);
        if self.misses > 0.0 {
            aim_breaks = self.slider_breaks(self.map.aim_top_slider_factor);
            speed_breaks = self.slider_breaks(self.map.speed_top_slider_factor);
        }

        let mut factor = 1.12;
        if self.has(Mod::NoFail) {
            factor *= (1.0 - 0.02 * self.misses).max(0.90);
        }
        if self.has(Mod::SpunOut) && self.total > 0.0 {
            factor *= 1.0 - pow(f64::from(self.map.spinners) / self.total, 0.85);
        }
        if self.has(Mod::Relax) {
            let part = self.od / 13.33;
            let (ok, meh) = if self.od > 0.0 { (1.0 - part, 1.0 - part * part * part * part * part) } else { (1.0, 1.0) };
            self.misses = (self.misses + self.ok * (0.75 * ok.max(0.0)) + self.meh * meh.max(0.0)).min(self.total);
        }

        let deviation = self.speed_deviation();
        let aim = self.aim(aim_breaks);
        let speed = self.speed(speed_breaks, deviation);
        let accuracy = self.accuracy_pp();
        let reading = self.reading(aim_breaks);
        let flashlight = self.flashlight();
        Performance {
            pp: norm(1.1, &[aim, speed, accuracy, together(reading, flashlight)]) * factor,
            aim,
            speed,
            accuracy,
            flashlight,
            reading,
            effective_misses: self.misses,
            misses_by_combo: by_combo,
            misses_by_points: by_points,
            aim_slider_breaks: aim_breaks,
            speed_slider_breaks: speed_breaks,
            speed_deviation: deviation,
        }
    }

    /// What aiming is worth.
    fn aim(&self, breaks: f64) -> f64 {
        if self.has(Mod::Autopilot) {
            return 0.0;
        }
        let map = self.map;
        let mut difficulty = map.aim;
        if map.sliders > 0 && map.hard_aim_sliders > 0.0 {
            let dropped = if self.classic { self.imperfect.min(self.max_combo - self.combo) } else { self.ends_missed + self.tick_miss };
            let dropped = within(dropped, 0.0, map.hard_aim_sliders);
            difficulty *= (1.0 - map.slider_factor) * cube(1.0 - dropped / map.hard_aim_sliders) + map.slider_factor;
        }
        let long = if self.total > 2000.0 { (self.total / 2000.0).log10() * 0.5 } else { 0.0 };
        let mut value = 4.0 * cube(difficulty) * (0.95 + 0.35 * (self.total / 2000.0).min(1.0) + long);
        if self.misses > 0.0 {
            value *= miss_penalty((self.misses + breaks).min(self.imperfect + self.tick_miss), map.hard_aim_notes);
        }
        if self.has(Mod::Blinds) {
            let hp = f64::from(map.settings.hp);
            let bonus = self.total * (0.0016 / (1.0 + 2.0 * self.misses)) * pow(self.accuracy, 16.0);
            value *= 1.3 + bonus * (1.0 - 0.003 * hp * hp);
        } else if self.has(Mod::Traceable) {
            value *= 1.0 + self.traceable();
        }
        value * self.accuracy
    }

    /// What tapping is worth.
    fn speed(&self, breaks: f64, deviation: Option<f64>) -> f64 {
        let (Some(deviation), false) = (deviation, self.has(Mod::Relax)) else { return 0.0 };
        // Nobody who really taps this fast is that far off.
        let mut difficulty = self.map.speed;
        let off = 22.0 / deviation;
        let most = 2.9 + 1.45 * (off * off * off * off * off);
        if difficulty > most {
            let lowered = 0.45 * (((difficulty - most) / 0.45 + 1.0).ln() + most / 0.45);
            difficulty *= blend(lowered, difficulty, 1.0 - progress(deviation, 22.0, 27.0)) / difficulty;
        }
        let mut value = harmonic_pp(difficulty);
        if self.misses > 0.0 {
            value *= miss_penalty((self.misses + breaks).min(self.imperfect + self.tick_miss), self.map.hard_speed_notes);
        }
        if self.has(Mod::Blinds) {
            value *= 1.12;
        }
        let window = ROOT_2 * 20.0 * pow(4.0 / difficulty, 0.35);
        let accuracy = erf(window / (deviation * ROOT_2));
        value * (accuracy * accuracy)
    }

    /// What hitting exactly is worth.
    fn accuracy_pp(&self) -> f64 {
        if self.has(Mod::Relax) {
            return 0.0;
        }
        let map = self.map;
        let sliders = if !self.classic || self.v2 { map.sliders } else { 0 };
        let objects = f64::from(map.circles + sliders);
        let mut better = 0.0;
        if objects > 0.0 {
            let great = f64::from(self.score.hits.great) - (self.total - objects).max(0.0);
            better = ((great * 6.0 + self.ok * 2.0 + self.meh) / (objects * 6.0)).max(0.0);
        }
        let mut value = pow(1.52163, self.od) * pow(better, 24.0) * 2.83;
        value *= pow(objects / 1000.0, if objects < 1000.0 { 0.3 } else { 0.1 });
        if self.has(Mod::Blinds) {
            value *= 1.14;
        } else if self.has(Mod::Traceable) {
            value *= 1.0 + 0.08 * progress(self.ar, 11.5, 10.0);
        }
        value
    }

    /// What reading is worth.
    fn reading(&self, breaks: f64) -> f64 {
        let mut value = harmonic_pp(self.map.reading);
        if self.misses > 0.0 {
            value *= miss_penalty(self.misses + breaks, self.map.hard_reading_notes);
        }
        value * cube(self.accuracy)
    }

    /// What playing in the dark is worth.
    fn flashlight(&self) -> f64 {
        let Some(difficulty) = self.map.flashlight else { return 0.0 };
        let mut value = 25.0 * (difficulty * difficulty);
        if self.misses > 0.0 && self.total > 0.0 {
            value *= 0.97 * pow(1.0 - pow(self.misses / self.total, 0.775), pow(self.misses, 0.875));
        }
        if self.max_combo > 0.0 {
            value *= (pow(self.combo, 0.8) / pow(self.max_combo, 0.8)).min(1.0);
        }
        value * (0.5 + self.accuracy / 2.0)
    }

    /// The combo of a play that only dropped some slider ends.
    fn nearly_full_combo(&self) -> f64 {
        let sliders = f64::from(self.map.sliders);
        let top = self.map.aim_top_slider_factor.min(1.0);
        self.max_combo - (4.0 + (0.04 + 0.06 * (top * top)) * sliders).min(sliders)
    }

    /// About how many misses would lead to this combo.
    fn misses_by_combo(&self) -> f64 {
        if self.map.sliders == 0 {
            return self.miss;
        }
        let full = if self.classic { self.nearly_full_combo() } else { self.max_combo - self.ends_missed };
        let misses = if self.combo < full { full / self.combo.max(1.0) } else { self.miss };
        if self.classic { self.no_more_than_possible(misses) } else { misses.min(self.tick_miss + self.miss) }
    }

    /// Misses can't be more than the bad hits, and slider breaks not more than the lost combo allows.
    fn no_more_than_possible(&self, misses: f64) -> f64 {
        let misses = misses.min(self.imperfect);
        let breaks = f64::from(self.map.sliders).min(((self.max_combo - self.combo) / 2.0).trunc());
        if misses - self.miss > breaks { self.miss + breaks } else { misses }
    }

    /// About how many misses would lead to the points of a score from before lazer.
    fn misses_by_points(&self, points: f64) -> f64 {
        let map = self.map;
        if map.max_combo == 0 {
            return 0.0;
        }
        let most = if map.sliders == 0 {
            self.miss
        } else {
            let full = self.nearly_full_combo();
            let combo = f64::from(self.score.combo);
            self.no_more_than_possible(if combo < full { pow(full / combo.max(1.0), 2.5) } else { 0.0 })
        };
        let factor = map.classic_factor * multiplier(&map.mods, Mode::Osu);
        let grown = map.classic_combo_points / (300.0 / 25.0 * map.classic_factor);
        let per_object = (self.max_combo - 2.0) * self.max_combo / (self.max_combo + 2.0 * (grown - 1.0)).max(1.0);
        let points_at = |combo: f64| {
            let objects = combo / per_object - 1.0;
            let mut grown = 0.0;
            if per_object > 0.0 {
                grown = (2.0 * (per_object - 1.0) + (objects - 1.0) * per_object) * objects / 2.0;
            }
            grown *= self.score.accuracy * 300.0 / 25.0 * factor;
            let hit = (self.total - self.miss) * combo / self.max_combo;
            grown + (300.0 + map.points_per_object) * self.score.accuracy * hit
        };
        let combo = f64::from(self.score.combo);
        let rest = points - points_at(combo);
        if rest <= 0.0 {
            return most;
        }
        (points_at(self.max_combo - combo) / rest).max(1.0).min(most)
    }

    /// How many of the 100s and 50s were sliders that broke the combo.
    fn slider_breaks(&self, top_sliders: f64) -> f64 {
        let mistakes = self.ok + self.meh;
        if !self.classic || mistakes == 0.0 {
            return 0.0;
        }
        let missing = 1.0 - self.combo / self.max_combo;
        let breaks = mistakes.min(self.misses * top_sliders);
        let certain = (mistakes - breaks + 4.5) / (mistakes + 4.0);
        breaks * smooth(self.misses, 1.0, 2.0) * certain * logistic(missing, 0.33, 15.0, 1.0)
    }

    /// How far off the player was on fast notes, if there is enough to tell.
    fn speed_deviation(&self) -> Option<f64> {
        if self.total - self.miss == 0.0 {
            return None;
        }
        // The worst hits are taken as the ones on fast notes.
        let notes = self.map.speed_notes + (self.total - self.map.speed_notes) * 0.1;
        let miss = self.miss.min(notes);
        let meh = self.meh.min(notes - miss);
        let ok = self.ok.min(notes - miss - meh);
        let great = (notes - miss - meh - ok).max(0.0);
        if great + ok + meh <= 0.0 {
            return None;
        }

        let [great_window, ok_window, meh_window] = self.windows;
        let n = (great + ok).max(1.0);
        let p = great / n;
        let sure = p.min(sure_share(n, p));
        let deviation = if sure > 0.01 {
            let deviation = great_window / (ROOT_2 * erf_inv(sure));
            let far = ok_window / deviation;
            let tail = (2.0 / std::f64::consts::PI).sqrt() * ok_window * (-0.5 * (far * far)).exp()
                / (deviation * erf(ok_window / (ROOT_2 * deviation)));
            deviation * (1.0 - tail).sqrt()
        } else {
            ok_window / 3_f64.sqrt()
        };
        let of_meh = (meh_window * meh_window + ok_window * meh_window + ok_window * ok_window) / 3.0;
        Some((((great + ok) * (deviation * deviation) + meh * of_meh) / (great + ok + meh)).sqrt())
    }

    /// The bonus of Traceable. The faster notes appear, the smaller it is.
    fn traceable(&self) -> f64 {
        let visible = pow(self.map.slider_factor, 6.0);
        let mut bonus = 0.0275 + 0.025 * (12.0 - self.ar.max(7.0)) * (0.5 + visible / 2.0);
        if self.ar < 7.0 {
            bonus += 0.025 * (7.0 - self.ar.max(0.0)) * visible;
        }
        if self.ar < 0.0 {
            bonus += 0.025 * (1.0 - pow(1.5, self.ar)) * visible;
        }
        bonus
    }
}

/// What is left after some misses. On maps with many hard notes it is more.
fn miss_penalty(misses: f64, hard_notes: f64) -> f64 {
    let notes = 4.0 * hard_notes.max(1.0).ln();
    if notes == 0.0 { 0.0 } else { 0.93 / (misses / notes + 1.0) }
}
