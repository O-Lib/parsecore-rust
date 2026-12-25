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

//! What osu! makes of the objects of a map: stacks, ticks and how lazily a slider can be followed.

use std::borrow::Cow;

use crate::{
    map::{Beatmap, HitObject, Kind, Settings, Slider},
    math::{Point, between, within},
    mods::{Mod, Mods},
    path::Path,
    slider::Ride,
};

/// How early notes appear with an approach rate of 0, 5 and 10, in milliseconds.
pub(super) const PREEMPT: (f64, f64, f64) = (1800.0, 1200.0, 450.0);
/// All distances are measured as if circles had this radius.
pub(super) const RADIUS: f64 = 50.0;
/// How far a player lets the cursor be away from the ball of a slider.
const LAZY_FOLLOW: f32 = RADIUS as f32 * 1.8;
/// Notes that are closer than this lie on top of each other.
const STACK_DISTANCE: f32 = 3.0;

/// What kind of note it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// A circle.
    Circle,
    /// A slider.
    Slider(Drag),
    /// A spinner.
    Spinner,
}

/// A slider and the shortest way to follow it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drag {
    /// How often it turns around.
    pub repeats: u32,
    /// The ticks of all spans.
    pub ticks: u32,
    /// The last circle.
    pub tail: Point,
    /// The tick, repeat or head before the last circle.
    pub(super) before_tail: Point,
    /// Where the cursor has to be at the end, if it moves as little as possible.
    pub lazy_end: Point,
    /// How far the cursor moves then.
    pub lazy_length: f64,
    pub(super) lazy_time: f64,
    /// How fast the ball is, in pixels per millisecond.
    pub(super) pace: f64,
    /// How long the path is.
    pub(super) path_length: f64,
}

/// One note as it is played, with mods and stacks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// When it has to be hit, in milliseconds.
    pub time: f64,
    /// When it is over.
    pub end: f64,
    /// Where it is.
    pub at: Point,
    /// What it is.
    pub shape: Shape,
    /// How long before it has to be hit it appears.
    pub preempt: f64,
}

/// The notes as they are played, and the radius of the circles.
pub(super) struct Field {
    pub notes: Vec<Note>,
    pub radius: f64,
}

impl Field {
    /// Places the objects of a map, with mods and stacks.
    pub fn new(map: &Beatmap, mods: &Mods) -> Self {
        let settings = mods.apply(map.settings, crate::Mode::Osu);
        let preempt = between(f64::from(settings.ar), PREEMPT).trunc();
        let scale = circle_scale(settings.cs) * 1.00041_f32;
        let radius = f64::from(64.0 * scale);
        let flip = if mods.has(Mod::HardRock) {
            (false, true)
        } else if mods.has(Mod::Mirror) {
            mods.mirror
        } else {
            (false, false)
        };

        let mut raw: Vec<Raw> = map.objects.iter().map(|object| Raw::new(object, map, settings.slider_speed, flip)).collect();
        if map.format >= 6 {
            stack(&mut raw, preempt, map.stack_leniency);
        } else {
            stack_like_before(&mut raw, preempt, map.stack_leniency);
        }

        // Strict Tracking forgets which sliders have no ticks.
        let strict = mods.has(Mod::StrictTracking);
        let freeze = mods.has(Mod::FreezeFrame);
        let (mut combo_start, mut after_spinner) = (0.0, true);
        let notes = raw
            .into_iter()
            .map(|raw| {
                let shift = raw.height as f32 * scale * -6.4;
                let offset = Point::new(shift, shift);
                let shape = match (&raw.object.kind, &raw.way) {
                    (Kind::Slider(slider), Some(way)) => {
                        Shape::Slider(Drag::new(&raw, slider, way, offset, radius, &settings, map, strict))
                    }
                    (Kind::Circle, _) => Shape::Circle,
                    _ => Shape::Spinner,
                };
                if raw.object.new_combo || raw.spins || after_spinner {
                    combo_start = raw.object.time;
                }
                after_spinner = raw.spins;
                Note {
                    time: raw.object.time,
                    end: raw.end,
                    at: if raw.spins { raw.at } else { raw.at + offset },
                    shape,
                    preempt: if freeze { preempt + (raw.object.time - combo_start) } else { preempt },
                }
            })
            .collect();
        Self { notes, radius }
    }

    /// The highest possible combo.
    pub fn max_combo(&self) -> u32 {
        self.notes.iter().map(|note| if let Shape::Slider(drag) = &note.shape { 2 + drag.repeats + drag.ticks } else { 1 }).sum()
    }
}

/// Half the size of a circle compared to one with a radius of 128.
pub(crate) fn circle_scale(cs: f32) -> f32 {
    (1.0 - f64::from(0.7_f32) * ((f64::from(cs) - 5.0) / 5.0)) as f32 / 2.0
}

/// An object while stacks are worked out.
struct Raw<'a> {
    object: &'a HitObject,
    at: Point,
    /// Where it ends, that is somewhere else only for sliders.
    end_at: Point,
    end: f64,
    height: i32,
    slides: bool,
    spins: bool,
    way: Option<Cow<'a, Path>>,
    pace: f64,
}

impl<'a> Raw<'a> {
    /// An object before stacks are known. The last part says whether it is turned over from left to right, and from
    /// top to bottom.
    fn new(object: &'a HitObject, map: &Beatmap, slider_speed: f64, (x, y): (bool, bool)) -> Self {
        let turn = |at: Point| Point::new(if x { 512.0 - at.x } else { at.x }, if y { 384.0 - at.y } else { at.y });
        let at = turn(object.at);
        let mut raw = Self {
            object,
            at,
            end_at: at,
            end: object.end(),
            height: 0,
            slides: false,
            spins: !matches!(object.kind, Kind::Circle),
            way: None,
            pace: 1.0,
        };
        if let Kind::Slider(slider) = &object.kind {
            let way = if x || y {
                Cow::Owned(slider.path.flipped(x, y, true))
            } else if slider.path.has_catmull() {
                Cow::Owned(slider.path.thinned())
            } else {
                Cow::Borrowed(&slider.path)
            };
            raw.pace = 100.0 * slider_speed / slowed_beat(slider, map.timing.beat_at(object.time).length, 1000.0);
            raw.end = object.time + f64::from(slider.spans()) * way.length() / raw.pace;
            raw.end_at = if slider.spans() % 2 == 1 { at + way.end() } else { at + way.at(0.0) };
            (raw.slides, raw.spins) = (true, false);
            raw.way = Some(way);
        }
        raw
    }
}

/// The length of a beat for a slider of this speed. The speed takes a detour through single precision.
pub(crate) fn slowed_beat(slider: &Slider, beat: f64, slowest: f64) -> f64 {
    beat * (within(f64::from((100.0 / slider.velocity) as f32), 10.0, slowest) / 100.0)
}

/// Whether two places are close enough for a stack.
fn near(a: Point, b: Point) -> bool {
    a.distance(b) < STACK_DISTANCE
}

/// Finds out how high every note lies in its stack, from the last note to the first.
fn stack(notes: &mut [Raw], preempt: f64, leniency: f32) {
    let longest = f64::from((preempt * f64::from(leniency)) as f32);
    for last in (1..notes.len()).rev() {
        if notes[last].height != 0 || notes[last].spins {
            continue;
        }
        let mut top = last;
        for n in (0..last).rev() {
            if notes[n].spins {
                continue;
            }
            if notes[last].slides {
                if notes[top].object.time - notes[n].object.time > longest {
                    break;
                }
                if near(notes[n].end_at, notes[top].at) {
                    notes[n].height = notes[top].height + 1;
                    top = n;
                }
                continue;
            }
            if ((notes[top].object.time as i32).wrapping_sub(notes[n].end as i32)) as f64 > longest {
                break;
            }
            if notes[n].slides && near(notes[n].end_at, notes[top].at) {
                // Circles on the end of a slider go down instead of the slider going up.
                let offset = notes[top].height - notes[n].height + 1;
                let end = notes[n].end_at;
                for note in &mut notes[n + 1..=last] {
                    if near(end, note.at) {
                        note.height -= offset;
                    }
                }
                break;
            }
            if near(notes[n].at, notes[top].at) {
                notes[n].height = notes[top].height + 1;
                top = n;
            }
        }
    }
}

/// The same for maps before version 6, from the first note to the last.
fn stack_like_before(notes: &mut [Raw], preempt: f64, leniency: f32) {
    let longest = f64::from((preempt * f64::from(leniency)) as f32);
    for i in 0..notes.len() {
        if notes[i].height != 0 && !notes[i].slides {
            continue;
        }
        let mut start = notes[i].end;
        let mut on_end = 0;
        let far_end = match &notes[i].way {
            Some(way) => notes[i].at + way.end(),
            None => notes[i].at,
        };
        for j in i + 1..notes.len() {
            if notes[j].object.time - longest > start {
                break;
            }
            if near(notes[j].at, notes[i].at) {
                notes[i].height += 1;
                start = notes[j].object.time;
            } else if near(notes[j].at, far_end) {
                on_end += 1;
                notes[j].height -= on_end;
                start = notes[j].object.time;
            }
        }
    }
}

impl Drag {
    /// Follows a slider with the cursor. `strict` means that it has to be followed to its very end.
    #[allow(clippy::too_many_arguments)]
    fn new(raw: &Raw, slider: &Slider, way: &Path, offset: Point, radius: f64, settings: &Settings, map: &Beatmap, strict: bool) -> Self {
        let time = raw.object.time;
        let duration = raw.end - time;
        let spans = slider.spans();
        let beat = map.timing.beat_at(time).length;
        let tick_distance = if slider.ticks || strict {
            let old = if map.format < 8 { 1.0 / slider.velocity } else { 1.0 };
            raw.pace * beat / settings.tick_rate * old
        } else {
            f64::INFINITY
        };
        let ride = Ride::new(time, duration / f64::from(spans), raw.pace, tick_distance, way.length(), spans);
        let ticks: Vec<Point> = ride.ticks.iter().map(|part| raw.at + way.at(*part) + offset).collect();
        let head = raw.at + offset;
        let mut drag = Self {
            repeats: slider.repeats,
            ticks: ticks.len() as u32 * spans,
            tail: raw.end_at + offset,
            before_tail: head,
            pace: raw.pace,
            path_length: way.length(),
            ..Self::default()
        };

        let mut finish = (time + duration - 36.0).max(time + duration / 2.0);
        // The last tick may come after the point where a player lets go. Then it is the last thing to follow.
        let last_tick = ride.last_tick().filter(|tick| *tick > finish);
        finish = last_tick.unwrap_or(finish);
        drag.lazy_time = finish - time;
        let part = drag.lazy_time / ride.span;
        let part = if part % 2.0 >= 1.0 { 1.0 - part % 1.0 } else { part % 1.0 };
        drag.lazy_end = head + way.at(part);

        let mut cursor = Cursor { at: head, scale: RADIUS / radius, travelled: 0.0 };
        let turns = [raw.at + way.at(0.0) + offset, raw.at + way.at(1.0) + offset];
        if ride.repeats() {
            for span in 0..spans {
                let in_order = |i: usize| if span % 2 == 1 { ticks[ticks.len() - 1 - i] } else { ticks[i] };
                let last = span + 1 == spans;
                let count = if last && last_tick.is_some() { ticks.len() - 1 } else { ticks.len() };
                for i in 0..count {
                    cursor.follow(in_order(i), LAZY_FOLLOW);
                }
                if last {
                    if !ticks.is_empty() {
                        drag.before_tail = in_order(ticks.len() - 1);
                    }
                    if last_tick.is_some() {
                        cursor.follow(drag.tail, LAZY_FOLLOW);
                        cursor.let_go(drag.before_tail, drag.lazy_end);
                    } else {
                        cursor.let_go(drag.tail, drag.lazy_end);
                    }
                } else {
                    drag.before_tail = turns[(span as usize + 1) % 2];
                    cursor.follow(drag.before_tail, RADIUS as f32);
                }
            }
        } else {
            cursor.let_go(drag.tail, drag.lazy_end);
        }
        drag.lazy_end = cursor.at;
        drag.lazy_length = cursor.travelled;
        drag
    }
}

/// A cursor that only moves when it has to.
struct Cursor {
    at: Point,
    scale: f64,
    travelled: f64,
}

impl Cursor {
    /// Moves towards a place, until it is no farther away than allowed.
    fn follow(&mut self, to: Point, allowed: f32) {
        self.step(to - self.at, allowed);
    }

    /// The last step goes to the nearer one of two places.
    fn let_go(&mut self, to: Point, lazy: Point) {
        let (way, lazy) = (to - self.at, lazy - self.at);
        self.step(if lazy.length() < way.length() { lazy } else { way }, LAZY_FOLLOW);
    }

    /// Moves along `way`, but only by what is more than allowed.
    fn step(&mut self, way: Point, allowed: f32) {
        let (length, allowed) = (self.scale * f64::from(way.length()), f64::from(allowed));
        if length > allowed {
            let part = (length - allowed) / length;
            self.at = self.at + way * (part as f32);
            self.travelled += length * part;
        }
    }
}
