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
    map::{Beatmap, Mode, Settings},
    math::{between, logistic, pow},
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
    let mut board = Board::new(map, mods);
    let holds = board.notes.iter().filter(|note| note.held).count() as u32;
    let mut result = Difficulty {
        mods: *mods,
        settings: mods.apply(map.settings, Mode::Mania),
        convert: map.mode != Mode::Mania,
        stars: 0.0,
        max_combo: board.notes.iter().map(|note| 1 + ((note.end - note.time) / 100.0) as u32).sum(),
        keys: board.keys as u32,
        notes: board.notes.len() as u32 - holds,
        holds,
    };
    if let Some(first) = board.notes.first() {
        let rate = mods.rate_between(first.time, board.notes.iter().map(|note| note.end).fold(f64::MIN, f64::max));
        old_sort(&mut board.notes);
        result.stars = strain(&board, rate) * 0.019;
    }
    result
}

/// How hard it is to press all these keys, all in all.
fn strain(board: &Board, rate: f64) -> f64 {
    let (mut own_fade, mut fade) = (Fade::new(0.125), Fade::new(0.3));
    let mut stretches = Stretches::new();
    // The start and end of the last note of every column.
    let mut before: Vec<Option<(f64, f64)>> = vec![None; board.keys as usize];
    let mut own = vec![0.0; board.keys as usize];
    let (mut highest, mut all) = (0.0_f64, 1.0);
    for pair in board.notes.windows(2) {
        let (last_start, start, end) = (pair[0].time / rate, pair[1].time / rate, pair[1].end / rate);
        let delta = (pair[1].time - pair[0].time) / rate;
        if stretches.started() {
            stretches.go_to(start, |time| highest * own_fade.after(time - last_start) + all * fade.after(time - last_start));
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
        let column = pair[1].column as usize;
        let since = before[column].map_or(start, |(from, _)| start - from);
        own[column] = own[column] * own_fade.after(since) + 2.0 * held;
        highest = if delta <= 1.0 { highest.max(own[column]) } else { own[column] };
        let release = if crossed { logistic(closest, 30.0, 0.27, 1.0) } else { 0.0 };
        all = all * fade.after(delta) + (1.0 + release) * held;
        stretches.add(start, highest + all);
        before[column] = Some((start, end));
    }
    if stretches.started() { weigh_long(&stretches.finish()) } else { 0.0 }
}

/// Sorts by whole milliseconds. Notes at the same time end up in the order that the first .NET would leave them in.
fn old_sort(mut notes: &mut [Note]) {
    let time = |note: &Note| note.time.round_ties_even();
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
