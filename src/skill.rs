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

//! What all difficulty skills have in common: strain that fades, and how its peaks are added up.

use std::{cmp::Reverse, collections::VecDeque};

use crate::math::{add_up, logistic, pow};

/// Remembers the last answers to a slow question. Rhythms repeat, so there are only a few different ones.
#[derive(Clone)]
pub(crate) struct Known<const PLACES: usize = 16>([(f64, f64); PLACES]);

impl<const PLACES: usize> Known<PLACES> {
    /// Nothing is known yet.
    pub fn new() -> Self {
        Self([(f64::NAN, 0.0); PLACES])
    }

    /// The answer for `x`. It is only worked out if it isn't known.
    pub fn get(&mut self, x: f64, work_out: impl FnOnce() -> f64) -> f64 {
        // Mixes the digits, so that numbers close to each other get different places.
        let known = &mut self.0[(x.to_bits().wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 48) as usize % PLACES];
        if known.0 != x {
            *known = (x, work_out());
        }
        known.1
    }
}

/// How much is left of a strain after some time.
#[derive(Clone)]
pub(crate) struct Fade {
    base: f64,
    known: Known,
}

impl Fade {
    /// Fades to `base` of its strength within a second.
    pub fn new(base: f64) -> Self {
        Self { base, known: Known::new() }
    }

    /// What is left after some milliseconds.
    pub fn after(&mut self, ms: f64) -> f64 {
        self.known.get(ms, || pow(self.base, ms / 1000.0))
    }
}

/// The highest strain of every section of the map.
#[derive(Clone)]
pub(crate) struct Sections {
    length: f64,
    end: f64,
    peak: f64,
    peaks: Vec<f64>,
}

impl Sections {
    /// Sections with this length in milliseconds.
    pub fn new(length: f64) -> Self {
        Self { length, end: f64::NAN, peak: 0.0, peaks: Vec::new() }
    }

    /// Closes the sections that end before `time`. `left_at` tells how much strain is left when the next one starts.
    pub fn go_to(&mut self, time: f64, mut left_at: impl FnMut(f64) -> f64) {
        if self.end.is_nan() {
            self.end = (time / self.length).ceil() * self.length;
        }
        while time > self.end {
            self.peaks.push(self.peak);
            self.peak = left_at(self.end);
            self.end += self.length;
        }
    }

    /// A strain within the current section.
    pub fn add(&mut self, strain: f64) {
        self.peak = self.peak.max(strain);
    }

    /// The peaks of all sections, the last one included.
    pub fn finish(mut self) -> Vec<f64> {
        self.peaks.push(self.peak);
        self.peaks
    }
}

/// Sorts from the highest to the lowest.
pub(crate) fn sort_down(values: &mut [f64]) {
    values.sort_unstable_by(|a, b| b.total_cmp(a));
}

/// Leaves out everything that isn't above zero, and sorts the rest from the highest to the lowest.
fn keep_positive(values: &mut Vec<f64>) {
    values.retain(|value| *value > 0.0);
    // Above zero the bits of a number are in the same order as the number itself, and faster to compare.
    values.sort_unstable_by_key(|value| Reverse(value.to_bits()));
}

/// Adds up peaks, the highest one counts the most.
pub(crate) fn weigh(mut peaks: Vec<f64>, decay: f64) -> f64 {
    keep_positive(&mut peaks);
    let (mut total, mut weight) = (0.0, 1.0);
    for peak in peaks {
        total += peak * weight;
        weight *= decay;
    }
    total
}

/// About how many values are as high as `top`.
pub(crate) fn count_near(values: &[f64], top: f64) -> f64 {
    add_up(values.iter().map(|value| logistic(value / top, 0.88, 10.0, 1.1)))
}

/// A peak and how long it lasts.
#[derive(Clone, Copy)]
pub(crate) struct Peak {
    pub value: f64,
    pub length: f64,
}

/// Like [`Sections`], but a section starts anew with every note that is harder than the ones before it.
#[derive(Clone)]
pub(crate) struct Stretches {
    begin: f64,
    end: f64,
    peak: f64,
    /// Sorted, the highest one first.
    peaks: Vec<Peak>,
    last_place: usize,
    total: f64,
    waiting: VecDeque<(f64, f64)>,
}

impl Stretches {
    /// No section is longer than this, in milliseconds.
    pub const LONGEST: f64 = 400.0;
    /// A peak counts this much of the one before, if both last for the longest time.
    pub const DECAY: f64 = 0.9;
    /// How fast that is, the natural logarithm of 1 / 0.9.
    pub const SPEED: f64 = 0.10536051565782635;
    /// Peaks beyond this count for nothing.
    const KEPT: f64 = 11.0 / Self::SPEED * Self::LONGEST;

    /// No sections yet.
    pub fn new() -> Self {
        Self { begin: f64::NAN, end: 0.0, peak: 0.0, peaks: Vec::new(), last_place: 0, total: 0.0, waiting: VecDeque::new() }
    }

    /// Keeps the current peak and forgets the lowest ones that count for nothing any more.
    fn save(&mut self, length: f64) {
        self.insert(length);
        self.total += length;
        while self.total > Self::KEPT {
            let Some(lowest) = self.peaks.pop() else { break };
            self.total -= lowest.length;
        }
    }

    /// Puts the current peak in its place among the others.
    fn insert(&mut self, length: f64) {
        let peak = Peak { value: self.peak, length: length.round_ties_even() };
        // Most peaks of a long map are lower than all that are kept.
        if self.peaks.last().is_none_or(|lowest| lowest.value >= peak.value) {
            return self.peaks.push(peak);
        }
        // Strain rises in small steps, so the place is close to the last one.
        let mut place = self.last_place.min(self.peaks.len());
        while place > 0 && self.peaks[place - 1].value < peak.value {
            place -= 1;
        }
        while self.peaks.get(place).is_some_and(|other| other.value >= peak.value) {
            place += 1;
        }
        self.peaks.insert(place, peak);
        self.last_place = place;
    }

    /// Closes all sections that end before `time`. `now` is the strain of the last note, and `left_after` tells what is
    /// left of it after some milliseconds.
    pub fn go_to(&mut self, time: f64, now: f64, last_time: f64, mut left_after: impl FnMut(f64) -> f64) {
        while time > self.end {
            self.save(self.end - self.begin);
            self.begin = self.end;
            let passed = self.begin - last_time;
            (self.peak, self.end) = match self.waiting.pop_front() {
                // What is left can't be more than what there was.
                Some((strain, start)) if strain >= now && passed >= 0.0 => (strain, start + Self::LONGEST),
                Some((strain, start)) => (left_after(passed).max(strain), start + Self::LONGEST),
                None => (left_after(passed), self.begin + Self::LONGEST),
            };
        }
    }

    /// The strain of a note. If it is higher than the current peak, a new section starts.
    pub fn add(&mut self, time: f64, strain: f64) {
        if self.begin.is_nan() {
            (self.begin, self.end, self.peak) = (time, time + Self::LONGEST, strain);
        } else if strain > self.peak {
            self.waiting.clear();
            self.save(time - self.begin);
            (self.begin, self.end, self.peak) = (time, time + Self::LONGEST, strain);
        } else {
            while self.waiting.back().is_some_and(|last| last.0 < strain) {
                self.waiting.pop_back();
            }
            self.waiting.push_back((strain, time));
        }
    }

    /// Whether a note was added already.
    pub fn started(&self) -> bool {
        !self.begin.is_nan()
    }

    /// All peaks, the highest one first.
    pub fn finish(mut self) -> Vec<Peak> {
        self.insert(self.end - self.begin);
        self.peaks
    }
}

/// Adds up peaks, sorted from the highest to the lowest. The longer a peak lasts, the more it counts.
pub(crate) fn weigh_long(peaks: &[Peak]) -> f64 {
    let (mut total, mut time) = (0.0, 0.0);
    let mut start = 1.0;
    for peak in peaks.iter().filter(|peak| peak.value > 0.0) {
        time += peak.length / Stretches::LONGEST;
        let end = pow(Stretches::DECAY, time);
        total += peak.value * (start - end);
        start = end;
    }
    total / Stretches::SPEED
}

/// Weights that fall like 1/n^`fall`. Every harmonic sum of a map uses the same powers.
pub(crate) struct Harmonic {
    powers: Vec<f64>,
}

impl Harmonic {
    /// Weights for up to `count` values. The larger `fall` is, the less the easy ones count.
    pub fn new(count: usize, fall: f64) -> Self {
        Self { powers: (0..count).map(|index| pow(index as f64, fall)).collect() }
    }

    /// The sum and the sum of its weights.
    pub fn sum(&self, mut values: Vec<f64>, scale: f64) -> (f64, f64) {
        keep_positive(&mut values);
        let (mut total, mut weights) = (0.0, 0.0);
        for (index, (value, power)) in values.iter().zip(&self.powers).enumerate() {
            let extra = scale / (1 + index) as f64;
            let weight = (1.0 + extra) / (power + 1.0 + extra);
            weights += weight;
            total += value * weight;
        }
        (total, weights)
    }
}
