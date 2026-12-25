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

//! Live pp and strain graphs: how hard a map is up to each object, and how hard every single note is.

use crate::{Beatmap, Difficulty, Error, Mode, Mods, catch, mania, osu, taiko};

/// What makes a map hard. Every mode has its own skills.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Skill {
    /// Getting to the notes, in osu!.
    Aim,
    /// The same, as if only the heads of sliders counted.
    AimWithoutSliders,
    /// Tapping, in osu!.
    Speed,
    /// Seeing what comes next, in osu! and osu!taiko.
    Reading,
    /// Playing in the dark, in osu! with Flashlight.
    Flashlight,
    /// Changing rhythms, in osu!taiko.
    Rhythm,
    /// Changing colours, in osu!taiko.
    Colour,
    /// Fast hits, in osu!taiko.
    Stamina,
    /// Moving the plate, in osu!catch.
    Movement,
    /// Pressing the keys, in osu!mania.
    Keys,
}

/// How hard every note is, for drawing a graph.
///
/// The skills use different scales, so only compare values of the same skill.
#[derive(Clone, Debug, PartialEq)]
pub struct Strains {
    /// When the notes come, in milliseconds of the map. A strain needs a note before it, so the first note is
    /// missing. In osu!taiko the first two are.
    pub times: Vec<f64>,
    /// The skills, each with one value for every time.
    pub skills: Vec<(Skill, Vec<f64>)>,
}

impl Strains {
    /// Turns the graph into this many bars. Each one covers the same length of time and is as high as its hardest
    /// note, or 0 if it has none. The times say where the bars start.
    pub fn bars(&self, count: usize) -> Self {
        let (Some(first), Some(last)) = (self.times.first(), self.times.last()) else { return self.clone() };
        let length = (last - first) / count as f64;
        let bar_at = |time: f64| (((time - first) / length) as usize).min(count.saturating_sub(1));
        let highest = |values: &[f64]| {
            let mut bars = vec![0.0; count];
            for (time, value) in self.times.iter().zip(values) {
                if let Some(bar) = bars.get_mut(bar_at(*time)) {
                    *bar = value.max(*bar);
                }
            }
            bars
        };
        Self {
            times: (0..count).map(|bar| first + bar as f64 * length).collect(),
            skills: self.skills.iter().map(|(skill, values)| (*skill, highest(values))).collect(),
        }
    }
}

/// How hard a map is up to one of its objects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// When this object is over, in milliseconds of the map.
    pub time: f64,
    /// The difficulty of everything up to here. Give it the hits so far to get live pp.
    pub difficulty: Difficulty,
}

/// A map that is rated object by object, see [`Beatmap::gradual`].
///
/// Skip objects with [`Iterator::nth`] to save time. Only the moments you ask for are worked out.
pub struct Gradual {
    course: Box<dyn Course>,
    objects: usize,
    steps: usize,
}

impl Gradual {
    /// Goes on by one object. Returns when it is over.
    fn go_on(&mut self) -> Option<f64> {
        if self.objects == self.course.objects() {
            return None;
        }
        let end = self.course.object_end(self.objects);
        self.objects += 1;
        // This can be more than one step: in osu!catch a slider has many fruits, and others can fall between them.
        while self.steps < self.course.steps() && self.course.step_end(self.steps) <= end {
            self.course.add(self.steps);
            self.steps += 1;
        }
        Some(end)
    }
}

impl Iterator for Gradual {
    type Item = Moment;

    fn next(&mut self) -> Option<Moment> {
        self.nth(0)
    }

    fn nth(&mut self, skip: usize) -> Option<Moment> {
        for _ in 0..skip {
            self.go_on()?;
        }
        let time = self.go_on()?;
        Some(Moment { time, difficulty: self.course.difficulty(self.objects) })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.course.objects() - self.objects;
        (left, Some(left))
    }

    fn count(self) -> usize {
        self.len()
    }

    fn last(mut self) -> Option<Moment> {
        self.nth(self.len().checked_sub(1)?)
    }
}

impl ExactSizeIterator for Gradual {}

impl std::iter::FusedIterator for Gradual {}

impl std::fmt::Debug for Gradual {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gradual").field("objects", &self.objects).field("left", &self.len()).finish_non_exhaustive()
    }
}

/// A map in one mode that is rated step by step. A step is the way from one note to the next.
pub(crate) trait Course: Send + Sync {
    /// The number of objects.
    fn objects(&self) -> usize;
    /// When an object is over.
    fn object_end(&self, object: usize) -> f64;
    /// The number of steps.
    fn steps(&self) -> usize;
    /// When the note of a step comes.
    fn step_time(&self, step: usize) -> f64;
    /// When the note of a step is over.
    fn step_end(&self, step: usize) -> f64;
    /// Rates a step. They have to come in order.
    fn add(&mut self, step: usize);
    /// The skills of this mode, and how hard the last step was for each of them.
    fn now(&self) -> Vec<(Skill, f64)>;
    /// How hard the map is, as if it ended after this many objects.
    fn difficulty(&self, objects: usize) -> Difficulty;
}

impl Beatmap {
    /// The map in one mode, before its first step.
    fn course(&self, mode: Mode, mods: &Mods) -> Result<Box<dyn Course>, Error> {
        self.check(mode, mods)?;
        Ok(match mode {
            Mode::Osu => Box::new(osu::Course::new(self, mods)),
            Mode::Taiko => Box::new(taiko::Course::new(self, mods)),
            Mode::Catch => Box::new(catch::Course::new(self, mods)),
            Mode::Mania => Box::new(mania::Course::new(self, mods)),
        })
    }

    /// Rates the map one object at a time, so you can show pp while someone is still playing.
    ///
    /// An object is a circle, a slider or a spinner. In osu!taiko and osu!mania it is a note, because one slider of
    /// osu! can become many notes there. Each moment adds up the whole map so far, so skip those you don't need with
    /// [`Iterator::nth`].
    pub fn gradual(&self, mode: Mode, mods: &Mods) -> Result<Gradual, Error> {
        Ok(Gradual { course: self.course(mode, mods)?, objects: 0, steps: 0 })
    }

    /// How hard every note is, for drawing a graph of the map.
    pub fn strains(&self, mode: Mode, mods: &Mods) -> Result<Strains, Error> {
        let mut course = self.course(mode, mods)?;
        let count = course.steps();
        let mut skills: Vec<(Skill, Vec<f64>)> = course.now().iter().map(|(skill, _)| (*skill, Vec::with_capacity(count))).collect();
        for step in 0..count {
            course.add(step);
            for ((_, values), (_, now)) in skills.iter_mut().zip(course.now()) {
                values.push(now);
            }
        }
        Ok(Strains { times: (0..count).map(|step| course.step_time(step)).collect(), skills })
    }
}
