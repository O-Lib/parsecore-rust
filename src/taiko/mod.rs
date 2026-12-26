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

//! osu!taiko

mod notes;
mod pp;
mod steps;

pub use notes::{Drum, Note};
pub use pp::Performance;

use crate::{
    classic::{ClassicScore, Tally, old_stars},
    gradual,
    map::{Beatmap, Mode, Settings},
    math::{add_up, between, logistic, logistic_exp, pow, progress},
    mods::{Mod, Mods},
    score::{Hits, Score},
    skill::{Fade, Sections, count_near, sort_down, weigh},
};
use notes::Track;
use steps::Step;

/// What all skills are multiplied with.
const ALL: f64 = 0.084375;
/// How much rhythm counts.
const RHYTHM: f64 = 0.770 * ALL;
/// How much reading counts.
const READING: f64 = 0.100 * ALL;
/// How much colours count.
const COLOUR: f64 = 0.375 * ALL;
/// How much stamina counts.
const STAMINA: f64 = 0.445 * ALL;

/// How hard a map is in osu!taiko.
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
    /// The highest possible combo, that is the number of hits.
    pub max_combo: u32,
    /// Stars for changing rhythms.
    pub rhythm: f64,
    /// Stars for fast scrolling.
    pub reading: f64,
    /// Stars for changing colours.
    pub colour: f64,
    /// Stars for fast hits.
    pub stamina: f64,
    /// How much of the stamina comes from hits of one colour, from 0 to 1.
    pub mono_stamina: f64,
    /// How even the difficulty is, from 0 to 1.
    pub consistency: f64,
    /// About how many hits need a lot of stamina.
    pub hard_stamina_notes: f64,
}

/// Works out how hard a map is.
pub(crate) fn difficulty(map: &Beatmap, mods: &Mods) -> Difficulty {
    let mut course = Course::new(map, mods);
    for step in &course.steps {
        course.skills.add(step);
    }
    course.skills.finish(course.base, &course.notes)
}

/// A map while it is rated.
pub(crate) struct Course {
    /// What is known without looking at the notes.
    base: Difficulty,
    notes: Vec<Note>,
    steps: Vec<Step>,
    skills: Skills,
}

/// So many moments are added up at once. A processor is much faster if it can do the same step for many side by side.
const AT_ONCE: usize = 32;

/// All skills while they go through the map.
#[derive(Clone)]
struct Skills {
    convert: bool,
    slow: Fade,
    fast: Fade,
    rhythm: Skill,
    reading: Skill,
    colour: Skill,
    stamina: Skill,
    /// Stamina again, but only for hits of one colour.
    one_colour: Sections,
    single: f64,
    seen: f64,
    last_time: f64,
}

/// One skill while it goes through the map.
#[derive(Clone)]
struct Skill {
    now: f64,
    sections: Sections,
    all: Vec<f64>,
}

impl Course {
    /// The map before its first step.
    pub fn new(map: &Beatmap, mods: &Mods) -> Self {
        let track = Track::new(map, mods);
        let settings = mods.apply(map.settings, Mode::Taiko);
        let convert = map.mode != Mode::Taiko;
        let base = Difficulty {
            mods: *mods,
            settings,
            convert,
            stars: 0.0,
            max_combo: 0,
            rhythm: 0.0,
            reading: 0.0,
            colour: 0.0,
            stamina: 0.0,
            mono_stamina: 0.0,
            consistency: 0.0,
            hard_stamina_notes: 0.0,
        };
        let first = track.notes.first().map_or(0.0, |first| first.time);
        let rate = mods.rate_between(first, || track.notes.iter().map(Note::end).fold(f64::MIN, f64::max));
        let steps = steps::steps(&track, map, settings.slider_speed, rate, 2.0 * great_window(settings.od) / rate);
        let new = || Skill { now: 0.0, sections: Sections::new(400.0), all: Vec::with_capacity(steps.len()) };
        let skills = Skills {
            convert,
            slow: Fade::new(0.4),
            fast: Fade::new(0.8),
            rhythm: new(),
            reading: new(),
            colour: new(),
            stamina: new(),
            one_colour: Sections::new(400.0),
            single: 0.0,
            seen: 0.0,
            last_time: 0.0,
        };
        Self { base, notes: track.notes, steps, skills }
    }
}

impl gradual::Course for Course {
    fn objects(&self) -> usize {
        self.notes.len()
    }

    fn object_end(&self, object: usize) -> f64 {
        self.notes[object].end()
    }

    fn steps(&self) -> usize {
        self.steps.len()
    }

    fn step_time(&self, step: usize) -> f64 {
        self.notes[step + 2].time
    }

    fn step_end(&self, step: usize) -> f64 {
        self.notes[step + 2].end()
    }

    fn add(&mut self, step: usize) {
        self.skills.add(&self.steps[step]);
    }

    fn now(&self) -> Vec<(gradual::Skill, f64)> {
        let Skills { rhythm, reading, colour, stamina, .. } = &self.skills;
        vec![
            (gradual::Skill::Rhythm, rhythm.now),
            (gradual::Skill::Reading, reading.now),
            (gradual::Skill::Colour, colour.now),
            (gradual::Skill::Stamina, stamina.now),
        ]
    }

    fn difficulty(&self, objects: usize) -> crate::Difficulty {
        crate::Difficulty::Taiko(self.skills.clone().finish(self.base, &self.notes[..objects]))
    }
}

impl Skills {
    /// Rates a step.
    fn add(&mut self, step: &Step) {
        let Self { slow, fast, rhythm, reading, colour, stamina, last_time, .. } = self;
        for skill in [&mut *rhythm, &mut *reading, &mut *stamina] {
            skill.sections.go_to(step.time, |time| skill.now * slow.after(time - *last_time));
        }
        colour.sections.go_to(step.time, |time| colour.now * fast.after(time - *last_time));
        self.one_colour.go_to(step.time, |_| 0.0);
        *last_time = step.time;

        let left = slow.after(step.delta);
        rhythm.add(left, step.rhythm);
        let mut read = 0.0;
        if step.hit {
            self.seen = self.seen * (logistic(step.in_streak, 4.0, -1.0 / 25.0, 0.5) + 0.5) * 0.4 + step.reading;
            read = self.seen;
        }
        reading.add(left, read);
        colour.add(fast.after(step.delta), step.colour * 0.12);
        self.single = self.single * left + step.stamina * 1.1;
        self.one_colour.add(logistic_exp(-(step.in_streak - 10.0) / 2.0, self.single));
        let long = if self.convert { 1.0 } else { 1.0 + 0.5 * progress(step.in_streak, 5.0, 20.0) };
        stamina.add(left, step.stamina * 1.1 * long);
    }

    /// Adds everything up, as if the map had only these notes.
    fn finish(self, mut result: Difficulty, notes: &[Note]) -> Difficulty {
        result.max_combo = notes.iter().filter(|note| note.is_hit()).count() as u32;
        if notes.is_empty() {
            return result;
        }
        let skills = [self.rhythm, self.reading, self.colour, self.stamina].map(|skill| (skill.sections.finish(), skill.all));
        let values = [0, 1, 2, 3].map(|i| weigh(skills[i].0.clone(), 0.9));
        let by = [values[0] * RHYTHM, values[1] * READING, values[2] * COLOUR, values[3] * STAMINA];
        let ratio = weigh(self.one_colour.finish(), 0.9) * STAMINA / by[3];
        result.mono_stamina = if by[3] == 0.0 { 1.0 } else { ratio * ratio * ratio * ratio * ratio };
        let top = values[3] * (1.0 - 0.9);
        result.hard_stamina_notes = if top == 0.0 { skills[3].1.len() as f64 } else { count_near(&skills[3].1, top) };

        let pattern = pow(by[3] * by[2], 0.10);
        let long = 1.0 + 0.15 * progress(result.hard_stamina_notes, 1000.0, 1555.0);
        let relax = result.mods.has(Mod::Relax);
        let less = if result.convert || relax { 1.5 } else { 1.0 };
        let together = |[rhythm, reading, colour, stamina]: [&[f64]; 4]| -> Vec<f64> {
            let mut peaks = Vec::with_capacity(colour.len());
            for start in (0..colour.len()).step_by(AT_ONCE) {
                let mut sums = [0.0; AT_ONCE];
                let sums = &mut sums[..AT_ONCE.min(colour.len() - start)];
                for (sum, i) in sums.iter_mut().zip(start..) {
                    let colour = if relax { 0.0 } else { colour[i] * COLOUR };
                    *sum = pow(colour, 1.5) + pow(stamina[i] * STAMINA * long / less, 1.5);
                }
                for sum in &mut *sums {
                    *sum = pow(*sum, 1.0 / 1.5);
                }
                for (sum, i) in sums.iter_mut().zip(start..) {
                    *sum = pow(*sum, 2.0) + pow(rhythm[i] * RHYTHM * pattern, 2.0) + pow(reading[i] * READING, 2.0);
                }
                peaks.extend(sums.iter().map(|sum| pow(*sum, 0.5)).filter(|peak| *peak > 0.0));
            }
            peaks
        };
        let peaks = weigh(together([0, 1, 2, 3].map(|i| &skills[i].0[..])), 0.9);
        let consistency = consistency(peaks, &together([0, 1, 2, 3].map(|i| &skills[i].1[..])));
        result.stars = 10.43 * (peaks * 1.4 / 8.0 + 1.0).ln();
        result.consistency = consistency;
        let sum = by[0] + by[1] + by[2] + by[3];
        let per_skill = if sum > 0.0 { result.stars / sum } else { 0.0 };
        [result.rhythm, result.reading, result.colour, result.stamina] = by.map(|skill| skill * per_skill);
        result
    }
}

impl Skill {
    /// Adds the strain of a note, after `left` is what remained of the strain before.
    fn add(&mut self, left: f64, value: f64) {
        self.now = self.now * left + value;
        self.sections.add(self.now);
        self.all.push(self.now);
    }
}

/// The average note compared to the hardest ones.
fn consistency(peaks: f64, notes: &[f64]) -> f64 {
    if peaks == 0.0 || notes.is_empty() {
        return 0.0;
    }
    let mut hardest = notes.to_vec();
    let few = 1 + notes.len() / 20;
    if few < notes.len() {
        // Only the hardest ones have to be in order.
        hardest.select_nth_unstable_by(few, |a, b| b.total_cmp(a));
        hardest.truncate(few);
    }
    sort_down(&mut hardest);
    let top = add_up(hardest.iter().copied()) / hardest.len() as f64;
    add_up(notes.iter().copied()) / (top * notes.len() as f64)
}

/// How far off a perfect hit may be, in milliseconds.
fn great_window(od: f32) -> f64 {
    windows(od)[0]
}

/// The hit windows of 300, 100 and a miss in milliseconds.
pub(crate) fn windows(od: f32) -> [f64; 3] {
    [(50.0, 35.0, 20.0), (120.0, 80.0, 50.0), (135.0, 95.0, 70.0)].map(|range| between(f64::from(od), range).floor() - 0.5)
}

/// The notes as they are played, with mods.
pub(crate) fn notes(map: &Beatmap, mods: &Mods) -> Vec<Note> {
    Track::new(map, mods).notes
}

impl Difficulty {
    /// What a play is worth.
    pub fn performance(&self, score: &Score) -> Performance {
        pp::performance(self, score)
    }

    /// The hits of a perfect play.
    pub fn perfect_hits(&self) -> Hits {
        Hits { great: self.max_combo, ..Hits::default() }
    }
}

/// The points of a perfect play before lazer.
pub(crate) fn classic(map: &Beatmap, mods: &Mods) -> ClassicScore {
    let track = Track::new(map, mods);
    let factor = old_stars(map, &Settings { cs: 2.0, ..map.settings }) + 1;
    let mut tally = Tally::default();
    let kiai = |time: f64, points: i64| {
        if track.effect_at(time).kiai { (points as f32 * 1.2) as i64 } else { points }
    };
    for (i, note) in track.notes.iter().enumerate() {
        let twice = if note.strong { 2 } else { 1 };
        let with_combo = |time: f64, combo: u32| kiai(time, 300 + 300 / 35 * 2 * factor * i64::from(combo.min(100) / 10)) - 300;
        match note.drum {
            Drum::Centre | Drum::Rim => {
                tally.score.combo += with_combo(note.time, tally.score.max_combo) * twice;
                tally.plain(300 * twice, true);
            }
            Drum::Swell(length) => {
                let half_spins = ((length / 1000.0 * 7.5) as i32 as f32 * 1.65).max(1.0) as i32;
                let half_spins = ((half_spins as f32 * 1.5) as i32).max(1);
                tally.bonus(300 * (i64::from(half_spins) + 1), 0);
                tally.score.combo += with_combo(note.time + length, tally.score.max_combo) * 2;
                tally.bonus(300 * 2, 50);
            }
            Drum::Roll(length) => {
                let delay = roll_delay(map, note.time);
                let next = track.notes.get(i + 1).map(|next| match next.drum {
                    Drum::Roll(_) => next.time - roll_delay(map, next.time),
                    _ => next.time,
                });
                let pause = delay.trunc();
                let mut end = note.time + length;
                if next.is_none_or(|next| next - (end + pause) > pause) {
                    end += pause;
                }
                let mut time = note.time;
                while time < end {
                    let points = kiai(note.time, 300);
                    tally.bonus(if note.strong { (points + points / 5) * 2 } else { points }, 10);
                    time += delay;
                }
            }
        }
    }
    tally.finish()
}

/// The shortest time between two hits of a drum roll that both count.
fn roll_delay(map: &Beatmap, time: f64) -> f64 {
    let thirds = map.format >= 8 && [3.0, 6.0, 1.5].contains(&map.settings.tick_rate);
    let mut delay = map.timing.beat_at(time).length / if thirds { 6.0 } else { 8.0 };
    while delay < 60.0 {
        delay *= 2.0;
    }
    while delay > 120.0 {
        delay /= 2.0;
    }
    delay
}
