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

use super::notes::{Field, Note, RADIUS, Shape};
use crate::{
    math::{Point, cube, pow, progress, smooth, smoother},
    skill::Known,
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
    pub drag_time: f64,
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
    /// `gap` to the power of 1.45.
    pub slow_gap: f64,
    /// How much spacing is in the way of reading the note.
    pub spread: f64,
    /// How far it is from being stacked.
    pub unstacked: f64,
    /// Falls from 1 to 0 for breaks between 200 and 2000 milliseconds.
    pub closeness: f64,
    /// How easily this note and the next one can be hit with a double tap, from 0 to 1.
    pub double_tap: f64,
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
    /// Goes through all notes. `great` is the hit window of a 300 without mods that change the speed.
    pub fn new(field: &Field, rate: f64, great: f64) -> Self {
        let great = 2.0 * great / rate;
        let radius = field.radius;
        let mut steps = Self {
            list: Vec::with_capacity(field.notes.len().saturating_sub(1)),
            radius,
            rate,
            small: (1.0 + (30.0 - radius) / 70.0).max(1.0),
            great,
            od: (79.5 - great / 2.0) / 6.0,
        };
        let scale = (RADIUS / f64::from(radius as f32)) as f32;
        let mut before: Option<Before> = None;
        let mut before_that: Option<Before> = None;
        for (i, pair) in field.notes.windows(2).enumerate() {
            let [last, note] = pair else { break };
            let older = i.checked_sub(1).map(|older| &field.notes[older]);
            let step = Step::new(note, last, older, before.as_ref(), before_that.as_ref(), steps.list.last(), scale, rate);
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
        let mut slow_gaps = Known::new();
        for i in 0..self.list.len() {
            let double_tap = self.list.get(i + 1).map_or(0.0, |next| self.double_tap(&self.list[i], next));
            let step = &mut self.list[i];
            step.slow_gap = slow_gaps.get(step.gap, || pow(step.gap, 1.45));
            step.double_tap = double_tap;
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

    /// How easily two notes can be hit with a double tap, from 0 to 1.
    pub fn double_tap(&self, step: &Step, next: &Step) -> f64 {
        let (now, then) = (step.delta.max(1.0), next.delta.max(1.0));
        let ratio = now / now.max((then - now).abs());
        let great = if step.spinner { 0.0 } else { self.great };
        let window = (now / great).min(1.0);
        let window = window * window * window * window * window;
        let near = progress(step.lazy_jump, DIAMETER, RADIUS);
        let easy = near * near * (1.0 - window);
        if ratio == 1.0 || easy == 0.0 { 0.0 } else { 1.0 - pow(ratio, easy) }
    }

    /// How visible a note is without Hidden, for more than one time.
    pub fn shown(&self, step: &Step) -> impl Fn(f64) -> f64 {
        let (until, start) = (step.map_time, step.map_time - step.preempt);
        let length = 400.0 * (step.preempt / 450.0).min(1.0);
        move |time| if time > until { 0.0 } else { ((time - start) / length).clamp(0.0, 1.0) }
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
    #[allow(clippy::too_many_arguments)]
    fn new(
        note: &Note,
        last: &Note,
        older: Option<&Note>,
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
            drag_time: 0.0,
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
        };
        if let Shape::Slider(drag) = &note.shape {
            step.slider = true;
            step.repeats = drag.repeats;
            step.lazy_length = drag.lazy_length;
            step.drag_time = (drag.lazy_time / rate).max(SHORTEST);
            let travel = drag.lazy_length * pow(f64::from(drag.repeats), 0.3).max(1.0);
            step.drag_speed = travel / step.drag_time;
        }
        if step.spinner || matches!(last.shape, Shape::Spinner) {
            return step;
        }

        let cursor = before.map_or(last.at, |before| before.lazy_end);
        step.jump = f64::from((last.at - note.at).length() * scale);
        step.lazy_jump = f64::from((note.at - cursor).length() * scale);
        if let (Shape::Slider(_), Some(before)) = (&last.shape, before) {
            step.gap_from_lazy_end = (gap - (before.time_on_slider / rate).max(SHORTEST)).max(SHORTEST);
        }
        let (Some(older), Some(before), Some(before_that)) = (older, before, before_that) else { return step };
        if matches!(older.shape, Shape::Spinner) {
            return step;
        }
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

/// The angle at `at`, from 0 for turning back to pi for going straight on.
fn angle(to: Point, at: Point, from: Point) -> f64 {
    let (a, b) = (from - at, to - at);
    f64::from(a.x * b.y - a.y * b.x).atan2(f64::from(a.dot(b))).abs()
}
