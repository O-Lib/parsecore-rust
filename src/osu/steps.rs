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

//! The way from one note to the next, and everything about it that more than one skill asks for.

use std::f64::consts::PI;

use super::{
    needed_spins,
    notes::{Field, Note, RADIUS, Shape},
    speed::change,
    windows,
};
use crate::{
    map::{Beatmap, Kind},
    math::{Point, blend, cube, pow, progress, smooth, smoother, within},
    skill::Known,
};

/// How wide a circle is, in the measure of all distances.
pub(super) const DIAMETER: f64 = RADIUS * 2.0;
/// No time between two notes counts as shorter than this, in milliseconds.
const SHORTEST: f64 = 25.0;
/// Stands for a value that is not there.
const NONE: f64 = f64::NAN;

/// One note and how to get there. All times are as fast as the music, all distances are for circles of the same size.
pub(super) struct Step {
    pub slider: bool,
    pub spinner: bool,
    pub at: Point,
    pub end_at: Point,
    pub repeats: u32,
    /// When it has to be hit on the timeline of the map.
    pub map_time: f64,
    pub time: f64,
    pub end: f64,
    /// The time since the note before.
    pub delta: f64,
    /// The same, but at least 25 milliseconds.
    pub gap: f64,
    /// The time since the note before was over.
    pub gap_from_end: f64,
    /// How long there is after letting go of the slider before.
    pub gap_from_lazy_end: f64,
    /// From note to note.
    pub jump: f64,
    /// From where a lazy player lets go of a slider.
    pub lazy_jump: f64,
    pub lazy_length: f64,
    /// How fast the slider itself moves.
    pub drag_speed: f64,
    /// How fast the slider ball moves, at the speed of the music.
    pub pace: f64,
    /// How long the path of the slider is.
    pub path_length: f64,
    /// How fast a spinner has to be spun. Long spinners are easier.
    pub spin: f64,
    /// NaN if there is none.
    pub angle: f64,
    /// The direction, folded into a quarter of a circle.
    pub direction: f64,
    pub preempt: f64,

    // Only depends on the fields above, but it is asked for again and again.
    pub acute: f64,
    pub acute_cubed: f64,
    pub wide: f64,
    pub wide_cubed: f64,
    /// `gap` to the power of 1.2.
    pub slow_gap: f64,
    /// How much spacing is in the way of reading the note.
    pub spread: f64,
    /// How far it is from being stacked.
    pub unstacked: f64,
    /// Falls from 1 to 0 for breaks between 200 and 2000 milliseconds.
    pub closeness: f64,
    /// How easily this note and the one before can be hit with a double tap, from 0 to 1.
    pub double_tap: f64,
    /// How little the last three notes lie on top of each other.
    pub apart: f64,
    /// How hard it is to change to the rhythm of this note from the one before.
    pub change: f64,
    /// How much the angles alternate from here on, pi if they don't.
    pub alternates: f64,
    /// How much harder it is to flow when the angle changes.
    pub swing: f64,
    /// When the note appears, once in the time of the steps and once on the timeline of the map.
    pub seen_from: f64,
    appears: f64,
    /// How long it takes until it is fully there.
    fade_in: f64,
}

/// The way from every note to the next. A map has thousands of them, but a note only depends on a few before and after it.
/// So a step is made when it comes into reach, and forgotten when it is out of reach.
pub(super) struct Steps {
    /// The steps in reach.
    pub near: Vec<Step>,
    /// How many were forgotten.
    gone: usize,
    /// How many there are in the whole map.
    pub count: usize,
    pub rate: f64,
    pub radius: f64,
    /// A bonus for small circles.
    pub small: f64,
    /// The hit window of a 300, for early and late hits together.
    pub great: f64,
    /// The overall difficulty with the speed of the music.
    pub od: f64,
    /// Turns pixels into the measure of all distances.
    pub scale: f32,
    /// Whether the notes come in the order of time. Only then it is known what is out of reach.
    pub sorted: bool,
    before: Option<Before>,
    before_that: Option<Before>,
    slow_gaps: Known,
    /// The places of the notes that count. Some spinners are too short for that.
    rated: Vec<u32>,
    /// How fast the spinners have to be spun that don't have a step yet, the next one last.
    spins: Vec<f64>,
}

/// How the cursor left the slider before.
struct Before {
    lazy_end: Point,
    time_on_slider: f64,
    length: f64,
}

impl Steps {
    /// The last notes that are always kept. The rhythm needs that many.
    const BACK: usize = 33;
    /// All notes within this many milliseconds are kept too. Nobody can see farther.
    pub const REACH: f64 = 3000.0;
    /// So many steps are forgotten at once.
    const HEAP: usize = 16;

    /// Gets ready for the first note. `od` is the setting with mods.
    pub fn new(field: &Field, map: &Beatmap, rate: f64, od: f32) -> Self {
        let great = 2.0 * windows(od)[0] / rate;
        let radius = field.radius;
        let (mut rated, mut spins) = (Vec::with_capacity(field.notes.len()), Vec::new());
        for (place, object) in map.objects.iter().enumerate() {
            if let Kind::Spinner(length) | Kind::Hold(length) = &object.kind {
                let needed = needed_spins(*length, od);
                // Nobody has to do anything for a spinner this short.
                if needed <= 0 {
                    continue;
                }
                if !rated.is_empty() {
                    let seconds = length / 1000.0;
                    spins.push(f64::from(needed) / seconds / seconds);
                }
            }
            rated.push(place as u32);
        }
        spins.reverse();
        Self {
            near: Vec::new(),
            gone: 0,
            count: rated.len().saturating_sub(1),
            rate,
            radius,
            small: ((30.0 - radius) / 70.0).max(0.0),
            great,
            od: (79.5 - great / 2.0) / 6.0,
            scale: (RADIUS / f64::from(radius as f32)) as f32,
            sorted: field.notes.is_sorted_by(|a, b| a.time <= b.time),
            before: None,
            before_that: None,
            slow_gaps: Known::new(),
            rated,
            spins,
        }
    }

    /// The place of the note that this step leads to.
    pub fn note(&self, step: usize) -> usize {
        self.rated[step + 1] as usize
    }

    /// Brings everything into reach that matters for this step, and says where in [`Self::near`] it is. Steps have to be
    /// asked for in order.
    pub fn go_to(&mut self, step: usize, notes: &[Note]) -> usize {
        while self.gone + self.near.len() < self.count && self.needs_more(step) {
            self.make(notes);
        }
        let place = step - self.gone;
        if self.sorted && place >= Self::BACK + Self::HEAP {
            let now = self.near[place].time;
            // The first step out of reach is still asked for its time.
            let out = self.near[1..place - Self::BACK].partition_point(|step| now - step.time > Self::REACH);
            if out >= Self::HEAP {
                self.near.drain(..out);
                self.gone += out;
            }
        }
        step - self.gone
    }

    /// Whether this step has to know more about what comes after it: the angles of the next three, and all that can be
    /// seen already.
    fn needs_more(&self, step: usize) -> bool {
        let Some(after) = self.near.get(step - self.gone..) else { return true };
        let [step, _, _, .., last] = after else { return true };
        after.len() < 4 || !step.hides(last)
    }

    /// Makes the next step, and finishes those before it that were waiting for it.
    fn make(&mut self, notes: &[Note]) {
        let i = self.gone + self.near.len();
        let (last, note) = (&notes[self.rated[i] as usize], &notes[self.note(i)]);
        let previous = self.near.last();
        let mut step = Step::new(note, last, self.before.as_ref(), self.before_that.as_ref(), previous, self.scale, self.rate);
        if step.spinner {
            step.spin = self.spins.pop().unwrap_or(0.0);
        }
        if let [.., older, last] = &self.near[..] {
            step.apart = self.apart(&step, last, older);
        }
        self.near.push(step);
        if let [.., last, step] = &mut self.near[..] {
            step.double_tap = double_tap(step, last, self.great);
            step.change = change(step, last, self.great * 0.3);
            if !step.angle.is_nan() && !last.angle.is_nan() {
                let turned = ((step.angle - last.angle).abs() / 2.0).sin() * 180.0 / (step.gap * 0.1);
                step.swing = 0.75 + 0.3 * (1.0 + turned / 2.0).log10();
            }
        }
        if let [.., old, last, second, third] = &mut self.near[..] {
            old.alternates = alternates([old.angle, last.angle, second.angle, third.angle]);
        }
        let mut length = 0.0;
        if let Some(step) = self.near.last_mut() {
            step.prepare(&mut self.slow_gaps);
            length = step.lazy_length;
        }
        let (lazy_end, time_on_slider) =
            if let Shape::Slider(drag) = &note.shape { (drag.lazy_end, drag.lazy_time) } else { (note.at, 0.0) };
        self.before_that = self.before.replace(Before { lazy_end, time_on_slider, length });
    }

    /// How little three notes in a row lie on top of each other.
    fn apart(&self, now: &Step, last: &Step, older: &Step) -> f64 {
        let covers = |a: &Step, b: &Step| {
            let apart = (f64::from((a.at - b.at).length()) - self.radius).max(0.0) / self.radius;
            within(1.0 - apart * apart, 0.0, 1.0)
        };
        let covered = (covers(now, last) + covers(now, older) + covers(last, older)) / 3.0;
        1.0 - covered * covered
    }
}

impl Step {
    /// Whether another step comes so much later that it can't be seen yet.
    pub fn hides(&self, later: &Self) -> bool {
        later.time - self.time > Steps::REACH || self.time < later.seen_from
    }

    /// How visible the note is at a time of the map, from 0 to 1.
    pub fn visible(&self, time: f64) -> f64 {
        if time > self.map_time { 0.0 } else { ((time - self.appears) / self.fade_in).clamp(0.0, 1.0) }
    }

    /// The same with Hidden.
    pub fn visible_hidden(&self, time: f64) -> f64 {
        let fade_in = if self.slider { self.fade_in } else { self.preempt * 0.4 };
        self.visible(time).min(1.0 - ((time - (self.appears + fade_in)) / (self.preempt * 0.3)).clamp(0.0, 1.0))
    }

    /// Works out once what more than one skill asks for.
    fn prepare(&mut self, slow_gaps: &mut Known) {
        self.slow_gap = slow_gaps.get(self.gap, || pow(self.gap, 1.2));
        self.spread = smoother(self.lazy_jump, 15.0, DIAMETER * 1.5);
        self.unstacked = smoother(self.lazy_jump, 0.0, RADIUS);
        self.closeness = 1.0 - progress(self.gap, 200.0, 2000.0);
        if !self.angle.is_nan() {
            self.acute = smooth(self.angle, 140_f64.to_radians(), 40_f64.to_radians());
            self.acute_cubed = cube(self.acute);
            self.wide = smooth(self.angle, 40_f64.to_radians(), 140_f64.to_radians());
            self.wide_cubed = cube(self.wide);
        }
    }

    /// The way from `last` to `note`, with what is known about the notes before.
    fn new(
        note: &Note,
        last: &Note,
        before: Option<&Before>,
        before_that: Option<&Before>,
        previous: Option<&Self>,
        scale: f32,
        rate: f64,
    ) -> Self {
        let delta = (note.time - last.time) / rate;
        let gap = delta.max(SHORTEST);
        let time = note.time / rate;
        let mut step = Self {
            slider: false,
            spinner: matches!(note.shape, Shape::Spinner),
            at: note.at,
            end_at: if let Shape::Slider(drag) = &note.shape { drag.tail } else { note.at },
            repeats: 0,
            map_time: note.time,
            time,
            end: note.end / rate,
            delta,
            gap,
            gap_from_end: previous.map_or(gap, |previous| (time - previous.end).max(SHORTEST)),
            gap_from_lazy_end: gap,
            jump: 0.0,
            lazy_jump: 0.0,
            lazy_length: 0.0,
            drag_speed: 0.0,
            pace: 0.0,
            path_length: 0.0,
            spin: 0.0,
            angle: NONE,
            direction: NONE,
            preempt: note.preempt,
            acute: 0.0,
            acute_cubed: 0.0,
            wide: 0.0,
            wide_cubed: 0.0,
            slow_gap: 0.0,
            spread: 0.0,
            unstacked: 0.0,
            closeness: 0.0,
            double_tap: 0.0,
            apart: 0.0,
            change: 0.0,
            alternates: PI,
            swing: 1.0,
            seen_from: time - note.preempt / rate,
            appears: note.time - note.preempt,
            fade_in: 400.0 * (note.preempt / 450.0).min(1.0),
        };
        if let Shape::Slider(drag) = &note.shape {
            step.slider = true;
            step.repeats = drag.repeats;
            step.lazy_length = drag.lazy_length;
            step.pace = drag.pace * rate;
            step.path_length = drag.path_length;
            let travel = drag.lazy_length * pow(f64::from(drag.repeats), 0.3).max(1.0);
            step.drag_speed = travel / (drag.lazy_time / rate).max(SHORTEST);
        }

        let cursor = before.map_or(last.at, |before| before.lazy_end);
        step.jump = f64::from((last.at - note.at).length() * scale);
        step.lazy_jump = f64::from((note.at - cursor).length() * scale);
        if let (Shape::Slider(_), Some(before)) = (&last.shape, before) {
            step.gap_from_lazy_end = (gap - (before.time_on_slider / rate).max(SHORTEST)).max(SHORTEST);
        }
        let (Some(before), Some(before_that)) = (before, before_that) else { return step };
        // On a slider there are two ways to look at the angle: at its head, and where the player lets go.
        let mut turn_at = before.lazy_end;
        step.angle = match &last.shape {
            Shape::Slider(drag) if before.length > 0.0 => {
                turn_at = last.at;
                angle(note.at, turn_at, before_that.lazy_end).min(angle(note.at, before.lazy_end, drag.before_tail))
            }
            _ => angle(note.at, turn_at, before_that.lazy_end),
        };
        let way = note.at - turn_at;
        step.direction = f64::from(way.y.abs()).atan2(f64::from(way.x.abs()));
        step
    }
}

/// How easily a note and the one before can be hit with a double tap, from 0 to 1.
fn double_tap(step: &Step, last: &Step, great: f64) -> f64 {
    let (now, then) = (step.delta.max(1.0), last.delta.max(1.0));
    let great = if step.spinner { 0.0 } else { great };
    let near = progress(step.lazy_jump, DIAMETER, RADIUS);
    let easy = near * (1.0 - cube((now / great).min(1.0)));
    if easy == 0.0 {
        return 0.0;
    }
    // Slower than this nobody hits both with one tap. The closer the notes are, the longer it stays easy.
    let slowest = then.min(great);
    let slow = progress(now, slowest / 2.0 * near, slowest);
    if slow == 1.0 { 0.0 } else { 1.0 - pow(slow, easy) }
}

/// How much four angles in a row alternate, pi if they don't.
fn alternates([old, last, second, third]: [f64; 4]) -> f64 {
    if [old, last, second, third].iter().any(|angle| angle.is_nan()) {
        return PI;
    }
    let changes = (second - old).abs() + (third - last).abs();
    let sharp = progress(old.min(last) * 180.0 / PI, 20.0, 5.0);
    let weight = sharp * progress(old.max(last) * 180.0 / PI, 60.0, 120.0);
    blend(PI, 0.1 * changes, weight)
}

/// The angle at `at`, from 0 for turning back to pi for going straight on.
fn angle(to: Point, at: Point, from: Point) -> f64 {
    let (a, b) = (from - at, to - at);
    f64::from(a.x * b.y - a.y * b.x).atan2(f64::from(a.dot(b))).abs()
}
