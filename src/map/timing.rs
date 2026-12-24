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

//! What a map says about its beats, slider speeds, effects and hit sounds, each in a list of its own.

/// A beat: from here on the music has this tempo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// When it starts, in milliseconds.
    pub time: f64,
    /// The length of one beat, from 6 to 60000 milliseconds.
    pub length: f64,
    /// Beats per bar.
    pub bar: u32,
    /// The first bar line isn't drawn.
    pub hide_line: bool,
}

/// How fast sliders are from here on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed {
    /// When it starts, in milliseconds.
    pub time: f64,
    /// From 0.1 to 10.
    pub velocity: f64,
    /// Whether sliders have ticks.
    pub ticks: bool,
}

/// Kiai time and scroll speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    /// When it starts, in milliseconds.
    pub time: f64,
    /// Whether it is kiai time.
    pub kiai: bool,
    /// How fast notes scroll in taiko and mania, from 0.01 to 10.
    pub scroll: f64,
}

/// Which hit sounds are used from here on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundSet {
    /// When it starts, in milliseconds.
    pub time: f64,
    /// The sound bank.
    pub bank: Bank,
    /// The number of the own sounds of the map, 0 for none.
    pub index: i32,
    /// From 0 to 100.
    pub volume: i32,
}

/// A sound bank.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bank {
    /// Whatever is set at this time.
    #[default]
    Auto,
    /// Normal.
    Normal,
    /// Soft.
    Soft,
    /// Drum.
    Drum,
}

impl Bank {
    /// The bank with this number in a file.
    pub(crate) fn from_number(number: i32) -> Self {
        match number {
            0 => Self::Auto,
            2 => Self::Soft,
            3 => Self::Drum,
            _ => Self::Normal,
        }
    }
}

/// Everything that changes over time, sorted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timing {
    /// Tempo changes.
    pub beats: Vec<Beat>,
    /// Slider speed changes.
    pub speeds: Vec<Speed>,
    /// Kiai and scroll speed changes.
    pub effects: Vec<Effect>,
    /// Hit sound changes.
    pub sounds: Vec<SoundSet>,
}

/// Something that starts at a time.
pub(crate) trait Timed: Copy {
    /// When it starts, in milliseconds.
    fn time(&self) -> f64;
    /// Whether it changes nothing after `before`.
    fn repeats(&self, before: Option<&Self>) -> bool;
}

impl Timed for Beat {
    fn time(&self) -> f64 {
        self.time
    }
    fn repeats(&self, _: Option<&Self>) -> bool {
        false
    }
}

impl Timed for Speed {
    fn time(&self) -> f64 {
        self.time
    }
    fn repeats(&self, before: Option<&Self>) -> bool {
        let before = before.unwrap_or(&Timing::USUAL_SPEED);
        self.velocity == before.velocity && self.ticks == before.ticks
    }
}

impl Timed for Effect {
    fn time(&self) -> f64 {
        self.time
    }
    fn repeats(&self, before: Option<&Self>) -> bool {
        let before = before.unwrap_or(&Timing::USUAL_EFFECT);
        self.kiai == before.kiai && self.scroll == before.scroll
    }
}

impl Timed for SoundSet {
    fn time(&self) -> f64 {
        self.time
    }
    fn repeats(&self, before: Option<&Self>) -> bool {
        before.is_some_and(|before| self.bank == before.bank && self.volume == before.volume && self.index == before.index)
    }
}

/// The last one of a sorted list that has started at a time.
pub(crate) fn last_at<T: Timed>(list: &[T], time: f64) -> Option<&T> {
    list[..list.partition_point(|one| one.time() <= time)].last()
}

/// Puts `new` in its place. One that starts at the same time is replaced, one that changes nothing is left out.
pub(crate) fn put<T: Timed>(list: &mut Vec<T>, new: T) {
    let place = list.partition_point(|one| one.time() <= new.time());
    let before = place.checked_sub(1).map(|place| &list[place]);
    if new.repeats(before) {
        return;
    }
    match before {
        Some(before) if before.time() == new.time() => list[place - 1] = new,
        _ => list.insert(place, new),
    }
}

impl Timing {
    /// What counts before the first speed change.
    pub(crate) const USUAL_SPEED: Speed = Speed { time: 0.0, velocity: 1.0, ticks: true };
    /// What counts before the first effect.
    pub(crate) const USUAL_EFFECT: Effect = Effect { time: 0.0, kiai: false, scroll: 1.0 };
    /// What counts in a map without any tempo: 60 beats per minute.
    const USUAL_BEAT: Beat = Beat { time: 0.0, length: 1000.0, bar: 4, hide_line: false };
    /// What counts in a map without any hit sounds.
    const USUAL_SOUNDS: SoundSet = SoundSet { time: 0.0, bank: Bank::Normal, index: 0, volume: 100 };

    /// The beat at a time. Before the first one it is the first one.
    pub fn beat_at(&self, time: f64) -> &Beat {
        last_at(&self.beats, time).or(self.beats.first()).unwrap_or(&Self::USUAL_BEAT)
    }

    /// The slider speed at a time.
    pub fn speed_at(&self, time: f64) -> &Speed {
        last_at(&self.speeds, time).unwrap_or(&Self::USUAL_SPEED)
    }

    /// Kiai and scroll speed at a time.
    pub fn effect_at(&self, time: f64) -> &Effect {
        last_at(&self.effects, time).unwrap_or(&Self::USUAL_EFFECT)
    }

    /// The hit sounds at a time.
    pub fn sounds_at(&self, time: f64) -> &SoundSet {
        last_at(&self.sounds, time).or(self.sounds.first()).unwrap_or(&Self::USUAL_SOUNDS)
    }

    /// The slowest and the fastest tempo, in beats per minute.
    pub fn bpm(&self) -> (f64, f64) {
        if self.beats.is_empty() {
            return (60.0, 60.0);
        }
        let lengths = self.beats.iter().map(|beat| beat.length);
        (60000.0 / lengths.clone().fold(0.0, f64::max), 60000.0 / lengths.fold(f64::INFINITY, f64::min))
    }
}
