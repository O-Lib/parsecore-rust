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

use std::{f64::consts::PI, sync::Arc};

use super::steps::{Step, Steps};
use crate::{
    math::{add_up, blend, cos_until, logistic, mix, norm, pow, progress, within},
    mods::{Mod, Mods},
    skill::{Fade, Harmonic, Known, Sections},
};

/// Notes further away than this don't matter.
const WINDOW: f64 = 3000.0;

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
    /// The first minute counts less.
    calm_until: Option<f64>,
    calm_notes: f64,
    all: Vec<f64>,
    turns: Arc<[Turn]>,
    /// How long notes are visible is nearly always the same, so what follows from it is remembered.
    short: Known,
    long: Known,
}

/// What a note tells the notes after it about its angle.
struct Turn {
    time: f64,
    angle: f64,
    unstacked: f64,
    closeness: f64,
    /// How much the angles alternate from here on, pi if they don't.
    alternates: f64,
}

/// How much a note counts that is this far away: fully at first, and nothing at the end of the window.
fn weight_after(ms: f64) -> f64 {
    within(2.0 - ms / (WINDOW / 2.0), 0.0, 1.0)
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
            calm_until: None,
            calm_notes: 0.0,
            all: Vec::with_capacity(steps.list.len()),
            turns: (0..steps.list.len()).map(|i| Turn::new(&steps.list[i..])).collect(),
            short: Known::new(),
            long: Known::new(),
        }
    }

    /// Rates the step at this place of the list.
    pub fn add(&mut self, steps: &Steps, i: usize) {
        let step = &steps.list[i];
        let left = self.fade.after(step.delta);
        let mut value = if step.spinner || i == 0 { 0.0 } else { self.value(steps, i) };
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
        self.now = self.now * left + value * (1.0 - left) * 2.5;
        if step.time <= *self.calm_until.get_or_insert(step.time + 60_000.0) {
            self.calm_notes += 1.0;
        }
        self.all.push(self.now);
    }

    /// How hard a note is to read, without the notes before it.
    fn value(&mut self, steps: &Steps, i: usize) -> f64 {
        let step = &steps.list[i];
        let preempt = step.preempt / steps.rate;
        let speed = (step.lazy_jump / step.gap).max(1.0);
        let coming = coming(steps, i);
        let passed = passed(steps, i, preempt);
        let turns = turns(&self.turns[..=i]);

        let mut ahead = coming.sqrt();
        if let Some(next) = steps.list.get(i + 1) {
            ahead *= next.spread;
        }
        let dense = (pow(passed + ahead, 1.7) * 0.4 * turns * speed - 2.5).max(0.0);
        let dense = pow(dense, 0.45) * 2.4;

        let hidden = if self.hidden { self.hidden(steps, i, preempt, coming, passed, turns, speed) } else { 0.0 };
        let short = self.short.get(preempt, || pow((500.0 - preempt + (preempt - 500.0).abs()) / 2.0, 2.5) / 140_000.0) * (turns * speed);
        norm(1.5, &[short, hidden, dense]) * (1.0 / (1.0 - self.tempo.after(step.gap)))
    }

    /// How much harder a note is to read with Hidden.
    #[allow(clippy::too_many_arguments)]
    fn hidden(&mut self, steps: &Steps, i: usize, preempt: f64, coming: f64, passed: f64, turns: f64, speed: f64) -> f64 {
        let (step, last) = (&steps.list[i], &steps.list[i - 1]);
        let value = (self.long.get(preempt, || pow(preempt, 2.2) * 0.01) + pow(coming + passed, 3.3) * 3.0) * turns * speed * 0.01;
        let mut value = pow(value, 0.4) * 0.28;
        // Stacked notes that are gone before the one on top of them is hit.
        if step.lazy_jump == 0.0 && steps.visible(step, last.map_time, true) == 0.0 && last.time > step.time - preempt {
            value += 0.28 * 2500.0 / pow(step.gap, 1.5);
        }
        value
    }

    /// The sum of all notes, and about how many of them are hard.
    pub fn finish(self, harmonic: &Harmonic) -> (f64, f64) {
        let mut values: Vec<f64> = self.all.iter().copied().filter(|value| *value > 0.0).collect();
        for (i, value) in values.iter_mut().enumerate().take(self.calm_notes as usize) {
            *value *= mix(0.0, 1.0, mix(1.0, 10.0, i as f64 / self.calm_notes).log10());
        }
        let (value, weights) = harmonic.sum(values, 1.0);
        let top = value / weights;
        if weights == 0.0 || top == 0.0 {
            return (value, 0.0);
        }
        (value, add_up(self.all.iter().map(|one| logistic(one / top, 1.15, 5.0, 1.1))))
    }
}

/// How many notes can be seen that come later.
fn coming(steps: &Steps, i: usize) -> f64 {
    let step = &steps.list[i];
    let mut total = 0.0;
    for next in &steps.list[i + 1..] {
        let away = next.time - step.time;
        if away > WINDOW || step.time < next.time - next.preempt / steps.rate {
            break;
        }
        total += steps.visible(next, step.map_time, false) * weight_after(away);
    }
    total
}

/// How much the notes that were visible together with this one were in its way.
fn passed(steps: &Steps, i: usize, preempt: f64) -> f64 {
    let step = &steps.list[i];
    let shown = steps.shown(step);
    let mut total = 0.0;
    for last in steps.list[..i].iter().rev() {
        let away = step.time - last.time;
        if away > WINDOW || last.time < step.time - preempt {
            break;
        }
        total += shown(last.map_time) * last.spread * weight_after(away);
    }
    total
}

impl Turn {
    /// The first of these steps. The three after it say whether its angle comes back.
    fn new(steps: &[Step]) -> Self {
        let step = &steps[0];
        let mut alternates = PI;
        if let [old, last, second, third, ..] = steps
            && ![old, last, second, third].iter().any(|step| step.angle.is_nan())
        {
            let changes = (second.angle - old.angle).abs() + (third.angle - last.angle).abs();
            let sharp = progress(old.angle.min(last.angle) * 180.0 / PI, 20.0, 5.0);
            let weight = sharp * progress(old.angle.max(last.angle) * 180.0 / PI, 60.0, 120.0);
            alternates = blend(PI, 0.1 * changes, weight);
        }
        Self { time: step.time, angle: step.angle, unstacked: step.unstacked, closeness: step.closeness, alternates }
    }
}

/// Falls from 1 to 0.2 if the angles of the last two seconds were all the same.
fn turns(turns: &[Turn]) -> f64 {
    let Some((step, before)) = turns.split_last() else { return 1.0 };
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
        if step.time - old.time >= 2000.0 {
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
        let step = &steps.list[i];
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
        let step = &steps.list[i];
        let scale = 52.0 / steps.radius;
        let (mut value, mut time, mut repeated, mut close) = (0.0, 0.0, 0.0, 1.0);
        let mut later = step;
        for (back, old) in steps.list[..i].iter().rev().take(10).enumerate() {
            time += later.gap;
            later = old;
            if old.spinner {
                continue;
            }
            let distance = f64::from((step.at - old.end_at).length());
            if back == 0 {
                close = (distance / 75.0).min(1.0);
            }
            let stacked = (old.lazy_jump / scale / 25.0).min(1.0);
            let unseen = 1.0 + 0.4 * (1.0 - steps.visible(step, old.map_time, self.fades));
            value += stacked * unseen * scale * distance / time;
            if (old.angle - step.angle).abs() < 0.02 {
                repeated += (1.0 - 0.1 * back as f64).max(0.0);
            }
        }
        value *= close;
        value *= value;
        if self.hidden {
            value *= 1.0 + 0.2;
        }
        value *= 0.2 + (1.0 - 0.2) / (repeated + 1.0);
        if step.slider {
            let length = step.lazy_length / scale;
            let mut bonus = pow((length / step.drag_time - 0.5).max(0.0), 0.5) * length;
            if step.repeats > 0 {
                bonus /= f64::from(step.repeats + 1);
            }
            value += bonus * 1.3;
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
