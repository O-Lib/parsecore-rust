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

use std::{mem::take, ops::Range};

use crate::{
    map::{Beatmap, HitObject, Kind, Settings, Slider},
    math::{Point, between, within},
    mods::{Mod, Mods},
    path::{Paper, Style},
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

        let (mut notes, ways) = place(map, settings, flip, mods.has(Mod::StrictTracking));
        let mut heights = vec![0; notes.len()];
        if map.format >= 6 {
            stack(&notes, &mut heights, preempt, map.stack_leniency);
        } else {
            stack_like_before(&notes, &ways, &mut heights, preempt, map.stack_leniency);
        }

        let freeze = mods.has(Mod::FreezeFrame);
        let (mut combo_start, mut after_spinner) = (0.0, true);
        let mut way = ways.list.iter();
        for ((note, object), height) in notes.iter_mut().zip(&map.objects).zip(heights) {
            let shift = height as f32 * scale * -6.4;
            let offset = Point::new(shift, shift);
            let spins = matches!(note.shape, Shape::Spinner);
            if !spins {
                note.at = note.at + offset;
            }
            if let Shape::Slider(drag) = &mut note.shape
                && let Some(way) = way.next()
            {
                drag.follow(way, &ways.ticks[way.ticks.clone()], note.at, offset, radius);
            }
            if object.new_combo || spins || after_spinner {
                combo_start = note.time;
            }
            after_spinner = spins;
            note.preempt = if freeze { preempt + (note.time - combo_start) } else { preempt };
        }
        Self { notes, radius }
    }
}

/// Half the size of a circle compared to one with a radius of 128.
pub(crate) fn circle_scale(cs: f32) -> f32 {
    (1.0 - f64::from(0.7_f32) * ((f64::from(cs) - 5.0) / 5.0)) as f32 / 2.0
}

/// What is known about a slider before stacks move it.
struct Way {
    /// Where the path starts and ends.
    ends: [Point; 2],
    /// Which ticks belong to one of its spans.
    ticks: Range<usize>,
    /// Where on the path a lazy player lets go, relative to the head.
    lazy: Point,
    /// Whether there is anything between its head and its tail.
    moves: bool,
    /// Whether the last tick comes after a lazy player lets go.
    late_tick: bool,
}

/// The ways of all sliders.
struct Ways {
    list: Vec<Way>,
    ticks: Vec<Point>,
}

/// The notes where the map has them. `flip` says whether they are turned over from left to right, and from top to bottom.
/// `strict` forgets which sliders have no ticks.
fn place(map: &Beatmap, settings: Settings, flip: (bool, bool), strict: bool) -> (Vec<Note>, Ways) {
    let style = Style { flip_x: flip.0, flip_y: flip.1, thin: true };
    let turn = |at: Point| Point::new(if flip.0 { 512.0 - at.x } else { at.x }, if flip.1 { 384.0 - at.y } else { at.y });
    let mut ways = Ways { list: Vec::with_capacity(map.counts()[1]), ticks: Vec::new() };
    let (mut paper, mut room) = (Paper::default(), Vec::new());
    let mut place = |object: &HitObject| {
        let (time, at) = (object.time, turn(object.at));
        let (end, shape) = match &object.kind {
            Kind::Circle => (time, Shape::Circle),
            Kind::Spinner(_) | Kind::Hold(_) => (object.end(), Shape::Spinner),
            Kind::Slider(slider) => {
                let line = slider.path.draw(style, &mut paper);
                let beat = map.timing.beat_at(time).length;
                let pace = 100.0 * settings.slider_speed / slowed_beat(slider, beat, 1000.0);
                let spans = slider.spans();
                let end = time + f64::from(spans) * line.length() / pace;
                let duration = end - time;
                let tick_distance = if slider.ticks || strict {
                    let old = if map.format < 8 { 1.0 / slider.velocity } else { 1.0 };
                    pace * beat / settings.tick_rate * old
                } else {
                    f64::INFINITY
                };
                let ride = Ride::new(time, duration / f64::from(spans), pace, tick_distance, line.length(), spans, take(&mut room));

                let mut finish = (time + duration - 36.0).max(time + duration / 2.0);
                // The last tick may come after the point where a player lets go. Then it is the last thing to follow.
                let late_tick = ride.last_tick().filter(|tick| *tick > finish);
                finish = late_tick.unwrap_or(finish);
                let lazy_time = finish - time;
                let part = lazy_time / ride.span;
                let part = if part % 2.0 >= 1.0 { 1.0 - part % 1.0 } else { part % 1.0 };

                let first = ways.ticks.len();
                ways.ticks.extend(ride.ticks.iter().map(|part| at + line.at(*part)));
                let ends = [at + line.at(0.0), at + line.at(1.0)];
                ways.list.push(Way {
                    ends,
                    ticks: first..ways.ticks.len(),
                    lazy: line.at(part),
                    moves: ride.repeats(),
                    late_tick: late_tick.is_some(),
                });
                let ticks = ride.ticks.len() as u32 * spans;
                room = ride.ticks;
                let tail = ends[spans as usize % 2];
                let path_length = line.length();
                (end, Shape::Slider(Drag { repeats: slider.repeats, ticks, tail, lazy_time, pace, path_length, ..Drag::default() }))
            }
        };
        Note { time, end, at, shape, preempt: 0.0 }
    };
    let notes = map.objects.iter().map(&mut place).collect();
    (notes, ways)
}

impl Note {
    /// Where it ends, that is somewhere else only for sliders.
    fn end_at(&self) -> Point {
        if let Shape::Slider(drag) = &self.shape { drag.tail } else { self.at }
    }

    fn slides(&self) -> bool {
        matches!(self.shape, Shape::Slider(_))
    }

    fn spins(&self) -> bool {
        matches!(self.shape, Shape::Spinner)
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
fn stack(notes: &[Note], heights: &mut [i32], preempt: f64, leniency: f32) {
    let longest = f64::from((preempt * f64::from(leniency)) as f32);
    for last in (1..notes.len()).rev() {
        if heights[last] != 0 || notes[last].spins() {
            continue;
        }
        let slides = notes[last].slides();
        let mut top = last;
        for n in (0..last).rev() {
            let (note, above) = (&notes[n], &notes[top]);
            if note.spins() {
                continue;
            }
            if slides {
                if above.time - note.time > longest {
                    break;
                }
                if near(note.end_at(), above.at) {
                    heights[n] = heights[top] + 1;
                    top = n;
                }
                continue;
            }
            if ((above.time as i32).wrapping_sub(note.end as i32)) as f64 > longest {
                break;
            }
            if note.slides() && near(note.end_at(), above.at) {
                // Circles on the end of a slider go down instead of the slider going up.
                let offset = heights[top] - heights[n] + 1;
                for (other, height) in notes[n + 1..=last].iter().zip(&mut heights[n + 1..=last]) {
                    if near(note.end_at(), other.at) {
                        *height -= offset;
                    }
                }
                break;
            }
            if near(note.at, above.at) {
                heights[n] = heights[top] + 1;
                top = n;
            }
        }
    }
}

/// The same for maps before version 6, from the first note to the last.
fn stack_like_before(notes: &[Note], ways: &Ways, heights: &mut [i32], preempt: f64, leniency: f32) {
    let longest = f64::from((preempt * f64::from(leniency)) as f32);
    let mut ways = ways.list.iter();
    for (i, note) in notes.iter().enumerate() {
        // Here it is always the end of the path that counts, even if the slider turns around there.
        let far_end = if note.slides() { ways.next().map_or(note.at, |way| way.ends[1]) } else { note.at };
        if heights[i] != 0 && !note.slides() {
            continue;
        }
        let mut start = note.end;
        let mut on_end = 0;
        for (j, other) in notes.iter().enumerate().skip(i + 1) {
            if other.time - longest > start {
                break;
            }
            if near(other.at, note.at) {
                heights[i] += 1;
                start = other.time;
            } else if near(other.at, far_end) {
                on_end += 1;
                heights[j] -= on_end;
                start = other.time;
            }
        }
    }
}

impl Drag {
    /// Follows the slider with the cursor from its head on. `offset` is how far its stack moves it.
    fn follow(&mut self, way: &Way, ticks: &[Point], head: Point, offset: Point, radius: f64) {
        self.tail = self.tail + offset;
        self.before_tail = head;
        self.lazy_end = head + way.lazy;
        let mut cursor = Cursor { at: head, scale: RADIUS / radius, travelled: 0.0 };
        let spans = self.repeats + 1;
        if way.moves {
            for span in 0..spans {
                let in_order = |i: usize| if span % 2 == 1 { ticks[ticks.len() - 1 - i] } else { ticks[i] } + offset;
                let last = span + 1 == spans;
                let count = if last && way.late_tick { ticks.len() - 1 } else { ticks.len() };
                for i in 0..count {
                    cursor.follow(in_order(i), LAZY_FOLLOW);
                }
                if last {
                    if !ticks.is_empty() {
                        self.before_tail = in_order(ticks.len() - 1);
                    }
                    if way.late_tick {
                        cursor.follow(self.tail, LAZY_FOLLOW);
                        cursor.let_go(self.before_tail, self.lazy_end);
                    } else {
                        cursor.let_go(self.tail, self.lazy_end);
                    }
                } else {
                    self.before_tail = way.ends[(span as usize + 1) % 2] + offset;
                    cursor.follow(self.before_tail, RADIUS as f32);
                }
            }
        } else {
            cursor.let_go(self.tail, self.lazy_end);
        }
        self.lazy_end = cursor.at;
        self.lazy_length = cursor.travelled;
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
