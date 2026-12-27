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

//! osu!

mod aim;
mod notes;
mod pp;
mod reading;
mod speed;
mod steps;

pub use notes::{Drag, Note, Shape};
pub use pp::Performance;

use crate::{
    classic::{ClassicScore, Tally, old_stars},
    gradual::{self, Skill},
    map::{Beatmap, Settings},
    math::{between, cube, norm, pow, within},
    mods::{Mod, Mods},
    score::{Hits, Score},
    skill::Harmonic,
};
use notes::{Field, PREEMPT};
pub(crate) use notes::{circle_scale, slowed_beat};
use steps::Steps;

/// How hard a map is in osu!.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difficulty {
    /// The mods that this was worked out with.
    pub mods: Mods,
    /// The settings of the map with these mods.
    pub settings: Settings,
    /// The star rating.
    pub stars: f64,
    /// The highest possible combo.
    pub max_combo: u32,
    /// How many circles there are.
    pub circles: u32,
    /// How many sliders there are.
    pub sliders: u32,
    /// How many spinners there are.
    pub spinners: u32,
    /// Slider ticks and repeats.
    pub ticks: u32,
    /// Stars for getting to the notes.
    pub aim: f64,
    /// Stars for tapping.
    pub speed: f64,
    /// Stars for seeing what comes next.
    pub reading: f64,
    /// Stars for playing in the dark, only with Flashlight.
    pub flashlight: Option<f64>,
    /// How much of the aim is left without sliders, from 0 to 1.
    pub slider_factor: f64,
    /// About how many sliders are hard to aim.
    pub hard_aim_sliders: f64,
    /// About how many notes are hard to aim.
    pub hard_aim_notes: f64,
    /// About how many notes are hard to tap.
    pub hard_speed_notes: f64,
    /// About how many notes are hard to read.
    pub hard_reading_notes: f64,
    /// About how many notes matter for tapping.
    pub speed_notes: f64,
    /// Sliders for every other note that is among the hardest to aim.
    pub aim_top_slider_factor: f64,
    /// Sliders for every other note that is among the hardest to tap.
    pub speed_top_slider_factor: f64,
    /// Points for ticks and spins for every object, before lazer.
    pub points_per_object: f64,
    /// What points for combo were multiplied with before lazer.
    pub classic_factor: f64,
    /// All points for combo before lazer.
    pub classic_combo_points: f64,
}

/// Works out how hard a map is.
pub(crate) fn difficulty(map: &Beatmap, mods: &Mods) -> Difficulty {
    let mut course = Course::new(map, mods);
    for step in 0..course.steps.count {
        course.add(step);
    }
    let Course { base, field, factor, harmonic, skills, steps } = course;
    drop(steps);
    skills.finish(base, &field, field.notes.len(), factor, &harmonic)
}

/// A map while it is rated.
pub(crate) struct Course {
    /// What is known without looking at the notes.
    base: Difficulty,
    field: Field,
    steps: Steps,
    harmonic: Harmonic,
    /// What points for combo were multiplied with before lazer.
    factor: i64,
    skills: Skills,
}

/// All skills while they go through the map.
#[derive(Clone)]
struct Skills {
    aim: aim::Aim,
    speed: speed::Speed,
    reading: reading::Reading,
    flashlight: Option<reading::Flashlight>,
}

impl Course {
    /// The map before its first step.
    pub fn new(map: &Beatmap, mods: &Mods) -> Self {
        let field = Field::new(map, mods);
        let settings = mods.apply(map.settings, crate::Mode::Osu);
        let base = Difficulty {
            mods: *mods,
            settings,
            stars: 0.0,
            max_combo: 0,
            circles: 0,
            sliders: 0,
            spinners: 0,
            ticks: 0,
            aim: 0.0,
            speed: 0.0,
            reading: 0.0,
            flashlight: mods.has(Mod::Flashlight).then_some(0.0),
            slider_factor: 1.0,
            hard_aim_sliders: 0.0,
            hard_aim_notes: 0.0,
            hard_speed_notes: 0.0,
            hard_reading_notes: 0.0,
            speed_notes: 0.0,
            aim_top_slider_factor: 0.0,
            speed_top_slider_factor: 0.0,
            points_per_object: 0.0,
            classic_factor: 0.0,
            classic_combo_points: 0.0,
        };
        let rate = mods.rate_between(map.objects.first().map_or(0.0, |first| first.time), || map.end());
        let steps = Steps::new(&field, map, rate, settings.od);
        let skills = Skills {
            aim: aim::Aim::new(mods, &steps),
            speed: speed::Speed::new(mods, &steps),
            reading: reading::Reading::new(mods, &steps),
            flashlight: mods.has(Mod::Flashlight).then(|| reading::Flashlight::new(mods, &steps)),
        };
        Self { base, field, harmonic: Harmonic::new(steps.count, 0.9), steps, factor: old_stars(map, &map.settings), skills }
    }

    /// Rates a step.
    fn add(&mut self, step: usize) {
        let place = self.steps.go_to(step, &self.field.notes);
        self.skills.add(&self.steps, place);
    }
}

impl Skills {
    /// Rates the step at this place of the steps in reach.
    fn add(&mut self, steps: &Steps, i: usize) {
        self.aim.add(steps, i);
        self.speed.add(steps, i);
        self.reading.add(steps, i);
        if let Some(flashlight) = &mut self.flashlight {
            flashlight.add(steps, i);
        }
    }

    /// Adds everything up, as if the map had only this many notes.
    fn finish(self, mut result: Difficulty, field: &Field, count: usize, factor: i64, harmonic: &Harmonic) -> Difficulty {
        let notes = &field.notes[..count];
        if notes.is_empty() {
            return result;
        }
        for note in notes {
            match &note.shape {
                Shape::Circle => result.circles += 1,
                Shape::Slider(drag) => {
                    result.sliders += 1;
                    result.ticks += drag.ticks + drag.repeats;
                }
                Shape::Spinner => result.spinners += 1,
            }
        }
        result.max_combo = result.circles + 2 * result.sliders + result.ticks + result.spinners;

        let (aim, heads) = self.aim.finish();
        let speed = self.speed.finish(harmonic);
        let (reading, hard_reading_notes) = self.reading.finish(harmonic);
        let per_other = |sliders: f64, all: f64| sliders / (all - sliders).max(1.0);
        // Long maps are harder to aim through.
        let long = notes.len() as f64 / 2000.0;
        let longer = 0.975 + 0.18 * long.min(1.0) + if long > 1.0 { long.log10() * 0.2 } else { 0.0 };
        let aim_stars = |value: f64| pow(value * longer, 0.64) * 0.02105;
        let stars = |value: f64| value.sqrt() * 0.0675;

        result.aim = aim_stars(aim.value);
        result.speed = stars(speed.value);
        result.reading = stars(reading);
        // The game counts the notes of the whole map here, even in the middle of a play.
        result.flashlight = self.flashlight.map(|flashlight| stars(flashlight.finish(field.notes.len())));
        result.slider_factor = if aim.value > 0.0 { aim_stars(heads.value) / result.aim } else { 1.0 };
        result.hard_aim_sliders = aim.hard_sliders;
        result.hard_aim_notes = aim.hard_notes;
        result.hard_speed_notes = speed.hard_notes;
        result.hard_reading_notes = hard_reading_notes;
        result.speed_notes = speed.relevant_notes;
        result.aim_top_slider_factor = per_other(heads.top_sliders, heads.hard_notes);
        result.speed_top_slider_factor = per_other(speed.top_sliders, speed.hard_notes);

        let dark = result.flashlight.map_or(0.0, |stars| 25.0 * (stars * stars));
        let all = [4.0 * cube(result.aim), harmonic_pp(result.speed), together(harmonic_pp(result.reading), dark)];
        result.stars = (norm(1.1, &all) * 1.12).cbrt() * 0.975;

        result.points_per_object = points_per_object(notes);
        result.classic_factor = factor as f64;
        result.classic_combo_points = count_points(notes, factor).combo as f64;
        result
    }
}

impl gradual::Course for Course {
    fn objects(&self) -> usize {
        self.field.notes.len()
    }

    fn object_end(&self, object: usize) -> f64 {
        self.field.notes[object].end
    }

    fn steps(&self) -> usize {
        self.steps.count
    }

    fn step_time(&self, step: usize) -> f64 {
        self.field.notes[self.steps.note(step)].time
    }

    fn step_end(&self, step: usize) -> f64 {
        self.field.notes[self.steps.note(step)].end
    }

    fn add(&mut self, step: usize) {
        self.add(step);
        self.skills.aim.settle();
    }

    fn now(&self) -> Vec<(Skill, f64)> {
        let Skills { aim, speed, reading, flashlight } = &self.skills;
        let mut now = vec![
            (Skill::Aim, aim.with_sliders.now),
            (Skill::AimWithoutSliders, aim.heads_only.now),
            (Skill::Speed, speed.last()),
            (Skill::Reading, reading.now),
        ];
        now.extend(flashlight.as_ref().map(|flashlight| (Skill::Flashlight, flashlight.now)));
        now
    }

    fn difficulty(&self, objects: usize) -> crate::Difficulty {
        crate::Difficulty::Osu(self.skills.clone().finish(self.base, &self.field, objects, self.factor, &self.harmonic))
    }
}

impl Difficulty {
    /// What a play is worth.
    pub fn performance(&self, score: &Score) -> Performance {
        pp::performance(self, score)
    }

    /// The hits of a perfect play.
    pub fn perfect_hits(&self) -> Hits {
        Hits {
            great: self.circles + self.sliders + self.spinners,
            large_tick_hit: self.ticks,
            slider_tail_hit: self.sliders,
            ..Hits::default()
        }
    }
}

/// The hit windows of 300, 100 and 50 in milliseconds.
pub(crate) fn windows(od: f32) -> [f64; 3] {
    [(80.0, 50.0, 20.0), (140.0, 100.0, 60.0), (200.0, 150.0, 100.0)].map(|range| between(f64::from(od), range).floor() - 0.5)
}

/// What a skill is worth that was added up with [`Harmonic`].
fn harmonic_pp(stars: f64) -> f64 {
    4.0 * cube(stars)
}

/// Reading and flashlight overlap, so the smaller one counts less.
fn together(reading: f64, flashlight: f64) -> f64 {
    if reading <= 0.0 {
        flashlight
    } else if flashlight <= 0.0 {
        reading
    } else {
        norm(1.1, &[reading, flashlight * within(flashlight / reading, 0.25, 1.0)])
    }
}

/// How many full spins a spinner takes, if it lasts this many milliseconds.
fn needed_spins(length: f64, od: f32) -> i32 {
    (between(f64::from(od), (90.0, 150.0, 225.0)) / 60.0 * (length / 1000.0) + 0.0001) as i32
}

/// Half spins of a spinner: how many are possible, and how many are needed before there is a bonus.
fn half_spins(length: f64) -> (i64, i64) {
    let seconds = length / 1000.0;
    ((seconds * (477.0 / 60.0) * 2.0) as i64, (seconds * 3.0) as i64 + 3)
}

/// The points for slider parts and spins that every object brings on average.
fn points_per_object(notes: &[Note]) -> f64 {
    let (mut big, mut small, mut spins) = (0, 0, 0.0);
    for note in notes {
        match &note.shape {
            Shape::Slider(drag) => {
                big += 2 + drag.repeats;
                small += drag.ticks;
            }
            Shape::Spinner => {
                let (possible, needed) = half_spins(note.end - note.time);
                let full = possible / 2;
                let bonus = ((possible - needed).div_euclid(2) - full / 2).max(0);
                spins += (100 * full + 1000 * bonus) as f64;
            }
            Shape::Circle => {}
        }
    }
    (f64::from(big) * 30.0 + f64::from(small) * 10.0 + spins) / notes.len() as f64
}

/// The notes as they are played, with mods and stacks.
pub(crate) fn notes(map: &Beatmap, mods: &Mods) -> Vec<Note> {
    Field::new(map, mods).notes
}

/// The points of a perfect play before lazer.
pub(crate) fn classic(map: &Beatmap, mods: &Mods) -> ClassicScore {
    count_points(&Field::new(map, mods).notes, old_stars(map, &map.settings))
}

/// Plays these notes and counts the points. Those for combo are multiplied with `factor`.
fn count_points(notes: &[Note], factor: i64) -> ClassicScore {
    let mut tally = Tally::default();
    let hit = |tally: &mut Tally, combo: bool| {
        tally.score.combo += (i64::from(tally.score.max_combo) - 1).max(0) * (300 / 25 * factor);
        tally.plain(300, combo);
    };
    for note in notes {
        match &note.shape {
            Shape::Circle => hit(&mut tally, true),
            Shape::Slider(drag) => {
                tally.parts(2 + drag.repeats, 30);
                tally.parts(drag.ticks, 10);
                hit(&mut tally, false);
            }
            Shape::Spinner => {
                let (possible, needed) = half_spins(note.end - note.time);
                // Every second half spin gets points, after enough of them more. With an odd number they get both.
                let more = ((possible - needed) / 2).max(0);
                let few = possible / 2 - if needed % 2 == 0 { more } else { 0 };
                tally.bonus(1100 * more, 50 * more);
                tally.bonus(100 * few, 10 * few);
                hit(&mut tally, true);
            }
        }
    }
    tally.finish()
}
