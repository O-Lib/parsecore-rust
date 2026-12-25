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

//! What falls from the sky, also in maps that were made for osu!.

use std::mem::take;

use crate::{
    map::{Beatmap, HitObject, Kind, Slider},
    math::{Dice, within},
    mods::{Mod, Mods},
    osu::{circle_scale, slowed_beat},
    path::{Paper, Style},
    slider::Ride,
};

/// How wide the playfield is.
const WIDTH: f32 = 512.0;
/// The part of the plate that catches something.
const EDGE: f32 = 0.8;

/// What can fall from the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum What {
    Fruit,
    Droplet,
    TinyDroplet,
    Banana,
}

/// A fruit or a droplet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Catch {
    /// When it lands, in milliseconds.
    pub time: f64,
    /// Where it lands, from 0 to 512.
    pub x: f32,
    /// Whether it is only a droplet.
    pub droplet: bool,
    /// How many pixels a player could be late for the next one. Nothing if it takes a hyper dash.
    pub spare: Option<f32>,
}

/// Everything that falls.
pub(super) struct Sky {
    /// All that counts for the difficulty, sorted by time.
    pub catches: Vec<Catch>,
    /// Everything, in the order of the map.
    pub all: Vec<What>,
    /// When every object of the map is over, and how much has fallen until then.
    pub objects: Vec<(f64, usize)>,
}

/// What every slider needs again.
#[derive(Default)]
struct Room {
    paper: Paper,
    ticks: Vec<f64>,
}

/// How wide the plate is.
pub(super) fn plate(cs: f32) -> f32 {
    106.75 * (circle_scale(cs) * 2.0).abs() * EDGE
}

impl Sky {
    /// Turns the objects of a map into fruits. `cs` is the circle size with mods.
    pub fn new(map: &Beatmap, mods: &Mods, cs: f32) -> Self {
        let count = map.objects.len();
        // Asking for the right amount of memory at once needs less than growing. It is only a guess, so it has a limit.
        let parts = |object: &HitObject| match &object.kind {
            Kind::Slider(slider) => {
                let ticks =
                    slider.path.wanted().unwrap_or(0.0) / slider.velocity * map.settings.tick_rate / (100.0 * map.settings.slider_speed);
                1 + slider.spans() as usize * (1 + ticks.min(100.0) as usize)
            }
            _ => 1,
        };
        let room = map.objects.iter().map(parts).sum::<usize>().min(count * 4);
        let mut sky = Self { catches: Vec::with_capacity(room), all: Vec::with_capacity(room), objects: Vec::with_capacity(count) };
        let mut dice = Dice::new(1337);
        let mut shaker = Shaker { last: None };
        let mut room = Room::default();
        let shake = mods.has(Mod::HardRock) || mods.hard_rock_offsets;
        for object in &map.objects {
            let over = match &object.kind {
                Kind::Circle => {
                    let x = if shake { object.at.x + shaker.shake(object, &mut dice) } else { object.at.x };
                    sky.add(What::Fruit, object.time, x);
                    object.time
                }
                Kind::Slider(slider) => {
                    let end = slider.path.nodes().last().map_or(0.0, |node| node.at.x);
                    shaker.last = Some((object.at.x + end, object.time));
                    let before = sky.all.len();
                    let over = sky.stream(map, object, slider, &mut room);
                    for what in &sky.all[before..] {
                        if *what != What::Fruit {
                            dice.whole();
                        }
                    }
                    over
                }
                Kind::Spinner(length) | Kind::Hold(length) => {
                    for _ in 0..bananas(object.time, *length) {
                        sky.all.push(What::Banana);
                        (0..4).for_each(|_| _ = dice.whole());
                    }
                    object.end()
                }
            };
            sky.objects.push((over, sky.all.len()));
        }
        if !sky.catches.is_sorted_by(|a, b| a.time.total_cmp(&b.time).is_le()) {
            sky.catches.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        sky.find_hyper_dashes(f64::from(plate(cs) / 2.0) / f64::from(EDGE));
        if mods.has(Mod::Mirror) {
            for catch in &mut sky.catches {
                catch.x = WIDTH - catch.x;
            }
        }
        sky
    }

    /// One more thing that falls.
    fn add(&mut self, what: What, time: f64, x: f32) {
        self.all.push(what);
        if matches!(what, What::Fruit | What::Droplet) {
            self.catches.push(Catch { time, x: x.clamp(0.0, WIDTH), droplet: what == What::Droplet, spare: Some(0.0) });
        }
    }

    /// A slider is fruits at its ends, droplets for the ticks and tiny droplets wherever there is a gap. Returns when it
    /// is over.
    fn stream(&mut self, map: &Beatmap, object: &HitObject, slider: &Slider, room: &mut Room) -> f64 {
        let beat = map.timing.beat_at(object.time).length;
        let pace = 100.0 * map.settings.slider_speed / slowed_beat(slider, beat, 1000.0);
        let old = if map.format < 8 { 1.0 / slider.velocity } else { 1.0 };
        let spans = slider.spans();
        let line = slider.path.draw(Style::default(), &mut room.paper);
        let length = line.length();
        let span = f64::from(spans) * length / pace / f64::from(spans);
        let tick_distance = pace * beat / map.settings.tick_rate * old;
        let ride = Ride::new(object.time, span, pace, tick_distance, length, spans, take(&mut room.ticks));
        let start = object.at.x.clamp(0.0, WIDTH);
        let mut last = object.time;
        self.add(What::Fruit, object.time, start);
        for turn in 0..spans {
            let back = turn % 2 == 1;
            for index in 0..ride.ticks.len() {
                let time = ride.tick_time(turn, index);
                self.fill(&mut last, time);
                let part = if back { ride.ticks[ride.ticks.len() - 1 - index] } else { ride.ticks[index] };
                self.add(What::Droplet, time, start + line.at(part).x);
            }
            let mut time = ride.span_start(turn) + ride.span;
            if turn + 1 == spans {
                self.fill(&mut last, ride.old_last_tick().0);
                time = object.time + f64::from(spans) * ride.span;
            }
            self.fill(&mut last, time);
            self.add(What::Fruit, time, start + line.at(if back { 0.0 } else { 1.0 }).x);
        }
        room.ticks = ride.ticks;
        object.time + f64::from(spans) * length / pace
    }

    /// Fills a gap in a slider with tiny droplets, if it is longer than 80 milliseconds.
    fn fill(&mut self, last: &mut f64, time: f64) {
        let gap = f64::from(time as i32 - *last as i32);
        if gap > 80.0 {
            let mut step = gap;
            while step > 100.0 {
                step /= 2.0;
            }
            let mut at = step;
            while at < gap {
                self.all.push(What::TinyDroplet);
                at += step;
            }
        }
        *last = time;
    }

    /// Works out for every catch how much room there is to reach the next one.
    fn find_hyper_dashes(&mut self, half_plate: f64) {
        let mut right_before = None;
        let mut spare_before = half_plate;
        for i in 1..self.catches.len() {
            let (from, to) = (self.catches[i - 1], self.catches[i]);
            let right = to.x > from.x;
            let time = (to.time as i32 - from.time as i32) as f32 - 1000.0_f32 / 60.0 / 4.0;
            let reach = if right_before == Some(right) { spare_before } else { half_plate };
            let spare = (f64::from(time) - (f64::from((to.x - from.x).abs()) - reach)) as f32;
            self.catches[i - 1].spare = (spare >= 0.0).then_some(spare);
            spare_before = if spare < 0.0 { half_plate } else { within(f64::from(spare), 0.0, half_plate) };
            right_before = Some(right);
        }
    }
}

/// How many bananas a spinner has.
fn bananas(start: f64, length: f64) -> usize {
    let end = start + length;
    let mut step = (end - start) as f32;
    while step > 100.0 {
        step /= 2.0;
    }
    if step <= 0.0 {
        return 0;
    }
    let (mut time, end) = (start as i32 as f32, f64::from(end as i32));
    let mut count = 0;
    while f64::from(time) <= end {
        count += 1;
        if time + step == time {
            break;
        }
        time += step;
    }
    count
}

/// Hard Rock moves fruits that are too easy to catch.
struct Shaker {
    last: Option<(f32, f64)>,
}

impl Shaker {
    /// How far a fruit moves.
    fn shake(&mut self, object: &HitObject, dice: &mut Dice) -> f32 {
        let from = object.at.x;
        let here = Some((from, object.time));
        let Some((last, last_time)) = self.last.filter(|last| last.0 != 0.0) else {
            self.last = here;
            return 0.0;
        };
        let way = from - last;
        let time = (object.time - last_time) as i32;
        if time > 1000 {
            self.last = here;
            return 0.0;
        }
        if way == 0.0 {
            let right = dice.coin();
            let far = 20.0_f32.min(dice.range(0.0, (f64::from(time) / 4.0).max(0.0)) as f32);
            let to_right = if right { from + far <= WIDTH } else { from - far < 0.0 };
            return if to_right { from + far } else { from - far } - from;
        }
        let mut to = from;
        if way.abs() < (time / 3) as f32 && (if way > 0.0 { from + way < WIDTH } else { from + way > 0.0 }) {
            to += way;
        }
        self.last = Some((to, object.time));
        to - from
    }
}
