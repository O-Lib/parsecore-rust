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

use super::{
    needed_spins,
    notes::{Field, Note, RADIUS, Shape},
    windows,
};
use crate::{
    map::{Beatmap, Kind},
    math::{Point, cube, pow, progress, smooth, smoother, within},
    skill::Kept,
};

/// How wide a circle is, in the measure of all distances.
pub(super) const DIAMETER: f64 = RADIUS * 2.0;
/// No time between two notes counts as shorter than this, in milliseconds.
const SHORTEST: f64 = 25.0;
/// Stands for a value that is not there.
const NONE: f64 = f64::NAN;

/// One note and how to get there. All times are as fast as the music, all distances are for circles of the same size.
#[derive(Clone)]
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
}

/// The way from every note to the next.
pub(super) struct Steps {
    pub list: Vec<Step>,
    pub radius: f64,
    pub rate: f64,
    /// A bonus for small circles.
    pub small: f64,
    /// The hit window of a 300, for early and late hits together.
    pub great: f64,
    /// The overall difficulty with the speed of the music.
    pub od: f64,
}

/// How the cursor left the slider before.
struct Before {
    lazy_end: Point,
    time_on_slider: f64,
    length: f64,
}

impl Steps {
    /// Goes through all notes of a map. `od` is the setting with mods.
    pub fn new(field: &Field, map: &Beatmap, rate: f64, od: f32) -> Self {
        let great = 2.0 * windows(od)[0] / rate;
        let radius = field.radius;
        let mut steps = Self {
            list: Vec::with_capacity(field.notes.len().saturating_sub(1)),
            radius,
            rate,
            small: ((30.0 - radius) / 70.0).max(0.0),
            great,
            od: (79.5 - great / 2.0) / 6.0,
        };
        let scale = (RADIUS / f64::from(radius as f32)) as f32;
        let mut before: Option<Before> = None;
        let mut before_that: Option<Before> = None;
        let mut last: Option<&Note> = None;
        for (note, object) in field.notes.iter().zip(&map.objects) {
            let mut spin = 0.0;
            if let (Shape::Spinner, Kind::Spinner(length) | Kind::Hold(length)) = (&note.shape, &object.kind) {
                let spins = needed_spins(*length, od);
                // Nobody has to do anything for a spinner this short.
                if spins <= 0 {
                    continue;
                }
                let seconds = length / 1000.0;
                spin = f64::from(spins) / seconds / seconds;
            }
            let Some(last) = last.replace(note) else { continue };
            let mut step = Step::new(note, last, before.as_ref(), before_that.as_ref(), steps.list.last(), scale, rate);
            step.spin = spin;
            before_that = before.replace(Before {
                lazy_end: if let Shape::Slider(drag) = &note.shape { drag.lazy_end } else { note.at },
                time_on_slider: if let Shape::Slider(drag) = &note.shape { drag.lazy_time } else { 0.0 },
                length: step.lazy_length,
            });
            steps.list.push(step);
        }
        steps.prepare();
        steps
    }

    /// Works out once what more than one skill asks for.
    fn prepare(&mut self) {
        let mut slow_gap = Kept::new();
        for i in 0..self.list.len() {
            let double_tap = if i > 0 { self.double_tap(&self.list[i], &self.list[i - 1]) } else { 0.0 };
            let apart = if i > 1 { self.apart(i) } else { 0.0 };
            let step = &mut self.list[i];
            step.slow_gap = slow_gap.get(step.gap, |gap| pow(gap, 1.2));
            step.double_tap = double_tap;
            step.apart = apart;
            step.spread = smoother(step.lazy_jump, 15.0, DIAMETER * 1.5);
            step.unstacked = smoother(step.lazy_jump, 0.0, RADIUS);
            step.closeness = 1.0 - progress(step.gap, 200.0, 2000.0);
            if !step.angle.is_nan() {
                step.acute = smooth(step.angle, 140_f64.to_radians(), 40_f64.to_radians());
                step.acute_cubed = cube(step.acute);
                step.wide = smooth(step.angle, 40_f64.to_radians(), 140_f64.to_radians());
                step.wide_cubed = cube(step.wide);
            }
        }
    }

    /// How little a note and the two before it lie on top of each other.
    fn apart(&self, i: usize) -> f64 {
        let covers = |a: &Step, b: &Step| {
            let apart = (f64::from((a.at - b.at).length()) - self.radius).max(0.0) / self.radius;
            within(1.0 - apart * apart, 0.0, 1.0)
        };
        let (now, last, older) = (&self.list[i], &self.list[i - 1], &self.list[i - 2]);
        let covered = (covers(now, last) + covers(now, older) + covers(last, older)) / 3.0;
        1.0 - covered * covered
    }

    /// How easily a note and the one before can be hit with a double tap, from 0 to 1.
    pub fn double_tap(&self, step: &Step, last: &Step) -> f64 {
        let (now, then) = (step.delta.max(1.0), last.delta.max(1.0));
        let ratio = now / now.max((then - now).abs());
        let great = if step.spinner { 0.0 } else { self.great };
        let window = (now / great).min(1.0);
        let window = window * window * window * window * window;
        let near = progress(step.lazy_jump, DIAMETER, RADIUS);
        if ratio == 1.0 { 0.0 } else { 1.0 - pow(ratio, near * (1.0 - window)) }
    }

    /// How visible a note is at a time of the map, from 0 to 1.
    pub fn visible(&self, step: &Step, time: f64, hidden: bool) -> f64 {
        if time > step.map_time {
            return 0.0;
        }
        let start = step.map_time - step.preempt;
        let length = 400.0 * (step.preempt / 450.0).min(1.0);
        let shown = ((time - start) / length).clamp(0.0, 1.0);
        if !hidden {
            return shown;
        }
        let fade_in = if step.slider { length } else { step.preempt * 0.4 };
        shown.min(1.0 - ((time - (start + fade_in)) / (step.preempt * 0.3)).clamp(0.0, 1.0))
    }
}

impl Step {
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
        let (turn_at, end_from) = match &last.shape {
            Shape::Slider(drag) if before.length > 0.0 => (last.at, drag.before_tail),
            _ => (before.lazy_end, before_that.lazy_end),
        };
        let way = note.at - turn_at;
        step.direction = f64::from(way.y.abs()).atan2(f64::from(way.x.abs()));
        step.angle = angle(note.at, turn_at, before_that.lazy_end).min(angle(note.at, before.lazy_end, end_from));
        step
    }
}

/// The angle at `at`, from 0 for turning back to pi for going straight on.
fn angle(to: Point, at: Point, from: Point) -> f64 {
    let (a, b) = (from - at, to - at);
    f64::from(a.x * b.y - a.y * b.x).atan2(f64::from(a.dot(b))).abs()
}
