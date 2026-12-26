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

//! How hard it is to tap the notes: how fast they are and how their rhythm changes.

use super::steps::{Step, Steps, double_tap};
use crate::{
    math::{add_up, from_bpm, logistic, pow, progress, smooth_bell, to_bpm, within},
    mods::{Mod, Mods},
    skill::{Fade, Harmonic, Known, count_near},
};

/// How far back the rhythm still matters.
const MEMORY: f64 = 5000.0;
/// How many notes back the rhythm still matters.
const MEMORY_NOTES: usize = 32;

/// How hard it is to tap in time.
#[derive(Clone)]
pub(super) struct Speed {
    fade: Fade,
    /// What is left of the stamina. It lasts long, but a real break brings all of it back.
    rest: Known,
    burst: f64,
    stamina: f64,
    /// A bonus for very fast notes.
    fast: Known,
    off: bool,
    autopilot: bool,
    all: Vec<f64>,
    sliders: Vec<f64>,
    islands: Vec<(Island, u32)>,
    /// The last notes that came faster or slower than the one before, one bit for each.
    uneven: u64,
    /// The last spinners, one bit for each.
    spinners: u64,
    /// How little the same island counts when it comes again.
    again: Known<64>,
}

/// Notes in a row with the same distance.
#[derive(Clone, Copy)]
struct Island {
    gap: i32,
    notes: i32,
}

impl Island {
    /// The first note of an island, this many milliseconds after the last one.
    fn new(gap: f64) -> Self {
        Self { gap: (gap as i32).max(25), notes: 1 }
    }

    /// Whether another island is about as fast.
    fn close_to(self, other: Self, allowed: f64) -> bool {
        ((i64::from(self.gap) - i64::from(other.gap)).abs() as f64) < allowed
    }
}

/// The gap before a note, never quite zero.
fn gap(step: &Step) -> f64 {
    step.delta.max(1e-7)
}

/// The larger number divided by the smaller one.
fn ratio(a: f64, b: f64) -> f64 {
    a.max(b) / a.min(b)
}

/// Rhythms are easy if one gap is a multiple of the other.
fn unevenness(ratio: f64) -> f64 {
    1.0 + 20.0 * smooth_bell(ratio - ratio.trunc()).min(0.5)
}

/// How hard it is to change from the rhythm of `last` to the one of `step`.
pub(super) fn change(step: &Step, last: &Step, allowed: f64) -> f64 {
    let (now, before) = (gap(step), gap(last));
    let longer = ratio(before, now);
    let noticed = within(((before - now).abs() - allowed) / allowed, 0.0, 1.0);
    let mut change = unevenness(longer);
    if last.slider {
        let lazy = unevenness(ratio(step.gap_from_lazy_end, now));
        let real = unevenness(ratio(step.gap_from_end, now));
        change = lazy.min(real).min(change);
    }
    change * (noticed * within(2.0 - longer / 8.0, 0.0, 1.0))
}

impl Speed {
    /// Everything about tapping that is the same for the whole map.
    pub fn new(mods: &Mods, steps: &Steps) -> Self {
        Self {
            fade: Fade::new(0.3),
            rest: Known::new(),
            burst: 0.0,
            stamina: 0.0,
            fast: Known::new(),
            off: mods.has(Mod::Relax),
            autopilot: mods.has(Mod::Autopilot),
            all: Vec::with_capacity(steps.count),
            sliders: Vec::new(),
            islands: Vec::new(),
            uneven: 0,
            spinners: 0,
            again: Known::new(),
        }
    }

    /// Rates the step at this place of the list.
    pub fn add(&mut self, steps: &Steps, i: usize) {
        let step = &steps.near[i];
        if self.off {
            self.all.push(0.0);
            return;
        }
        // Two notes that can be hit with one double tap are more like a single one.
        let double = i.checked_sub(1).map_or(0.0, |last| steps.near[last].gap * step.double_tap);
        let mut fast = 0.0;
        let gap = step.gap + double * 0.4;
        if to_bpm(gap, 4.0) > 200.0 {
            fast = self.fast.get(gap, || pow((from_bpm(200.0, 4.0) - gap) / 44.0, 2.1));
        }
        let mut burst = (1.0 + fast) * 1000.0 / gap;
        let mut stamina = if step.spinner { 0.0 } else { 1000.0 / (step.gap + double) };
        if self.autopilot {
            burst *= 0.5;
            stamina *= 0.5;
        }
        self.burst = self.burst * self.fade.after(step.gap) + burst * 0.985;
        self.stamina = self.stamina * self.rest.get(step.gap, || pow(0.1, pow(step.gap / 1000.0, 2.5) * 2.75)) + stamina * 0.043;
        let total = self.burst * self.rhythm(steps, i) + self.stamina;
        if step.slider {
            self.sliders.push(total);
        }
        self.all.push(total);
    }

    /// How much the last seconds changed their rhythm, 1 if they didn't.
    fn rhythm(&mut self, steps: &Steps, i: usize) -> f64 {
        let list = &steps.near;
        let step = &list[i];
        let allowed = steps.great * 0.3;
        if let [.., older, last] = &list[..i] {
            self.uneven = self.uneven << 1 | u64::from((gap(older) - gap(last)).abs() >= allowed);
        }
        self.spinners = self.spinners << 1 | u64::from(i > 0 && list[i - 1].spinner);
        if step.spinner {
            return 0.0;
        }
        let count = i.min(MEMORY_NOTES);
        let near = |far: &usize| step.time - list[i - far].time < MEMORY;
        let all = 1..=count.saturating_sub(2);
        let far = if steps.sorted { all.rev().find(near).unwrap_or(0) } else { all.take_while(near).count() };
        if far == 0 {
            return 1.0;
        }

        let nothing = Island { gap: i32::MAX, notes: 1 };
        let (mut island, mut last_island) = (nothing, nothing);
        self.islands.clear();
        let mut total = 0.0;
        let mut start = 0.0;
        let mut counting = false;
        let mut last = i - 1 - far;
        if let Some(note) = list[last + 1..i].iter().find(|note| !note.spinner) {
            island = Island::new(gap(note));
        }
        let mut older = last - 1;
        // Notes that keep the rhythm only make their island longer. With a spinner on the way every note is looked at.
        let any_spinner = self.spinners & ((2 << far) - 1) != 0;
        let mut waiting = (1_u64 << far) - 1;
        if !any_spinner {
            waiting &= self.uneven;
        }
        let mut left = far;
        while waiting != 0 {
            let back = waiting.ilog2() as usize;
            waiting ^= 1 << back;
            let now = i - 1 - back;
            let note = &list[now];
            if note.spinner {
                continue;
            }
            if !any_spinner {
                island.notes += (left - back - 1) as i32;
                (left, last, older) = (back, now - 1, now - 2);
            }
            let (gap_now, gap_last) = (gap(note), gap(&list[last]));
            let differs = (gap_last - gap_now).abs();
            if differs < allowed {
                island.notes += 1;
            }
            let speeds_up = gap_last > gap_now + allowed;
            let mut value = 0.0;
            if counting && differs > allowed || !counting && speeds_up {
                value = if last + 1 == now { note.change } else { change(note, &list[last], allowed) };
            }
            if counting {
                if differs > allowed {
                    if note.slider {
                        value *= 0.5;
                    }
                    let both_long = island.notes > 1 && last_island.notes > 1;
                    if both_long && island.close_to(last_island, allowed) && island.notes % 2 == last_island.notes % 2 {
                        value *= 0.5;
                    }
                    if gap(&list[older]) > gap_last + allowed && speeds_up {
                        value *= 0.125;
                    }
                    if last_island.notes == island.notes {
                        value *= 0.5;
                    }
                    if speeds_up {
                        value *= 0.65;
                    }
                    let same = |other: Island| other.close_to(island, allowed) && other.notes == island.notes;
                    if let Some((_, seen)) = self.islands.iter_mut().find(|(known, _)| same(*known)) {
                        if same(last_island) {
                            *seen += 1;
                        }
                        if *seen > 1 {
                            let seen = f64::from(*seen);
                            let gap = f64::from(island.gap);
                            value *=
                                self.again.get(gap * 64.0 + seen, || (3.0 / seen).min(pow(1.0 / seen, logistic(gap, 58.33, 0.24, 2.75))));
                        }
                    } else {
                        self.islands.push((island, 1));
                    }
                    let double_tap = if last + 1 == now { note.double_tap } else { double_tap(note, &list[last], steps.great) };
                    value *= 1.0 - double_tap * 0.75;

                    let old = (MEMORY - (step.time - note.time)) / MEMORY;
                    let few = (count - (i - now)) as f64 / count as f64;
                    let counts = few.min(old);
                    total += if island.notes > 1 { (value * start).sqrt() * counts } else { 0.7 * counts };
                    start = value;
                    if gap_last + allowed < gap_now {
                        counting = false;
                    }
                    last_island = island;
                    island = Island::new(gap_now);
                }
            } else if speeds_up {
                counting = true;
                if note.slider {
                    value *= 0.6;
                }
                if list[last].slider {
                    value *= 0.6;
                }
                start = value;
                island = Island::new(gap_now);
            }
            older = last;
            last = now;
        }
        if !any_spinner {
            island.notes += left as i32;
        }
        total *= progress(f64::from(island.notes), 22.0, 3.0);
        (4.0 + total * 1.5).sqrt() / 2.0
    }

    /// How hard the last note was.
    pub fn last(&self) -> f64 {
        self.all.last().copied().unwrap_or(0.0)
    }

    /// The sum of all notes, and how many of them matter.
    pub fn finish(self, harmonic: &Harmonic) -> Summary {
        let (value, weights) = harmonic.sum(self.all.clone(), 20.0);
        let top = value / weights;
        let near = |values: &[f64]| if weights == 0.0 || top == 0.0 { 0.0 } else { count_near(values, top) };
        let highest = self.all.iter().copied().fold(0.0, f64::max);
        Summary {
            value,
            hard_notes: near(&self.all),
            top_sliders: near(&self.sliders),
            relevant_notes: match highest {
                0.0 => 0.0,
                highest => add_up(self.all.iter().map(|strain| logistic(strain / highest, 0.5, 12.0, 1.0))),
            },
        }
    }
}

/// What is left of the strains at the end.
pub(super) struct Summary {
    pub value: f64,
    pub hard_notes: f64,
    pub top_sliders: f64,
    pub relevant_notes: f64,
}
