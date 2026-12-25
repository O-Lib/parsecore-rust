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

//! How hard it is to get the cursor to the notes.

use std::mem::take;

use super::{
    notes::RADIUS,
    steps::{DIAMETER, Step, Steps},
};
use crate::{
    math::{add_up, cos_until, logistic, logistic_exp, mix, pow, progress, smooth, smoother, to_bpm, within},
    mods::{Mod, Mods},
    skill::{Fade, Known, Peak, Stretches, count_near},
};

/// The aim skill, once with sliders and once as if only their heads counted.
#[derive(Clone)]
pub(super) struct Aim {
    pub with_sliders: Strain,
    pub heads_only: Strain,
    touch: bool,
    relax: bool,
    off: bool,
    pull: Option<f64>,
    od_bonus: f64,
    small_bonus: f64,
    small_root: f64,
    fade: Fade,
    /// A bonus for fast notes.
    tempo: Known,
    /// Powers of the agility. Far jumps to the same rhythm all need the same.
    agilities: Known,
    /// Notes that aren't part of the strain yet, and what players can choose from to get to them.
    waiting: Vec<Waiting>,
    choices: Vec<Choice>,
}

/// A note that isn't part of the strain yet.
#[derive(Clone, Copy)]
struct Waiting {
    time: f64,
    slider: bool,
    /// What is left of the strain before.
    left: f64,
    /// The places of its choices, with sliders and without. There is none if nothing has to be aimed.
    choices: [Option<usize>; 2],
}

/// Players jump to a note or flow through it. This is how hard both are.
#[derive(Clone, Copy)]
struct Choice {
    snap: f64,
    /// A [`part`] already.
    agility: f64,
    flow: f64,
    /// How far the note is from being stacked, which makes flowing harder.
    stacked: f64,
    jumps: f64,
    value: f64,
}

/// One strain of aiming. There is one with sliders and one without.
#[derive(Clone)]
pub(super) struct Strain {
    pub now: f64,
    last_time: f64,
    stretches: Stretches,
    all: Vec<f64>,
    sliders: Vec<f64>,
}

/// What the two versions of the skill see differently.
#[derive(Clone, Copy, PartialEq)]
struct Reach {
    distance: f64,
    last_distance: f64,
    /// The distance together with the slider before.
    dragged: Option<f64>,
    drag_speed: Option<f64>,
}

impl Aim {
    /// So many notes are finished at once. The formulas are long chains of powers, where every step waits for the one before.
    /// A processor is much faster if it can do the same step for many notes side by side.
    const AT_ONCE: usize = 32;

    /// Everything about aiming that is the same for the whole map.
    pub fn new(mods: &Mods, steps: &Steps) -> Self {
        let count = steps.count;
        Self {
            with_sliders: Strain::new(count),
            heads_only: Strain::new(count),
            touch: mods.has(Mod::TouchDevice),
            relax: mods.has(Mod::Relax),
            off: mods.has(Mod::Autopilot),
            pull: mods.has(Mod::Magnetised).then(|| 1.0 - f64::from(mods.pull)),
            od_bonus: 0.985 + steps.od.max(0.0) * steps.od.max(0.0) / 4000.0,
            small_bonus: pow(steps.small, 1.5),
            small_root: steps.small.sqrt(),
            fade: Fade::new(0.2),
            tempo: Known::new(),
            agilities: Known::new(),
            waiting: Vec::with_capacity(Self::AT_ONCE),
            choices: Vec::with_capacity(2 * Self::AT_ONCE),
        }
    }

    /// Rates the step at this place of the list.
    pub fn add(&mut self, steps: &Steps, i: usize) {
        let step = &steps.near[i];
        let left = self.fade.after(step.gap);
        let mut choices = [None; 2];
        if !self.off && !step.spinner {
            // The time that a strain needs to fade is the same as the one that makes a jump fast.
            let mut agility = i.checked_sub(1).map_or(0.0, |last| steps.near[last].lazy_length) + step.lazy_jump;
            agility = agility.min(DIAMETER * 1.2) / (DIAMETER * 1.2) * 1000.0 / step.gap;
            agility = agility * self.small_bonus * (1.0 / (1.0 - left)) * 2.35;

            // Without flow there is nothing to choose from.
            if i > 1 && !steps.near[i - 1].spinner {
                let last = &steps.near[i - 1];
                let lazy = Reach {
                    distance: step.lazy_jump,
                    last_distance: last.lazy_jump,
                    dragged: last.slider.then_some(last.lazy_length + step.lazy_jump),
                    drag_speed: step.slider.then_some(step.drag_speed),
                };
                let plain = Reach { distance: step.jump, last_distance: last.jump, dragged: None, drag_speed: None };
                let repetition = repetition(steps, i);
                let overlap = if i > 2 { overlap(steps, i) } else { 1.0 };
                let agility = self.agilities.get(agility, || part(agility));
                let mut choose = |reach: Reach| {
                    let choice = self.choice(steps, i, reach, repetition, overlap, agility)?;
                    self.choices.push(choice);
                    Some(self.choices.len() - 1)
                };
                let with = choose(lazy);
                choices = [with, if lazy == plain { with } else { choose(plain) }];
            }
        }
        self.waiting.push(Waiting { time: step.time, slider: step.slider, left, choices });
        if self.waiting.len() == Self::AT_ONCE {
            self.settle();
        }
    }

    /// Adds all waiting notes to the strain.
    pub fn settle(&mut self) {
        let mut choices = take(&mut self.choices);
        for choice in &mut choices {
            choice.flow = pow(choice.flow, 1.45) * choice.stacked * 242.0;
        }
        for choice in &mut choices {
            choice.jumps = part(choice.snap) + choice.agility;
        }
        for choice in &mut choices {
            choice.jumps = whole(choice.jumps);
        }
        for choice in &mut choices {
            choice.value = self.total(choice);
        }
        for note in &self.waiting {
            for (strain, choice) in [&mut self.with_sliders, &mut self.heads_only].into_iter().zip(note.choices) {
                strain.add(note, choice.map_or(0.0, |place| choices[place].value), &mut self.fade, self.off);
            }
        }
        self.waiting.clear();
        choices.clear();
        self.choices = choices;
    }

    /// The strain with sliders and without, turned into their values.
    pub fn finish(mut self) -> (Summary, Summary) {
        self.settle();
        (self.with_sliders.finish(), self.heads_only.finish())
    }

    /// How hard it is to jump to a note, and how hard to draw one line through all notes. Nothing if the notes are stacked.
    fn choice(&mut self, steps: &Steps, i: usize, reach: Reach, repetition: f64, overlap: f64, agility: f64) -> Option<Choice> {
        let (step, last) = (&steps.near[i], &steps.near[i - 1]);
        let Reach { distance, last_distance, .. } = reach;
        let stacked = smoother(distance, 0.0, RADIUS);
        if stacked == 0.0 {
            return None;
        }
        let speed = distance / step.gap;
        let dragged_speed = reach.dragged.map_or(speed, |dragged| speed.max(dragged / step.gap));
        let last_speed = last_distance / last.gap;
        let (short, long) = (step.gap.min(last.gap), step.gap.max(last.gap));

        let mut snap = dragged_speed * repetition;
        let mut flow = dragged_speed * self.small_root;
        let change = (long - short) / 50.0;
        flow *= 1.0 + (change * change * change * change).min(0.25);
        flow *= step.swing;
        if !step.angle.is_nan() {
            flow += dragged_speed * step.acute * overlap;
        }

        if !step.angle.is_nan() && !last.angle.is_nan() {
            let slower = dragged_speed.min(last_speed);
            let mut acute = 0.0;
            if step.acute != 0.0 && long < 1.25 * short {
                acute = step.acute * (0.08 + 0.92 * (1.0 - step.acute.min(last.acute_cubed)));
                acute *= slower * smoother(to_bpm(step.gap, 2.0), 300.0, 400.0) * smoother(distance, 0.0, DIAMETER * 2.0);
            }

            let mut wide = step.wide * (0.25 + 0.75 * (1.0 - step.wide.min(last.wide_cubed)));
            let mut wide_speed = distance / step.slow_gap;
            if let Some(dragged) = reach.dragged {
                wide_speed = wide_speed.max(dragged / step.slow_gap);
            }
            wide *= wide_speed.min(last_distance / last.slow_gap);
            if i > 2 {
                let apart = (steps.near[i - 3].at - last.at).length();
                if apart < 1.0 {
                    wide *= 1.0 - 0.55 * f64::from(1.0 - apart);
                }
            }
            snap += (acute * 2.41).max(wide * 9.67);

            let sharp = |angle: f64| smoother(angle, 110_f64.to_radians(), 60_f64.to_radians());
            let near = |distance: f64| pow(progress(distance, DIAMETER * 3.0, DIAMETER), 1.8);
            let apart = |distance: f64| smoother(distance, RADIUS, DIAMETER);
            let mut wiggle = slower * apart(distance);
            if wiggle != 0.0 {
                wiggle = wiggle * near(distance) * sharp(step.angle);
            }
            if wiggle != 0.0 {
                wiggle = wiggle * apart(last_distance) * near(last_distance) * sharp(last.angle);
            }
            snap += wiggle * 1.02;
        }

        let changed = (last_speed - speed).abs();
        let bonus = (DIAMETER * 1.25 / short).min(changed) * smooth(changed / last_speed.max(speed), 0.0, 1.0);
        snap += bonus * ((short / long) * (short / long)) * 0.9;
        flow += bonus * overlap * 0.52;
        if let Some(speed) = reach.drag_speed {
            snap += (if speed < 1.0 { speed } else { pow(speed, 0.75) }) * 1.5;
            flow += speed;
        }
        snap = snap * steps.small * self.tempo.get(step.gap, || 1.0 / (1.0 - pow(0.03, pow(step.gap / 1000.0, 0.65))));
        Some(Choice { snap: snap * 70.9, agility, flow, stacked, jumps: 0.0, value: 0.0 })
    }

    /// Players choose between jumping and flowing, whatever is easier.
    fn total(&self, choice: &Choice) -> f64 {
        let Choice { snap, agility, mut flow, mut jumps, .. } = *choice;
        let ratio = flow / jumps;
        let chance = if ratio == 0.0 {
            0.0
        } else if ratio.is_nan() {
            1.0
        } else {
            logistic_exp(-7.27 * ratio.ln(), 1.0)
        };
        if self.touch {
            jumps = whole(part(pow(snap, 0.89)) + agility);
        }
        if self.relax {
            jumps *= 0.75;
            flow *= 0.6;
        }
        let total = (jumps * chance + flow * (1.0 - chance)) * 1.12;
        self.pull.map_or(total, |pull| total * pull) * self.od_bonus
    }
}

/// What a value adds to a sum of powers. [`whole`] turns the sum back, both together are the same as [`crate::math::norm`].
fn part(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { pow(value, 1.2) }
}

/// The way back from a sum of [`part`]s.
fn whole(sum: f64) -> f64 {
    pow(sum, 1.0 / 1.2)
}

/// How little a pattern repeats itself.
fn repetition(steps: &Steps, i: usize) -> f64 {
    let (step, last) = (&steps.near[i], &steps.near[i - 1]);
    if step.angle.is_nan() || last.angle.is_nan() {
        return 1.0;
    }
    let unstacked = smoother(step.lazy_jump, 0.0, DIAMETER);
    let turned = cos_until(45.0, (step.angle - last.angle).abs() * unstacked);
    let base = 1.0 - 0.15 * last.acute * turned;
    if base == 1.0 {
        return 1.0;
    }
    let mut same = 0.0;
    for before in steps.near[i.saturating_sub(6)..i].iter().rev() {
        if step.gap.max(before.gap) > 1.1 * step.gap.min(before.gap) {
            break;
        }
        if !before.direction.is_nan() && !step.direction.is_nan() {
            same += cos_until(11.25, (step.direction - before.direction).abs());
        }
    }
    let new = if same > 0.0 { (0.5 / same).min(1.0) } else { 1.0 };
    let total = base + (1.0 - base) * (new * new) * 0.5 * unstacked;
    total * total
}

/// How little the last three notes lie on top of each other.
fn overlap(steps: &Steps, i: usize) -> f64 {
    let covers = |a: &Step, b: &Step| {
        let apart = (f64::from((a.at - b.at).length()) - steps.radius).max(0.0) / steps.radius;
        within(1.0 - apart * apart, 0.0, 1.0)
    };
    let (now, last, older) = (&steps.near[i], &steps.near[i - 1], &steps.near[i - 2]);
    1.0 - covers(now, last) * covers(now, older) * covers(last, older)
}

impl Strain {
    /// No strain yet, with room for `count` notes.
    fn new(count: usize) -> Self {
        Self { now: 0.0, last_time: 0.0, stretches: Stretches::new(), all: Vec::with_capacity(count), sliders: Vec::new() }
    }

    /// Adds a note with this value. `off` means that nothing has to be aimed.
    fn add(&mut self, note: &Waiting, value: f64, fade: &mut Fade, off: bool) {
        if self.stretches.started() {
            self.stretches.go_to(note.time, self.now, self.last_time, |ms| fade.after(ms));
        }
        self.last_time = note.time;
        if !off {
            self.now = self.now * note.left + value * (1.0 - note.left);
            if note.slider {
                self.sliders.push(self.now);
            }
        }
        self.stretches.add(note.time, self.now);
        self.all.push(self.now);
    }

    /// Turns the strain into its value and what else there is to say about it.
    fn finish(self) -> Summary {
        const LEFT: f64 = 1.0 - Stretches::DECAY;
        let (mut value, mut time) = (0.0, 0.0);
        let mut start = pow(Stretches::DECAY, 0.0);
        for peak in smooth_out(self.stretches.finish()) {
            time += peak.length / Stretches::LONGEST;
            let end = pow(Stretches::DECAY, time);
            value += peak.value * (start - end);
            start = end;
        }
        value /= LEFT;

        let top = value * LEFT;
        let highest = self.sliders.iter().copied().fold(0.0, f64::max);
        Summary {
            value,
            hard_notes: if top == 0.0 { self.all.len() as f64 } else { count_near(&self.all, top) },
            top_sliders: if top == 0.0 { 0.0 } else { count_near(&self.sliders, top) },
            hard_sliders: match highest {
                0.0 => 0.0,
                highest => add_up(self.sliders.iter().map(|strain| logistic(strain / highest, 0.5, 12.0, 1.0))),
            },
        }
    }
}

/// What is left of the strains at the end.
pub(super) struct Summary {
    pub value: f64,
    pub hard_notes: f64,
    pub top_sliders: f64,
    pub hard_sliders: f64,
}

/// Lowers the four hardest seconds, so that a single hard spot doesn't decide everything.
fn smooth_out(mut peaks: Vec<Peak>) -> Vec<Peak> {
    /// This many milliseconds are lowered.
    const TIME: f64 = 4000.0;
    /// They are cut into pieces of this length.
    const STEP: f64 = 20.0;
    peaks.retain(|peak| peak.value > 0.0);
    let (mut time, mut done) = (0.0, 0);
    // On short maps this comes across peaks that were lowered already.
    while done < peaks.len() && time < TIME {
        let peak = peaks[done];
        let mut used = 0.0;
        while used < peak.length {
            let part = mix(1.0, 10.0, within((time + used) / TIME, 0.0, 1.0)).log10();
            peaks.push(Peak { value: peak.value * mix(0.727, 1.0, part), length: (peak.length - used).min(STEP) });
            used += STEP;
        }
        time += peak.length;
        done += 1;
    }
    peaks.drain(..done);
    peaks.sort_by(|a, b| b.value.total_cmp(&a.value));
    peaks
}
