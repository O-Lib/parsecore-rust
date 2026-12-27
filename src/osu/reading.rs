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

//! How hard it is to see what comes next.

use super::steps::{Step, Steps};
use crate::{
    math::{add_up, blend, cos_until, logistic, norm, pow, progress, within},
    mods::{Mod, Mods},
    skill::{Fade, Harmonic, Known, Sections},
};

/// Notes further away than this don't matter.
const WINDOW: f64 = Steps::REACH;
/// This many milliseconds at the start are easier, because players know them by heart.
const KNOWN: f64 = 40_000.0;

/// How hard it is to see what comes next.
#[derive(Clone)]
pub(super) struct Reading {
    fade: Fade,
    tempo: Fade,
    pub now: f64,
    hidden: bool,
    touch: bool,
    factor: f64,
    pull: Option<f64>,
    relax: bool,
    autopilot: bool,
    /// When the first note is.
    start: Option<f64>,
    all: Vec<f64>,
    /// How long notes are visible is nearly always the same, so what follows from it is remembered.
    short: Known,
    long: Known,
}

/// How much a note counts that is this far away: fully at first, and nothing at the end of the window.
fn weight_after(ms: f64) -> f64 {
    if ms <= WINDOW / 2.0 { 1.0 } else { within(2.0 - ms / (WINDOW / 2.0), 0.0, 1.0) }
}

impl Reading {
    /// Everything about reading that is the same for the whole map.
    pub fn new(mods: &Mods, steps: &Steps) -> Self {
        Self {
            fade: Fade::new(0.8),
            tempo: Fade::new(0.8),
            now: 0.0,
            hidden: mods.hides(),
            touch: mods.has(Mod::TouchDevice),
            factor: 0.825 + pow(steps.od.max(0.0), 2.2) / 1125.0,
            pull: mods.has(Mod::Magnetised).then(|| 1.0 - f64::from(mods.pull)),
            relax: mods.has(Mod::Relax),
            autopilot: mods.has(Mod::Autopilot),
            start: None,
            all: Vec::with_capacity(steps.count),
            short: Known::new(),
            long: Known::new(),
        }
    }

    /// Rates the step at this place of the list.
    pub fn add(&mut self, steps: &Steps, i: usize) {
        let step = &steps.near[i];
        let left = self.fade.after(step.delta);
        let mut value = if step.spinner { 0.0 } else { self.value(steps, i) };
        if self.touch {
            value = pow(value, 0.89);
        }
        if let Some(pull) = self.pull {
            value *= pull;
        }
        if self.relax {
            value *= 0.4;
        }
        if self.autopilot {
            value *= 0.1;
        }
        value *= self.factor;
        value = value * (1.0 - left) * 2.24;
        let start = *self.start.get_or_insert(step.time);
        if value != 0.0 && step.time <= start + KNOWN {
            let part = blend(1.0, 10.0, within((step.time - start) / KNOWN, 0.0, 1.0));
            value *= blend(0.2, 1.0, part.log10());
        }
        self.now = self.now * left + value;
        self.all.push(self.now);
    }

    /// How hard a note is to read, without the notes before it.
    fn value(&mut self, steps: &Steps, i: usize) -> f64 {
        let step = &steps.near[i];
        let preempt = step.preempt / steps.rate;
        let speed = (step.jump / step.gap).max(1.0);
        let coming = coming(steps, i);
        let passed = passed(steps, i, preempt);

        let mut ahead = coming.sqrt();
        if let Some(next) = steps.near.get(i + 1) {
            ahead *= next.spread;
        }
        let seen = passed + ahead;
        let short = self.short.get(preempt, || pow((500.0 - preempt).max(0.0) / 1000.0, 2.5) * 227.0);
        // Most notes are easy to read. The root is never less than the power below, and faster.
        let easy = seen.max(1.0) * seen.max(1.0).powi(3).sqrt().sqrt() * 1.001 * 0.4 * speed < 2.5;
        if easy && short == 0.0 && !self.hidden {
            return 0.0;
        }

        let turns = turns(&steps.near[..=i]);
        let dense = if easy { 0.0 } else { (pow(seen, 1.7) * 0.4 * turns * speed - 2.5).max(0.0) };
        let dense = if dense == 0.0 { 0.0 } else { pow(dense, 0.45) * 2.4 };
        let hidden = if self.hidden { self.hidden(steps, i, preempt, coming, passed, turns, speed) } else { 0.0 };
        // Having less time to look is harder.
        let hurry = 1.0 / (1.0 - self.tempo.after(step.gap));
        let short = if short == 0.0 {
            0.0
        } else {
            // On slow parts it counts less and less how short the notes are visible.
            let fast = step.jump / step.gap * hurry * 10.0;
            let more = short - fast;
            let base = if more > 0.0 { fast + (1.0 + more).ln() } else { short };
            (25.0 * base + 0.06 * fast * short) * turns
        };
        norm(1.5, &[short, hidden * hurry, dense * hurry])
    }

    /// How much harder a note is to read with Hidden.
    #[allow(clippy::too_many_arguments)]
    fn hidden(&mut self, steps: &Steps, i: usize, preempt: f64, coming: f64, passed: f64, turns: f64, speed: f64) -> f64 {
        let step = &steps.near[i];
        let mut value = (self.long.get(preempt, || pow(preempt, 2.2) * 0.01) + pow(coming + passed, 3.3) * 3.0) * turns * speed * 0.01;
        // Stacked notes that are gone before the one on top of them is hit.
        if let Some(last) = i.checked_sub(1).map(|last| &steps.near[last])
            && step.lazy_jump == 0.0
            && step.visible_hidden(last.map_time) == 0.0
            && last.time > step.time - preempt
        {
            value += 1_000_000.0 / (step.gap * step.gap);
        }
        pow(value, 0.4) * 0.28
    }

    /// The sum of all notes, and about how many of them are hard.
    pub fn finish(self, harmonic: &Harmonic) -> (f64, f64) {
        let (value, weights) = harmonic.sum(self.all.clone(), 4.0);
        let top = value / weights;
        if weights == 0.0 || top == 0.0 {
            return (value, 0.0);
        }
        (value, add_up(self.all.iter().map(|one| logistic(one / top, 1.15, 5.0, 1.1))))
    }
}

/// How many notes can be seen that come later.
fn coming(steps: &Steps, i: usize) -> f64 {
    let step = &steps.near[i];
    let mut total = 0.0;
    for next in &steps.near[i + 1..] {
        if step.hides(next) {
            break;
        }
        let away = next.time - step.time;
        total += next.visible(step.map_time) * weight_after(away);
    }
    total
}

/// How much the notes that were visible together with this one were in its way.
fn passed(steps: &Steps, i: usize, preempt: f64) -> f64 {
    let step = &steps.near[i];
    let mut total = 0.0;
    for last in steps.near[..i].iter().rev() {
        let away = step.time - last.time;
        if away > WINDOW || last.time < step.time - preempt {
            break;
        }
        total += step.visible(last.map_time) * last.spread * weight_after(away);
    }
    total
}

/// Falls from 1 to 0.2 if the angles of the last two seconds were all the same.
fn turns(steps: &[Step]) -> f64 {
    let Some((step, before)) = steps.split_last() else { return 1.0 };
    if step.angle.is_nan() {
        return 1.0;
    }
    let mut same = 0.0;
    for (between, old) in before.iter().rev().enumerate() {
        if !old.angle.is_nan() {
            let differs = (step.angle - old.angle).abs();
            let differs = if between >= 2 { differs.min(old.alternates) } else { differs };
            same += cos_until(30.0, differs * old.unstacked) * old.closeness;
        }
        // More than ten make no difference.
        if step.time - old.time >= 2000.0 || same >= 10.0 {
            break;
        }
    }
    if same <= 0.0 { 1.0 } else { within(2.0 / same, 0.2, 1.0) }
}

/// How hard it is to find the notes in the dark.
#[derive(Clone)]
pub(super) struct Flashlight {
    fade: Fade,
    pub now: f64,
    last_time: f64,
    sections: Sections,
    hidden: bool,
    /// Whether notes fade out too, and not only the circles around them.
    fades: bool,
    touch: bool,
    factors: [Option<f64>; 4],
    od_bonus: f64,
}

impl Flashlight {
    /// Everything about the dark that is the same for the whole map.
    pub fn new(mods: &Mods, steps: &Steps) -> Self {
        Self {
            fade: Fade::new(0.15),
            now: 0.0,
            last_time: 0.0,
            sections: Sections::new(400.0),
            hidden: mods.has(Mod::Hidden),
            fades: mods.hides(),
            touch: mods.has(Mod::TouchDevice),
            factors: [
                mods.has(Mod::Magnetised).then(|| 1.0 - f64::from(mods.pull)),
                mods.has(Mod::Deflate).then(|| progress(f64::from(mods.start_scale), 11.0, 1.0).clamp(0.1, 1.0)),
                mods.has(Mod::Relax).then_some(0.7),
                mods.has(Mod::Autopilot).then_some(0.4),
            ],
            od_bonus: 0.985 + steps.od.max(0.0) * steps.od.max(0.0) / 4000.0,
        }
    }

    /// Rates the step at this place of the list.
    pub fn add(&mut self, steps: &Steps, i: usize) {
        let step = &steps.near[i];
        let (now, last_time) = (self.now, self.last_time);
        self.sections.go_to(step.time, |time| if i == 0 { 0.0 } else { now * self.fade.after(time - last_time) });
        self.last_time = step.time;
        let mut value = if step.spinner { 0.0 } else { self.value(steps, i) };
        if self.touch {
            value = pow(value, 0.9);
        }
        for factor in self.factors.into_iter().flatten() {
            value *= factor;
        }
        value *= self.od_bonus;
        self.now = self.now * self.fade.after(step.delta) + value * 0.058;
        self.sections.add(self.now);
    }

    /// How hard a note is to find in the dark, after the ten notes before it.
    fn value(&self, steps: &Steps, i: usize) -> f64 {
        let step = &steps.near[i];
        let scale = 52.0 / steps.radius;
        let (mut value, mut time, mut repeated, mut close) = (0.0, 0.0, 0.0, 1.0);
        let mut later = step;
        for (back, old) in steps.near[..i].iter().rev().take(10).enumerate() {
            time += later.gap;
            later = old;
            let distance = f64::from((step.at - old.end_at).length());
            if back == 0 {
                close = (distance / 75.0).min(1.0);
            }
            let stacked = (old.lazy_jump / scale / 25.0).min(1.0);
            let visible = if self.fades { step.visible_hidden(old.map_time) } else { step.visible(old.map_time) };
            let unseen = 1.0 + 0.4 * (1.0 - visible);
            value += stacked * unseen * scale * distance / time;
            if !old.angle.is_nan() && !step.angle.is_nan() {
                let same = progress((old.angle - step.angle).abs(), 2_f64.to_radians(), 0.0);
                repeated += same * (1.0 - 0.1 * back as f64).max(0.0);
            }
        }
        value *= close;
        value *= value;
        value *= 0.2 + (1.0 - 0.2) / (repeated + 1.0);
        if self.hidden {
            value *= 1.2;
        }
        if step.slider {
            let length = step.lazy_length / scale / f64::from(step.repeats + 1);
            let mut bonus = pow(step.lazy_length, 0.8) * logistic(step.pace, 1.2, 10.0, 1.0);
            // What can be seen all the time doesn't have to be remembered.
            bonus *= (length / 150.0).min(1.0);
            if step.path_length > 0.0 {
                bonus *= (2.0 * length / step.path_length).min(1.0);
            }
            bonus /= 0.1 * f64::from(step.repeats) + 1.0;
            value += bonus * 2.5;
        }
        value
    }

    /// The sum of all sections. It is more on maps with many notes.
    pub fn finish(self, notes: usize) -> f64 {
        let total = add_up(self.sections.finish());
        let notes = notes as f64;
        let more = if notes > 200.0 { 0.2 * ((notes - 200.0) / 200.0).min(1.0) } else { 0.0 };
        total * (0.7 + 0.1 * (notes / 200.0).min(1.0) + more)
    }
}
