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
    math::{between, cube, pow, pow_whole},
    mods::{Mod, Mods},
    score::{Hits, Score},
    skill::{Fade, Sections, weigh},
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
        let narrow = 1.0 - (settings.cs - 5.5).max(0.0) * 0.0625;
        let movement = Movement::new(&sky.catches, mods.rate_between(first, || map.end()), plate(settings.cs) * 0.5 * narrow);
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
    /// How far it would be to the middle.
    exact: f32,
}

/// How hard it is to move the plate from one catch to the next.
#[derive(Clone)]
struct Movement {
    rate: f64,
    scale: f32,
    fade: Fade,
    sections: Sections,
    /// The last steps. Only [`MEMORY`] of them matter, the others are thrown away now and then.
    steps: Vec<Step>,
    now: f64,
    last_time: f64,
    player: f32,
}

impl Movement {
    /// The player waits under the first catch.
    fn new(catches: &[Catch], rate: f64, half_plate: f32) -> Self {
        let scale = HALF_PLATE / half_plate;
        Self {
            rate,
            scale,
            fade: Fade::new(0.2),
            sections: Sections::new(750.0),
            steps: Vec::with_capacity(4 * MEMORY),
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
        self.steps.push(Step { time: delta.max(40.0), way: moved - self.player, exact: goal - self.player });
        self.player = if from.spare.is_none() { goal } else { moved };

        let time = to.time / self.rate;
        self.sections.go_to(time, |start| self.now * self.fade.after(start - self.last_time));
        self.last_time = time;
        self.now =
            self.now * self.fade.after(delta) + effort(&self.steps[self.steps.len().saturating_sub(MEMORY)..], from.spare, self.rate);
        self.sections.add(self.now);
    }

    /// Adds everything up.
    fn finish(self, base: Difficulty) -> Difficulty {
        Difficulty { stars: weigh(self.sections.finish(), 0.94).sqrt() * 4.59, ..base }
    }
}

/// How hard the last step is.
fn effort(steps: &[Step], spare: Option<f32>, rate: f64) -> f64 {
    let (here, before) = (steps[steps.len() - 1], &steps[..steps.len() - 1]);
    let time = here.time + 13.0 + 3.0 / rate;
    let way = here.way.abs();
    let mut effort = pow(f64::from(way), 1.3) / 510.0;
    if f64::from(way) > 0.1 {
        if let Some(last) = before.last().filter(|last| f64::from(last.way.abs()) > 0.1 && (last.way > 0.0) != (here.way > 0.0)) {
            let far = f64::from(way.min(50.0) / 50.0);
            let back = f64::from(last.way.abs().min(70.0) / 70.0).max(0.38);
            effort += 21.0 / (last.time + 16.0).sqrt() * far * back * (1.0 - cube(time / 1000.0)).max(0.0);
        }
        effort += 12.5 * f64::from(way.min(HALF_PLATE * 2.0)) / f64::from(HALF_PLATE * 6.0) / time.sqrt();
    }

    let speed = |step: &Step| (f64::from(step.way) / step.time).abs();
    let even = |last: &&Step| {
        let same_side = here.way > 0.0 && last.way > 0.0 || here.way < 0.0 && last.way < 0.0;
        same_side && (speed(&here) / speed(last) - 1.0).abs() <= 0.05
    };
    effort *= pow_whole(0.7, before.iter().rev().take_while(even).count() as u32);

    if let Some(left) = spare.filter(|left| *left <= 20.0) {
        effort *= 1.0 + 5.7 * f64::from((20.0 - left) / 20.0) * pow((here.time * rate).min(265.0) / 265.0, 1.5);
    }
    if let [.., second, last] = before {
        let there_and_back = here.exact == -last.exact && last.exact == -second.exact;
        if here.exact.abs() <= HALF_PLATE * 2.0 && there_and_back && here.time == last.time && last.time == second.time {
            return 0.0;
        }
    }
    effort / time
}

impl Difficulty {
    /// What a play is worth.
    pub fn performance(&self, score: &Score) -> Performance {
        let has = |one| self.mods.has(one);
        let hits = &score.hits;
        let misses = hits.miss.saturating_add(hits.large_tick_miss);
        let caught = u64::from(hits.great) + u64::from(hits.large_tick_hit);
        let base = 5.0 * (self.stars / 0.0049).max(1.0) - 4.0;
        let mut pp = pow(base, 2.0) / 100_000.0;
        let count = (caught + u64::from(misses)) as f64;
        let long = 0.95 + 0.3 * (count / 2500.0).min(1.0) + if count > 2500.0 { (count / 2500.0).log10() * 0.475 } else { 0.0 };
        pp *= long;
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
            pp *= 1.35 * long;
        }
        let all = caught + u64::from(hits.small_tick_hit);
        let total = all + u64::from(misses) + u64::from(hits.small_tick_miss);
        pp *= pow(if total == 0 { 0.0 } else { all as f64 / total as f64 }, 5.5);
        if has(Mod::NoFail) {
            pp *= (1.0 - 0.02 * f64::from(misses)).max(0.90);
        }
        Performance { pp }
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
