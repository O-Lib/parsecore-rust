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

use std::collections::VecDeque;

use crate::math::{add_up, logistic, pow};

/// Remembers the last answer. Many notes in a row have the same distance, so it is often asked for again.
pub(crate) struct Kept(f64, f64);

impl Kept {
    /// No answer yet.
    pub fn new() -> Self {
        Self(f64::NAN, 0.0)
    }

    /// The answer for `key`, worked out only if it isn't the last one.
    pub fn get(&mut self, key: f64, work_out: impl FnOnce(f64) -> f64) -> f64 {
        if key != self.0 {
            *self = Self(key, work_out(key));
        }
        self.1
    }
}

/// How much is left of a strain after some time. Many notes in a row have the same distance, so the last answer is kept.
pub(crate) struct Fade {
    base: f64,
    last: (f64, f64),
}

impl Fade {
    /// Fades to `base` of its strength within a second.
    pub fn new(base: f64) -> Self {
        Self { base, last: (0.0, 1.0) }
    }

    /// What is left after some milliseconds. The last answer is kept, because rhythms repeat.
    pub fn after(&mut self, ms: f64) -> f64 {
        if ms != self.last.0 {
            self.last = (ms, pow(self.base, ms / 1000.0));
        }
        self.last.1
    }
}

/// The highest strain of every section of the map.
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

/// Adds up peaks, the highest one counts the most.
pub(crate) fn weigh(mut peaks: Vec<f64>, decay: f64) -> f64 {
    peaks.retain(|peak| *peak > 0.0);
    sort_down(&mut peaks);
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
pub(crate) struct Stretches {
    begin: f64,
    end: f64,
    peak: f64,
    /// Sorted, the highest one first.
    peaks: Vec<Peak>,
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
        Self { begin: f64::NAN, end: 0.0, peak: 0.0, peaks: Vec::new(), total: 0.0, waiting: VecDeque::new() }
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
        let place = self.peaks.partition_point(|peak| peak.value >= self.peak);
        self.peaks.insert(place, Peak { value: self.peak, length: length.round_ties_even() });
    }

    /// Closes all sections that end before `time`. `left_at` tells what is left of the strain when a new one starts.
    pub fn go_to(&mut self, time: f64, mut left_at: impl FnMut(f64) -> f64) {
        while time > self.end {
            self.save(self.end - self.begin);
            self.begin = self.end;
            self.peak = left_at(self.begin);
            self.end = match self.waiting.pop_front() {
                Some((strain, start)) => {
                    self.peak = self.peak.max(strain);
                    start + Self::LONGEST
                }
                None => self.begin + Self::LONGEST,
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
        values.retain(|value| *value > 0.0);
        sort_down(&mut values);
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
