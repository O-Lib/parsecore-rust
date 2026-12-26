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

//! osu!catch

mod notes;

use crate::{
    classic::{ClassicScore, Tally, old_stars},
    gradual::{self, Skill},
    map::{Beatmap, Mode, Settings},
    math::{between, blend, cube, pow, pow_whole},
    mods::{Mod, Mods},
    score::{Hits, Score},
    skill::{Fade, Harmonic, Sections},
};
pub use notes::Catch;
use notes::{Sky, What, plate};

/// Half a plate is this wide after everything was scaled to it.
const HALF_PLATE: f32 = 41.0;
/// How many steps in a row are looked at, the current one included.
const MEMORY: usize = 11;

/// How hard a map is in osu!catch.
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
    /// The highest possible combo, that is all fruits and droplets.
    pub max_combo: u32,
    /// The number of fruits.
    pub fruits: u32,
    /// The number of droplets.
    pub droplets: u32,
    /// The number of tiny droplets.
    pub tiny_droplets: u32,
    /// The number of bananas.
    pub bananas: u32,
}

/// What a play is worth in osu!catch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Performance {
    /// All of it.
    pub pp: f64,
}

/// Everything that has to be caught, with mods.
pub(crate) fn notes(map: &Beatmap, mods: &Mods) -> Vec<Catch> {
    Sky::new(map, mods, mods.apply(map.settings, Mode::Catch).cs).catches
}

/// Works out how hard a map is.
pub(crate) fn difficulty(map: &Beatmap, mods: &Mods) -> Difficulty {
    let mut course = Course::new(map, mods);
    for pair in course.sky.catches.windows(2) {
        course.movement.add(&pair[0], &pair[1]);
    }
    course.movement.finish(count(course.base, &course.sky.all))
}

/// Counts what falls.
fn count(base: Difficulty, all: &[What]) -> Difficulty {
    let count = |what| all.iter().filter(|one| **one == what).count() as u32;
    let (fruits, droplets) = (count(What::Fruit), count(What::Droplet));
    let (tiny_droplets, bananas) = (count(What::TinyDroplet), count(What::Banana));
    Difficulty { max_combo: fruits + droplets, fruits, droplets, tiny_droplets, bananas, ..base }
}

/// A map while it is rated.
pub(crate) struct Course {
    /// What is known without looking at the notes.
    base: Difficulty,
    sky: Sky,
    movement: Movement,
}

impl Course {
    /// The map before its first step.
    pub fn new(map: &Beatmap, mods: &Mods) -> Self {
        let settings = mods.apply(map.settings, Mode::Catch);
        let base = Difficulty {
            mods: *mods,
            settings,
            convert: map.mode != Mode::Catch,
            stars: 0.0,
            max_combo: 0,
            fruits: 0,
            droplets: 0,
            tiny_droplets: 0,
            bananas: 0,
        };
        let sky = Sky::new(map, mods, settings.cs);
        let first = map.objects.first().map_or(0.0, |first| first.time);
        let narrow = 1.0 - (settings.cs - 6.0).max(0.0) * 0.0625;
        let movement = Movement::new(&sky.catches, mods.rate_between(first, || map.end()), settings.cs, plate(settings.cs) * 0.5 * narrow);
        Self { base, sky, movement }
    }
}

impl gradual::Course for Course {
    fn objects(&self) -> usize {
        self.sky.objects.len()
    }

    fn object_end(&self, object: usize) -> f64 {
        self.sky.objects[object].0
    }

    fn steps(&self) -> usize {
        self.sky.catches.len().saturating_sub(1)
    }

    fn step_time(&self, step: usize) -> f64 {
        self.sky.catches[step + 1].time
    }

    fn step_end(&self, step: usize) -> f64 {
        self.step_time(step)
    }

    fn add(&mut self, step: usize) {
        self.movement.add(&self.sky.catches[step], &self.sky.catches[step + 1]);
    }

    fn now(&self) -> Vec<(Skill, f64)> {
        vec![(Skill::Movement, self.movement.now)]
    }

    fn difficulty(&self, objects: usize) -> crate::Difficulty {
        let fallen = objects.checked_sub(1).map_or(0, |last| self.sky.objects[last].1);
        crate::Difficulty::Catch(self.movement.clone().finish(count(self.base, &self.sky.all[..fallen])))
    }
}

/// One way from a catch to the next.
#[derive(Clone, Copy)]
struct Step {
    /// At least 40 milliseconds.
    time: f64,
    /// How far the plate has to go if it moves as little as possible.
    way: f32,
    /// How far apart the two catches are.
    apart: f32,
    /// How late the player could have been for this one. Nothing if it took a hyper dash.
    spare: Option<f32>,
    /// Whether the plate turned around for it.
    turned: bool,
}

impl Step {
    /// Which way the plate goes: 1 to the right, -1 to the left, 0 if it can stay.
    fn side(&self) -> i8 {
        i8::from(self.way > 0.0) - i8::from(self.way < 0.0)
    }

    /// How fast the plate has to be.
    fn speed(&self) -> f64 {
        (f64::from(self.way) / self.time).abs()
    }
}

/// Everything that is caught until the plate has to turn around.
#[derive(Clone, Copy)]
struct Run {
    side: i8,
    way: f32,
    time: f64,
}

impl Run {
    /// How long it takes, but at least 40 milliseconds.
    fn time(&self) -> f64 {
        self.time.max(40.0)
    }

    /// How fast the plate has to be.
    fn speed(&self) -> f64 {
        (f64::from(self.way) / self.time()).abs()
    }
}

/// How hard it is to move the plate from one catch to the next.
#[derive(Clone)]
struct Movement {
    rate: f64,
    scale: f32,
    /// How much a catch at the last moment is worth.
    edge: f64,
    fade: Fade,
    sections: Sections,
    /// The last steps. Only [`MEMORY`] of them matter, the others are thrown away now and then.
    steps: Vec<Step>,
    /// The last runs, the current one included. They are thrown away like the steps.
    runs: Vec<Run>,
    now: f64,
    last_time: f64,
    player: f32,
}

impl Movement {
    /// The player waits under the first catch.
    fn new(catches: &[Catch], rate: f64, cs: f32, half_plate: f32) -> Self {
        let scale = HALF_PLATE / half_plate;
        Self {
            rate,
            scale,
            edge: 2.9 + 0.1 * pow(f64::from(cs), 0.8),
            fade: Fade::new(0.05),
            sections: Sections::new(750.0),
            steps: Vec::with_capacity(4 * MEMORY),
            runs: Vec::with_capacity(4 * MEMORY),
            now: 0.0,
            last_time: 0.0,
            player: catches.first().map_or(0.0, |first| first.x * scale),
        }
    }

    /// Moves to the next catch.
    fn add(&mut self, from: &Catch, to: &Catch) {
        let delta = (to.time - from.time) / self.rate;
        let goal = to.x * self.scale;
        let reach = HALF_PLATE - 16.0;
        let moved = self.player.max(goal - reach).min(goal + reach);
        if self.steps.len() == 4 * MEMORY {
            self.steps.drain(..=3 * MEMORY);
        }
        let (way, apart) = (moved - self.player, goal - from.x * self.scale);
        let mut step = Step { time: delta.max(40.0), way, apart, spare: from.spare, turned: false };
        match self.runs.last_mut() {
            Some(run) if step.side() == 0 || step.side() == run.side => {
                run.way += way;
                run.time += delta;
            }
            _ => {
                if self.runs.len() == 4 * MEMORY {
                    self.runs.drain(..=3 * MEMORY);
                }
                self.runs.push(Run { side: step.side(), way, time: delta });
                step.turned = true;
            }
        }
        self.steps.push(step);
        self.player = if from.spare.is_none() { goal } else { moved };

        let time = to.time / self.rate;
        self.sections.go_to(time, |start| self.now * self.fade.after(start - self.last_time));
        self.last_time = time;
        let steps = &self.steps[self.steps.len().saturating_sub(MEMORY)..];
        self.now = self.now * self.fade.after(delta) + effort(steps, &self.runs, self.edge, self.rate);
        self.sections.add(self.now);
    }

    /// Adds everything up.
    fn finish(self, base: Difficulty) -> Difficulty {
        /// Peaks before this one count less, because the start of a map is easy to learn.
        const WARM: f64 = 40.0;
        let mut peaks = self.sections.finish();
        for (i, peak) in peaks.iter_mut().enumerate().take(WARM as usize) {
            *peak *= blend(0.5, 1.0, pow(i as f64 / WARM, 0.5));
        }
        Difficulty { stars: Harmonic::new(peaks.len(), 0.7).sum(peaks, 15.0).0.sqrt() * 5.94, ..base }
    }
}

/// How hard the last step is.
fn effort(steps: &[Step], runs: &[Run], edge: f64, rate: f64) -> f64 {
    let (here, before) = (steps[steps.len() - 1], &steps[..steps.len() - 1]);
    let time = here.time + 16.0 / rate;
    let way = here.way.abs();
    let mut effort = pow(f64::from(way), 1.3) / 510.0;
    if f64::from(way) > 0.1 {
        if let Some(last) = before.last().filter(|last| f64::from(last.way.abs()) > 0.1 && last.side() != here.side()) {
            let far = f64::from(way.min(50.0) / 50.0);
            let back = f64::from(last.way.abs().min(70.0) / 70.0).max(0.38);
            effort += 21.0 / (last.time + 16.0 / rate).sqrt() * far * back * (1.0 - cube(time / 1000.0)).max(0.0);
        }
        effort += 12.5 * f64::from(way.min(HALF_PLATE * 2.0)) / f64::from(HALF_PLATE * 6.0) / time.sqrt();
    }
    let last = before.last();
    if last.is_some() && here.turned {
        effort *= pow(if here.spare.is_none() { 0.95 } else { 0.93 }, sameness(&runs[..runs.len() - 1]));
    }

    // Many catches on one line are nothing but holding a key.
    let even = |last: &&Step| here.side() != 0 && here.side() == last.side() && (here.speed() / last.speed() - 1.0).abs() <= 0.05;
    effort *= pow_whole(0.5, before.iter().rev().take_while(even).count() as u32);

    if let Some(left) = here.spare.filter(|left| *left <= 30.0) {
        let mut edge = edge;
        if let Some(last) = last {
            // This is harder right after a hyper dash and easier in the middle of a stream.
            if last.spare.is_none() {
                edge *= 1.3;
            }
            if here.side() == last.side() {
                edge *= 0.75;
            }
        }
        effort *= 1.0 + edge * f64::from(30.0 - left) / 30.0;
    }
    if let [.., second, last] = before {
        // On a slider that only shakes, the plate can stay where it is.
        let back = |a: &Step, b: &Step| (a.apart + b.apart).abs() <= 1e-3 && (a.time - b.time).abs() <= 1e-7;
        if here.apart.abs() <= HALF_PLATE * 2.0 && back(&here, last) && back(last, second) {
            return 0.0;
        }
    }
    effort / time
}

/// How much the last run is like the eight before it. The same distances over and over are easy to get used to.
fn sameness(runs: &[Run]) -> f64 {
    let Some((last, before)) = runs.split_last() else { return 0.0 };
    let mut same = 0.0;
    for (back, run) in before.iter().rev().take(8).enumerate().filter(|(_, run)| run.way != 0.0) {
        let differs = ((last.speed() / run.speed() - 1.0).abs() - 0.05).max(0.0);
        if differs <= 0.15 {
            let off_beat = 5.0 * (last.time() / run.time() - 1.0).abs().clamp(0.0, 0.1);
            same += (1.0 - differs / 0.15) * (1.0 - off_beat) * pow_whole(0.9, back as u32);
        }
    }
    same
}

impl Difficulty {
    /// What a play is worth.
    pub fn performance(&self, score: &Score) -> Performance {
        let has = |one| self.mods.has(one);
        let hits = &score.hits;
        let misses = hits.miss.saturating_add(hits.large_tick_miss);
        let caught = u64::from(hits.great) + u64::from(hits.large_tick_hit);
        let base = 5.0 * (self.stars / 0.0049).max(1.0) - 4.0;
        let mut pp = pow(base, 2.1) / 210_000.0;
        pp *= pow_whole(0.97, misses);
        if self.max_combo > 0 {
            let combo = f64::from(score.combo.min(self.max_combo));
            pp *= (pow(combo, 0.35) / pow(f64::from(self.max_combo), 0.35)).min(1.0);
        }
        let visible = between(f64::from(self.settings.ar), (1800.0, 1200.0, 450.0)) / self.mods.rate();
        let ar = if visible > 1200.0 { -(visible - 1800.0) / 120.0 } else { -(visible - 1200.0) / 150.0 + 5.0 };
        let mut fast = 1.0;
        if ar > 9.0 {
            fast += 0.1 * (ar - 9.0);
        }
        if ar > 10.0 {
            fast += 0.1 * (ar - 10.0);
        } else if ar < 8.0 {
            fast += 0.025 * (8.0 - ar);
        }
        pp *= fast;
        if has(Mod::Hidden) {
            pp *= if ar <= 10.0 { 1.05 + 0.075 * (10.0 - ar) } else { 1.01 + 0.04 * (11.0 - ar.min(11.0)) };
        }
        if has(Mod::Flashlight) {
            let count = (caught + u64::from(misses)) as f64;
            let long = if count > 2500.0 { (count / 2500.0).log10() * 0.475 } else { 0.0 };
            pp *= 1.35 * (0.95 + 0.3 * (count / 2500.0).min(1.0) + long);
        }
        let all = caught + u64::from(hits.small_tick_hit);
        let total = all + u64::from(misses) + u64::from(hits.small_tick_miss);
        pp *= pow(if total == 0 { 0.0 } else { all as f64 / total as f64 }, 5.5);
        if has(Mod::NoFail) {
            pp *= (1.0 - 0.02 * f64::from(misses)).max(0.90);
        }
        Performance { pp: pp * 1.01 }
    }

    /// The hits of a perfect play.
    pub fn perfect_hits(&self) -> Hits {
        Hits { great: self.fruits, large_tick_hit: self.droplets, small_tick_hit: self.tiny_droplets, ..Hits::default() }
    }
}

/// The points of a perfect play before lazer.
pub(crate) fn classic(map: &Beatmap, mods: &Mods) -> ClassicScore {
    let factor = old_stars(map, &map.settings);
    let mut tally = Tally::default();
    for what in &Sky::new(map, mods, map.settings.cs).all {
        match what {
            What::Fruit => {
                tally.score.combo += i64::from(tally.score.max_combo.saturating_sub(1)) * (300 / 25 * factor);
                tally.plain(300, true);
            }
            What::Droplet => tally.plain(100, true),
            What::TinyDroplet => tally.plain(10, false),
            What::Banana => tally.bonus(1100, 200),
        }
    }
    tally.finish()
}
