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

//! osu!mania

mod notes;

use crate::{
    classic::{ClassicScore, multiplier},
    gradual::{self, Skill},
    map::{Beatmap, Mode, Settings},
    math::{between, logistic, pow, round},
    mods::{Mod, Mods},
    score::{Hits, Score},
    skill::{Fade, Stretches, weigh_long},
};
pub use notes::Note;
use notes::{Board, keys};

/// How hard a map is in osu!mania.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difficulty {
    /// The mods that this was worked out with.
    pub mods: Mods,
    /// The settings of the map with these mods.
    pub settings: Settings,
    /// Whether the map was made for osu!.
    pub convert: bool,
    /// The star rating.
    pub stars: f64,
    /// The highest possible combo.
    pub max_combo: u32,
    /// The number of columns.
    pub keys: u32,
    /// The number of notes that aren't held.
    pub notes: u32,
    /// The number of held notes.
    pub holds: u32,
}

/// What a play is worth in osu!mania.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Performance {
    /// All of it.
    pub pp: f64,
    /// For the difficulty of the map, before mods that make it easier.
    pub difficulty: f64,
}

/// The hit windows from the best result to a miss, in milliseconds.
pub(crate) fn windows(map: &Difficulty) -> [f64; 6] {
    let od = f64::from(map.settings.od);
    let mods = &map.mods;
    let easier = if mods.has(Mod::HardRock) {
        1.4
    } else if mods.has(Mod::Easy) {
        1.0 / 1.4
    } else {
        1.0
    };
    let windows = if !mods.has(Mod::Classic) || mods.has(Mod::ScoreV2) {
        [(22.4, 19.4, 13.9), (64.0, 49.0, 34.0), (97.0, 82.0, 67.0), (127.0, 112.0, 97.0), (151.0, 136.0, 121.0), (188.0, 173.0, 158.0)]
            .map(|range| between(od, range))
    } else if map.convert {
        let (great, good) = if od.round_ties_even() <= 4.0 { (47.0, 77.0) } else { (34.0, 67.0) };
        [16.0, great, good, 97.0, 121.0, 158.0]
    } else {
        let more = 3.0 * (10.0 - od).clamp(0.0, 10.0);
        [16.0, 34.0 + more, 67.0 + more, 97.0 + more, 121.0 + more, 158.0 + more]
    };
    windows.map(|window| (window * (mods.rate() / easier)).floor() + 0.5)
}

/// The number of columns and the notes, with mods.
pub(crate) fn notes(map: &Beatmap, mods: &Mods) -> (u32, Vec<Note>) {
    let board = Board::new(map, mods);
    (board.keys as u32, board.notes)
}

/// Works out how hard a map is.
pub(crate) fn difficulty(map: &Beatmap, mods: &Mods) -> Difficulty {
    let mut course = Course::new(map, mods);
    for pair in course.sorted.windows(2) {
        course.strain.add(&pair[0], &pair[1]);
    }
    course.strain.finish(count(course.base, &course.notes))
}

/// Counts the notes.
fn count(base: Difficulty, notes: &[Note]) -> Difficulty {
    let holds = notes.iter().filter(|note| note.held).count() as u32;
    let max_combo = notes.iter().map(|note| 1 + ((note.end - note.time) / 100.0) as u32).sum();
    Difficulty { max_combo, notes: notes.len() as u32 - holds, holds, ..base }
}

/// A map while it is rated.
pub(crate) struct Course {
    /// What is known without looking at the notes.
    base: Difficulty,
    notes: Vec<Note>,
    /// The notes in the order in which they are rated.
    sorted: Vec<Note>,
    strain: Strain,
}

impl Course {
    /// The map before its first step.
    pub fn new(map: &Beatmap, mods: &Mods) -> Self {
        let board = Board::new(map, mods);
        let base = Difficulty {
            mods: *mods,
            settings: mods.apply(map.settings, Mode::Mania),
            convert: map.mode != Mode::Mania,
            stars: 0.0,
            max_combo: 0,
            keys: board.keys as u32,
            notes: 0,
            holds: 0,
        };
        let first = board.notes.first().map_or(0.0, |first| first.time);
        let rate = mods.rate_between(first, || board.notes.iter().map(|note| note.end).fold(f64::MIN, f64::max));
        let mut sorted = board.notes.clone();
        old_sort(&mut sorted);
        Self { base, notes: board.notes, sorted, strain: Strain::new(board.keys as usize, rate) }
    }
}

impl gradual::Course for Course {
    fn objects(&self) -> usize {
        self.notes.len()
    }

    fn object_end(&self, object: usize) -> f64 {
        self.notes[object].end
    }

    fn steps(&self) -> usize {
        self.sorted.len().saturating_sub(1)
    }

    fn step_time(&self, step: usize) -> f64 {
        self.sorted[step + 1].time
    }

    fn step_end(&self, step: usize) -> f64 {
        self.sorted[step + 1].end
    }

    fn add(&mut self, step: usize) {
        self.strain.add(&self.sorted[step], &self.sorted[step + 1]);
    }

    fn now(&self) -> Vec<(Skill, f64)> {
        vec![(Skill::Keys, self.strain.now)]
    }

    fn difficulty(&self, objects: usize) -> crate::Difficulty {
        crate::Difficulty::Mania(self.strain.clone().finish(count(self.base, &self.notes[..objects])))
    }
}

/// How hard it is to press all these keys.
#[derive(Clone)]
struct Strain {
    rate: f64,
    own_fade: Fade,
    fade: Fade,
    stretches: Stretches,
    /// The start and end of the last note of every column.
    before: Vec<Option<(f64, f64)>>,
    /// The strain of every column.
    own: Vec<f64>,
    highest: f64,
    all: f64,
    now: f64,
}

impl Strain {
    /// No strain yet.
    fn new(keys: usize, rate: f64) -> Self {
        Self {
            rate,
            own_fade: Fade::new(0.125),
            fade: Fade::new(0.3),
            stretches: Stretches::new(),
            before: vec![None; keys],
            own: vec![0.0; keys],
            highest: 0.0,
            all: 1.0,
            now: 0.0,
        }
    }

    /// Goes from one note to the next.
    fn add(&mut self, last: &Note, note: &Note) {
        let (last_start, start, end) = (last.time / self.rate, note.time / self.rate, note.end / self.rate);
        let delta = (note.time - last.time) / self.rate;
        let Self { own_fade, fade, before, own, .. } = self;
        let (highest, all) = (self.highest, self.all);
        if self.stretches.started() {
            self.stretches.go_to(start, self.now, last_start, |ms| highest * own_fade.after(ms) + all * fade.after(ms));
        }

        let (mut held, mut crossed, mut closest) = (1.0, false, (end - start).abs());
        for (from, to) in before.iter().flatten() {
            let earlier = start - 1.0 > *from;
            if earlier && to - 1.0 > end {
                held = 1.25;
            }
            crossed |= earlier && to - 1.0 > start && end - 1.0 > *to;
            closest = closest.min((end - to).abs());
        }
        let column = note.column as usize;
        let since = before[column].map_or(start, |(from, _)| start - from);
        own[column] = own[column] * own_fade.after(since) + 2.0 * held;
        self.highest = if delta <= 1.0 { highest.max(own[column]) } else { own[column] };
        let release = if crossed { logistic(closest, 30.0, 0.27, 1.0) } else { 0.0 };
        self.all = all * fade.after(delta) + (1.0 + release) * held;
        self.now = self.highest + self.all;
        self.stretches.add(start, self.now);
        before[column] = Some((start, end));
    }

    /// Adds everything up.
    fn finish(self, base: Difficulty) -> Difficulty {
        let strain = if self.stretches.started() { weigh_long(&self.stretches.finish()) } else { 0.0 };
        Difficulty { stars: strain * 0.019, ..base }
    }
}

/// Sorts by whole milliseconds. Notes at the same time end up in the order that the first .NET would leave them in.
fn old_sort(mut notes: &mut [Note]) {
    let time = |note: &Note| round(note.time);
    while notes.len() > 1 {
        let last = notes.len() - 1;
        let middle = last / 2;
        for (a, b) in [(0, middle), (0, last), (middle, last)] {
            if time(&notes[a]) > time(&notes[b]) {
                notes.swap(a, b);
            }
        }
        let pivot = time(&notes[middle]);
        let (mut left, mut right) = (0, last as isize);
        while left as isize <= right {
            while time(&notes[left]) < pivot {
                left += 1;
            }
            while pivot < time(&notes[right as usize]) {
                right -= 1;
            }
            if left as isize > right {
                break;
            }
            notes.swap(left, right as usize);
            left += 1;
            right -= 1;
        }
        let (low, rest) = notes.split_at_mut((right + 1) as usize);
        let high = &mut rest[left - low.len()..];
        // The shorter part first, so that this never goes deep.
        (notes, _) = if low.len() <= high.len() { (high, old_sort(low)) } else { (low, old_sort(high)) };
    }
}

impl Difficulty {
    /// What a play is worth.
    pub fn performance(&self, score: &Score) -> Performance {
        let hits = &score.hits;
        let total = hits.total() as f64;
        let worth = [(hits.perfect, 320), (hits.great, 300), (hits.good, 200), (hits.ok, 100), (hits.meh, 50)];
        let points: u64 = worth.iter().map(|(count, points)| u64::from(*count) * points).sum();
        let accuracy = if total == 0.0 { 0.0 } else { points as f64 / (total * 320.0) };
        let hard = 8.0 * pow((self.stars - 0.15).max(0.05), 2.2);
        let difficulty = hard * (5.0 * accuracy - 4.0).max(0.0) * (1.0 + 0.1 * (total / 1500.0).min(1.0));
        let mut multiplier = 1.0;
        if self.mods.has(Mod::NoFail) {
            multiplier *= 0.75;
        }
        if self.mods.has(Mod::Easy) {
            multiplier *= 0.5;
        }
        Performance { pp: difficulty * multiplier, difficulty }
    }

    /// The hits of a perfect play. The end of a held note counts too, except in the scoring before lazer.
    pub fn perfect_hits(&self) -> Hits {
        let ends = if self.mods.has(Mod::Classic) { 0 } else { self.holds };
        Hits { perfect: self.notes + self.holds + ends, ..Hits::default() }
    }
}

/// The points of a perfect play before lazer were the same on every map. Another number of keys made them less.
pub(crate) fn classic(map: &Beatmap, mods: &Mods) -> ClassicScore {
    let more = keys(map, mods) - keys(map, &Mods::none());
    let keys = match more {
        0 => 1.0,
        1.. => 0.9,
        fewer => 0.9 + 0.04 * f64::from(fewer),
    };
    ClassicScore { combo: 1_000_000, multiplier: multiplier(mods, Mode::Mania) * keys, ..ClassicScore::default() }
}
