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

//! The notes of a map in their columns, also for maps that were made for osu!.

use crate::{
    map::{Beatmap, HitObject, Kind, Mode, Slider, Sound},
    math::{Dice, Point},
    mods::{Mod, Mods},
    osu::slowed_beat,
};

/// One note in its column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// When it has to be hit, in milliseconds.
    pub time: f64,
    /// The same as `time` if it isn't held.
    pub end: f64,
    /// From the left, starting with 0.
    pub column: i32,
    /// Whether it is held.
    pub held: bool,
}

/// The notes as they are played.
pub(super) struct Board {
    /// The number of columns.
    pub keys: i32,
    /// Sorted by time.
    pub notes: Vec<Note>,
}

impl Board {
    /// Turns the objects of a map into notes, and applies the mods that move them.
    pub fn new(map: &Beatmap, mods: &Mods) -> Self {
        let keys = keys(map, mods);
        let mut maker = Maker::new(map, keys);
        for object in &map.objects {
            maker.add(object);
        }
        let mut board = Self { keys, notes: maker.notes };
        board.sort();
        if mods.has(Mod::HoldOff) {
            // At the same time, those that were held come last.
            board.notes.sort_by_key(|note| note.held);
            board.sort();
            for note in &mut board.notes {
                (note.end, note.held) = (note.time, false);
            }
        }
        if mods.has(Mod::Invert) {
            board.invert(map);
        }
        if mods.has(Mod::Mirror) {
            for note in &mut board.notes {
                note.column = keys - 1 - note.column;
            }
        }
        board
    }

    /// Sorts by time. Notes at the same time stay in their order.
    fn sort(&mut self) {
        self.notes.sort_by(|a, b| a.time.total_cmp(&b.time));
    }

    /// Holds every column where it was free, and the other way round.
    fn invert(&mut self, map: &Beatmap) {
        let mut order: Vec<i32> = Vec::new();
        for note in &self.notes {
            if !order.contains(&note.column) {
                order.push(note.column);
            }
        }
        let mut notes = Vec::with_capacity(self.notes.len());
        for column in order {
            let times: Vec<f64> = self.notes.iter().filter(|note| note.column == column).map(|note| note.time).collect();
            for pair in times.windows(2) {
                let length = pair[1] - pair[0];
                let length = (length / 2.0).max(length - map.timing.beat_at(pair[1]).length / 4.0);
                notes.push(Note { time: pair[0], end: pair[0] + length, column, held: true });
            }
        }
        self.notes = notes;
        self.sort();
    }
}

/// How many columns a map has.
pub(super) fn keys(map: &Beatmap, mods: &Mods) -> i32 {
    let cs = f64::from(map.settings.cs).round_ties_even() as i32;
    if map.mode == Mode::Mania {
        // More than ten keys are two halves with the same number of keys.
        return if cs > 10 { cs / 2 * 2 } else { cs.max(1) };
    }
    let keys = mods.keys().map_or_else(|| usual_keys(map, cs), |keys| keys as i32);
    if mods.has(Mod::DualStages) { keys * 2 } else { keys }
}

/// How many columns a map for osu! gets.
fn usual_keys(map: &Beatmap, cs: i32) -> i32 {
    let od = f64::from(map.settings.od).round_ties_even() as i32;
    if !map.objects.is_empty() {
        let long = map.objects.iter().filter(|object| object.lasts()).count();
        let share = long as f64 / map.objects.len() as f64;
        if share < 0.2 {
            return 7;
        }
        if share < 0.3 || cs >= 5 {
            return if od > 5 { 7 } else { 6 };
        }
        if share > 0.6 {
            return if od > 4 { 5 } else { 4 };
        }
    }
    (od + 1).clamp(4, 7)
}

/// The bit that stands for a column.
fn bit(column: i32) -> u32 {
    1 << column
}

/// Lowers chances that are higher than allowed.
fn limit(chances: &mut [f64], most: &[f64]) {
    for (chance, most) in chances.iter_mut().zip(most) {
        *chance = chance.min(*most);
    }
}

/// The notes that the last object became.
#[derive(Clone, Copy, Default)]
struct Row {
    /// One bit for every column with a note.
    taken: u32,
    notes: usize,
    first: i32,
}

/// How a circle may be placed.
#[derive(Clone, Copy, Default)]
struct Style {
    /// Never where the last row was.
    fresh: bool,
    /// Always where the last row was.
    stay: bool,
    one: bool,
    fewer: bool,
    /// Next to the last note, to the right or to the left.
    stair: Option<bool>,
    /// On the other side of the last note.
    cycle: bool,
    /// The last row the other way round.
    turn: bool,
    /// The same on both halves.
    twins: bool,
    /// All next to each other.
    close: bool,
}

/// Makes notes out of the objects of a map.
struct Maker<'a> {
    map: &'a Beatmap,
    keys: i32,
    /// With eight keys the first column is special.
    first: i32,
    /// How full of objects the map is.
    crowd: f64,
    dice: Dice,
    notes: Vec<Note>,
    last: Row,
    last_time: f64,
    last_at: Point,
    /// Whether stairs go to the right.
    stairs_right: bool,
    /// The last seven times.
    times: Vec<f64>,
    /// How far they are apart.
    spacing: f64,
}

impl<'a> Maker<'a> {
    /// Everything that has to be known before the first object. The seed comes from the settings of the map.
    fn new(map: &'a Beatmap, keys: i32) -> Self {
        let set = &map.settings;
        let seed = f64::from(set.hp + set.cs).round_ties_even() as i32 * 20
            + (f64::from(set.od) * 41.2) as i32
            + f64::from(set.ar).round_ties_even() as i32;
        let (start, end) = (map.objects.first().map_or(0.0, |one| one.time), map.objects.last().map_or(0.0, |one| one.time));
        let pauses: f64 = map.breaks.iter().map(|pause| pause.end - pause.start).sum();
        let drain = match ((end - start - pauses) / 1000.0) as i32 {
            0 => 10_000,
            seconds => seconds,
        };
        let settings = f64::from(set.hp + set.ar.clamp(4.0, 7.0));
        let crowd = (settings / 1.5 + map.objects.len() as f64 / f64::from(drain) * 9.0) / 38.0 * 5.0 / 1.15;
        Self {
            map,
            keys,
            first: i32::from(keys == 8),
            crowd: crowd.min(12.0),
            dice: Dice::new(seed),
            notes: Vec::with_capacity(map.objects.len()),
            last: Row::default(),
            last_time: 0.0,
            last_at: Point::default(),
            stairs_right: true,
            times: Vec::with_capacity(8),
            spacing: f64::from(i32::MAX),
        }
    }

    /// Turns one object into notes.
    fn add(&mut self, object: &HitObject) {
        let made = self.map.mode == Mode::Mania;
        match &object.kind {
            Kind::Circle if !made => {
                self.seen(object.time);
                self.circle(object);
                self.at(object.time, object.at);
            }
            Kind::Slider(slider) if !made => self.slider(object, slider),
            Kind::Spinner(_) => self.spinner(object),
            _ => {
                let (column, end) = (self.column(object.at.x, false), object.end());
                self.notes.push(Note { time: object.time, end, column, held: object.lasts() });
                self.at(end, object.at);
                if matches!(object.kind, Kind::Hold(_)) {
                    self.seen(end);
                }
            }
        }
    }

    /// Remembers when and where the last object was.
    fn at(&mut self, time: f64, at: Point) {
        (self.last_time, self.last_at) = (time, at);
    }

    /// Remembers a time and works out how close the last ones were together.
    fn seen(&mut self, time: f64) {
        if self.times.len() == 7 {
            self.times.remove(0);
        }
        self.times.push(time);
        if self.times.len() > 1 {
            self.spacing = (time - self.times[0]) / self.times.len() as f64;
        }
    }

    /// The column at a place of the playfield. `special` leaves out the first of eight.
    fn column(&self, x: f32, special: bool) -> i32 {
        let first = if special { self.first } else { 0 };
        let keys = self.keys - first;
        ((x / (512.0 / keys as f32)).floor() as i32).clamp(0, keys - 1) + first
    }

    /// A random column.
    fn any_column(&mut self) -> i32 {
        self.column_below(self.keys)
    }

    /// A random column before `end`.
    fn column_below(&mut self, end: i32) -> i32 {
        self.dice.range(f64::from(self.first), f64::from(end))
    }

    /// Stays at a column if it is free, or else throws the dice until one is.
    fn free(&mut self, column: i32, end: i32, taken: u32) -> i32 {
        self.free_or(column, end, taken, |maker, _| maker.column_below(end))
    }

    /// Goes from column to column with `next`, until one isn't taken.
    fn free_or(&mut self, mut column: i32, end: i32, taken: u32, next: impl Fn(&mut Self, i32) -> i32) -> i32 {
        // Without any free column osu! can't play the map at all.
        if (self.first..end).any(|one| taken & bit(one) == 0) {
            while taken & bit(column) != 0 {
                column = next(self, column);
            }
        }
        column
    }

    /// Throws the dice for a number of notes. The chances are those for two, three and so on.
    fn how_many(&mut self, chances: &[f64]) -> i32 {
        let value = self.dice.part();
        chances.iter().rposition(|chance| value >= 1.0 - chance).map_or(1, |i| i as i32 + 2)
    }

    /// Adds a note. Gives back the bit of its column.
    fn put(&mut self, time: f64, end: f64, column: i32) -> u32 {
        self.notes.push(Note { time, end, column, held: time != end });
        bit(column)
    }

    /// What the next object has to know about these notes.
    fn row(&self, notes: &[Note]) -> Row {
        Row {
            taken: notes.iter().fold(0, |taken, note| taken | bit(note.column)),
            notes: notes.len(),
            first: notes.first().map_or(0, |note| note.column),
        }
    }

    /// Chooses how a circle is placed, by its distance to the last one, and places it.
    fn circle(&mut self, object: &HitObject) {
        let gap = object.time - self.last_time;
        let near = object.at.distance(self.last_at) < 20.0;
        let beat = self.map.timing.beat_at(object.time).length;
        let mut style = Style::default();
        match gap {
            _ if gap <= 80.0 => (style.fresh, style.one) = (true, true),
            _ if gap <= 95.0 => (style.fresh, style.one, style.stair) = (true, true, Some(self.stairs_right)),
            _ if gap <= 105.0 => (style.fresh, style.fewer) = (true, true),
            _ if gap <= 125.0 => style.fresh = true,
            _ if gap <= 135.0 && near => (style.cycle, style.one) = (true, true),
            _ if gap <= 150.0 && near => (style.stay, style.fewer) = (true, true),
            _ if near && self.spacing >= beat / 2.5 => (style.turn, style.fewer) = (true, true),
            _ if self.spacing < beat / 2.5 || self.map.timing.effect_at(object.time).kiai => {}
            _ => style.fewer = true,
        }
        if !style.one {
            style.twins = object.sound.has(Sound::FINISH) && self.keys != 8;
            style.close = !style.twins && object.sound.has(Sound::CLAP);
        }
        let start = self.notes.len();
        self.place(object, style);
        for note in &self.notes[start..] {
            match style.stair {
                Some(true) if note.column == self.keys - 1 => self.stairs_right = false,
                Some(false) if note.column == self.first => self.stairs_right = true,
                _ => {}
            }
        }
        self.last = self.row(&self.notes[start..]);
    }

    /// Places a circle in a given style.
    fn place(&mut self, object: &HitObject, style: Style) {
        let (time, keys, first, last) = (object.time, self.keys, self.first, self.last);
        let mirrored = |column: i32| first + keys - column - 1;
        if keys == 1 {
            self.put(time, time, 0);
        } else if (style.turn || style.stay) && last.notes > 0 {
            for column in (first..keys).filter(|column| last.taken & bit(*column) != 0) {
                self.put(time, time, if style.turn { mirrored(column) } else { column });
            }
        } else if style.cycle && last.notes == 1 && (keys != 8 || last.first != 0) && (keys % 2 == 0 || last.first != keys / 2) {
            self.put(time, time, mirrored(last.first));
        } else if let (Some(right), 1) = (style.stair, last.notes) {
            let column = match last.first + if right { 1 } else { -1 } {
                column if right && column == keys => first,
                column if !right && column == first - 1 => keys - 1,
                column => column,
            };
            self.put(time, time, column);
        } else if style.one {
            self.scatter(object, style, 1);
        } else if style.twins {
            let chances = if self.crowd > 6.5 {
                [0.38, 0.12]
            } else if self.crowd > 4.0 {
                [0.17, 0.0]
            } else {
                [0.0, 0.0]
            };
            self.twins(object, style, chances);
        } else {
            let chances = match (self.crowd, style.fewer) {
                (crowd, true) if crowd > 6.5 => [0.78, 0.42],
                (crowd, false) if crowd > 6.5 => [1.0, 0.62],
                (crowd, true) if crowd > 4.0 => [0.35, 0.08],
                (crowd, false) if crowd > 4.0 => [0.52, 0.15],
                (crowd, true) if crowd > 2.0 => [0.18, 0.0],
                (crowd, false) if crowd > 2.0 => [0.45, 0.0],
                _ => [0.0, 0.0],
            };
            self.chord(object, style, [chances[0], chances[1], 0.0, 0.0]);
        }
    }

    /// Places a number of notes at the same time, in random columns or next to each other.
    fn scatter(&mut self, object: &HitObject, style: Style, mut count: i32) {
        let mut taken = 0;
        if style.fresh {
            taken = self.last.taken;
            count = count.min(self.keys - self.first - taken.count_ones() as i32);
        }
        let mut column = self.column(object.at.x, true);
        for _ in 0..count {
            column = self.free_or(column, self.keys, taken, |maker, column| match style.close {
                true if column + 1 == maker.keys => maker.first,
                true => column + 1,
                false => maker.any_column(),
            });
            taken |= self.put(object.time, object.time, column);
        }
    }

    /// Places a random number of notes. The chances are those for two, three, four and five.
    fn chord(&mut self, object: &HitObject, style: Style, mut chances: [f64; 4]) {
        limit(
            &mut chances,
            match self.keys {
                2 => &[0.0, 0.0, 0.0, 0.0],
                3 => &[0.1, 0.0, 0.0, 0.0],
                4 => &[0.23, 0.04, 0.0, 0.0],
                5 => &[1.0, 0.15, 0.03, 0.0],
                _ => &[],
            },
        );
        if object.sound.has(Sound::CLAP) {
            chances[0] = 1.0;
        }
        let count = self.how_many(&chances);
        self.scatter(object, style, count);
        if self.first > 0 && object.sound.has(Sound::CLAP) && object.sound.has(Sound::FINISH) {
            self.put(object.time, object.time, 0);
        }
    }

    /// Places notes that look the same from the left and from the right. The chances are those for two and three on
    /// each side.
    fn twins(&mut self, object: &HitObject, style: Style, [two, three]: [f64; 2]) {
        if style.fresh {
            return self.chord(object, style, [0.5 + two / 2.0, two, (two + three) / 2.0, three]);
        }
        let (centre, two, three) = match self.keys {
            2 => (0.0, 0.0, 0.0),
            3 => (0.03, 0.0, 0.0),
            4 => (0.0, 1.0 - ((1.0 - two) * 2.0).max(0.8), 0.0),
            5 => (0.03, two, 0.0),
            6 => (0.0, 1.0 - ((1.0 - two) * 2.0).max(0.5), 1.0 - ((1.0 - three) * 2.0).max(0.85)),
            _ => (0.12, two, three),
        };
        let middle = self.dice.part();
        let count = self.how_many(&[two.clamp(0.0, 1.0), three.clamp(0.0, 1.0)]);
        let half = self.keys / 2;
        let mut column = self.column_below(half);
        let mut taken = 0;
        for _ in 0..count {
            column = self.free(column, half, taken);
            taken |= self.put(object.time, object.time, column);
            taken |= self.put(object.time, object.time, self.keys - column - 1);
        }
        if self.keys % 2 != 0 && count != 3 && middle > 1.0 - centre {
            self.put(object.time, object.time, half);
        }
    }

    /// Turns a spinner into one note, which is held if there is enough time.
    fn spinner(&mut self, object: &HitObject) {
        let end = object.end();
        let whole = f64::from(end as i32);
        let length = whole - object.time;
        let column = if self.keys == 8 && object.sound.has(Sound::FINISH) && length < 1000.0 {
            0
        } else {
            let full = self.last.taken.count_ones() as i32 == self.keys;
            let start = self.any_column();
            self.free(start, self.keys, if full { 0 } else { self.last.taken })
        };
        let held = length >= 100.0;
        self.notes.push(Note { time: object.time, end: if held { object.time + length } else { object.time }, column, held });
        self.at(end, Point::new(256.0, 192.0));
        self.seen(end);
    }

    /// Turns a slider into notes.
    fn slider(&mut self, object: &HitObject, slider: &Slider) {
        let spans = slider.spans() as i32;
        let beat = slowed_beat(slider, self.map.timing.beat_at(object.time).length, 10_000.0);
        let start = object.time.round_ties_even() as i32;
        let length = slider.path.wanted().unwrap_or(0.0) * beat * f64::from(spans) * 0.01 / self.map.settings.slider_speed;
        let end = (f64::from(start) + length).floor() as i32;
        let drag = Drag { object, start, end, spans, step: end.wrapping_sub(start) / spans };
        let before = self.notes.len();
        self.stream(&drag);
        let new = &mut self.notes[before..];
        // What is still held at the end comes last, and only that counts for the next object.
        let over = |note: &Note| note.end.round_ties_even() as i32 == end;
        if new.len() != 1 {
            new.sort_by_key(over);
        }
        let last = if new.len() == 1 { before } else { before + new.partition_point(|note| !over(note)) };
        self.last = self.row(&self.notes[last..]);
        for i in 0..=spans {
            let time = object.time + f64::from(drag.step) * f64::from(i);
            self.at(time, object.at);
            self.seen(time);
        }
    }

    /// Chooses a pattern for a slider, by how fast it turns around and how full the map is.
    fn stream(&mut self, drag: &Drag) {
        let fewer = !self.map.timing.effect_at(drag.object.time).kiai;
        if self.keys == 1 {
            self.put(f64::from(drag.start), f64::from(drag.end), 0);
        } else if drag.spans == 1 {
            if drag.step <= 110 {
                return self.trill(drag, if drag.step < 80 { 1 } else { 2 });
            }
            let chances = match (self.crowd, fewer) {
                (crowd, true) if crowd > 6.5 => [0.78, 0.3, 0.0],
                (crowd, false) if crowd > 6.5 => [0.85, 0.36, 0.03],
                (crowd, true) if crowd > 4.0 => [0.43, 0.08, 0.0],
                (crowd, false) if crowd > 4.0 => [0.56, 0.18, 0.0],
                (crowd, true) if crowd > 2.5 => [0.3, 0.0, 0.0],
                (crowd, false) if crowd > 2.5 => [0.37, 0.08, 0.0],
                (_, true) => [0.17, 0.0, 0.0],
                (_, false) => [0.27, 0.0, 0.0],
            };
            self.held_chord(drag, fewer, chances);
        } else {
            match drag.step {
                ..=90 => self.hold(drag, 1),
                91..=120 => self.trill(drag, drag.spans + 1),
                121..=160 => self.stairs(drag),
                161..=200 if self.crowd > 3.0 => self.pairs(drag),
                _ if drag.end - drag.start >= 4000 => self.held_chord(drag, fewer, [0.23, 0.0, 0.0]),
                step if step > 400 && drag.spans < self.keys - 1 - self.first => self.tiles(drag),
                _ => self.hold_and_tap(drag),
            }
        }
    }

    /// Held notes from the start to the end.
    fn hold(&mut self, drag: &Drag, count: i32) {
        let room = self.keys - self.first - self.last.taken.count_ones() as i32;
        let mut column = self.any_column();
        let mut taken = 0;
        for i in 0..count {
            let avoid = if i < room { self.last.taken } else { 0 };
            column = self.free(column, self.keys, taken | avoid);
            taken |= self.put(f64::from(drag.start), f64::from(drag.end), column);
        }
    }

    /// Holds a random number of notes. The chances are those for two, three and four.
    fn held_chord(&mut self, drag: &Drag, fewer: bool, mut chances: [f64; 3]) {
        limit(
            &mut chances,
            match self.keys {
                2 => &[0.0, 0.0, 0.0],
                3 => &[0.1, 0.0, 0.0],
                4 => &[0.3, 0.04, 0.0],
                5 => &[0.34, 0.1, 0.03],
                _ => &[],
            },
        );
        let loud = Sound::CLAP | Sound::FINISH;
        if !fewer && (drag.object.sound.has(loud) || drag.sound_at(drag.start).has(loud)) {
            chances[0] = 1.0;
        }
        let count = self.how_many(&chances);
        self.hold(drag, count);
    }

    /// Single notes, never two in a row in the same column.
    fn trill(&mut self, drag: &Drag, count: i32) {
        let start = self.column(drag.object.at.x, true);
        let mut column = self.free(start, self.keys, self.last.taken);
        for i in 0..count {
            self.tap(drag, i, column);
            column = self.free(column, self.keys, bit(column));
        }
    }

    /// Adds a short note where a span of the slider starts.
    fn tap(&mut self, drag: &Drag, step: i32, column: i32) -> u32 {
        let time = f64::from(drag.time(step));
        self.put(time, time, column)
    }

    /// Single notes that go up and down between the outer columns.
    fn stairs(&mut self, drag: &Drag) {
        let mut column = self.column(drag.object.at.x, true);
        let mut right = self.dice.part() > 0.5;
        for i in 0..=drag.spans {
            self.tap(drag, i, column);
            if right && column >= self.keys - 1 || !right && column <= self.first {
                right = !right;
            }
            column += if right { 1 } else { -1 };
        }
    }

    /// Two notes at once, always the same number of columns apart.
    fn pairs(&mut self, drag: &Drag) {
        let usual = i32::from((4..=8).contains(&self.keys));
        let apart = self.dice.range(1.0, f64::from(self.keys - usual));
        let mut column = self.column(drag.object.at.x, true);
        for i in 0..=drag.spans {
            self.tap(drag, i, column);
            column += apart;
            if column >= self.keys - self.first {
                column += usual - self.keys - self.first;
            }
            column += self.first;
            if self.keys > 2 {
                self.tap(drag, i, column);
            }
            column = self.any_column();
        }
    }

    /// Held notes that start one after the other and end together.
    fn tiles(&mut self, drag: &Drag) {
        let mut column = self.column(drag.object.at.x, true);
        let mut taken = 0;
        for i in 0..drag.spans.min(self.keys) {
            column = self.free(column, self.keys, taken);
            taken |= self.put(f64::from(drag.time(i)), f64::from(drag.time(drag.spans)), column);
        }
    }

    /// One held note, and short ones next to it.
    fn hold_and_tap(&mut self, drag: &Drag) {
        let hold = self.column(drag.object.at.x, true);
        self.put(f64::from(drag.start), f64::from(drag.end), hold);
        let mut column = self.any_column();
        let few = self.keys < 6;
        let count = match self.crowd {
            crowd if crowd > 6.5 => self.how_many(&[0.63]),
            crowd if crowd > 4.0 => self.how_many(&[if few { 0.12 } else { 0.45 }]),
            crowd if crowd > 2.5 => self.how_many(&[if few { 0.0 } else { 0.24 }]),
            _ => 0,
        };
        let count = count.min(self.keys - 1);
        let quiet = !drag.sound_at(drag.start).has(Sound::WHISTLE | Sound::FINISH | Sound::CLAP);
        for i in 0..=drag.spans {
            if quiet && drag.time(i) == drag.start {
                continue;
            }
            let mut taken = bit(hold);
            for _ in 0..count {
                column = self.free(column, self.keys, taken);
                taken |= self.tap(drag, i, column);
            }
        }
    }
}

/// A slider that becomes notes. All its times are whole milliseconds.
struct Drag<'a> {
    object: &'a HitObject,
    start: i32,
    end: i32,
    spans: i32,
    step: i32,
}

impl Drag<'_> {
    /// When a span starts. The number after the last span is the end.
    fn time(&self, step: i32) -> i32 {
        self.start.wrapping_add(self.step.wrapping_mul(step))
    }

    /// What is heard at a time.
    fn sound_at(&self, time: i32) -> &Sound {
        let index = if self.step == 0 { 0 } else { time.wrapping_sub(self.start) / self.step };
        self.object.sound_at(index as usize)
    }
}
