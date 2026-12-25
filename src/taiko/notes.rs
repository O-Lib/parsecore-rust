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

//! The drum notes of a map, also of one that was made for osu!.

use crate::{
    map::{Beatmap, Effect, Kind, Mode, Slider, Sound, last_at, put},
    mods::{Mod, Mods},
    osu::slowed_beat,
};

/// Notes scroll this much faster than sliders move.
const FASTER: f64 = 1.4_f32 as f64;

/// What has to be played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drum {
    /// Red.
    Centre,
    /// Blue.
    Rim,
    /// A drum roll with its length.
    Roll(f64),
    /// A swell with its length.
    Swell(f64),
}

/// One note on the drum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// When it has to be hit, in milliseconds.
    pub time: f64,
    /// What has to be played.
    pub drum: Drum,
    /// Big, for both hands.
    pub strong: bool,
    /// Whether it plays a file of its own.
    own_sound: bool,
}

impl Note {
    /// A note that is strong if its sound has a finish.
    fn new(time: f64, drum: Drum, sound: &Sound) -> Self {
        Self { time, drum, strong: sound.has(Sound::FINISH), own_sound: sound.file.is_some() }
    }

    /// A single hit. Claps and whistles are blue.
    fn hit(time: f64, sound: &Sound) -> Self {
        Self::new(time, if sound.has(Sound::CLAP | Sound::WHISTLE) { Drum::Rim } else { Drum::Centre }, sound)
    }

    /// When it is over.
    pub fn end(&self) -> f64 {
        match self.drum {
            Drum::Roll(length) | Drum::Swell(length) => self.time + length,
            _ => self.time,
        }
    }

    /// Whether it is a single hit, and not a drum roll or a swell.
    pub(super) fn is_hit(&self) -> bool {
        matches!(self.drum, Drum::Centre | Drum::Rim)
    }
}

/// The notes, and how fast they scroll.
pub(super) struct Track {
    pub notes: Vec<Note>,
    effects: Vec<Effect>,
}

impl Track {
    /// Turns the objects of a map into notes, and applies the mods that change them.
    pub fn new(map: &Beatmap, mods: &Mods) -> Self {
        let mut track = Self { notes: Vec::with_capacity(map.objects.len()), effects: map.timing.effects.clone() };
        let mut speed = 1.0_f64;
        for object in &map.objects {
            match &object.kind {
                Kind::Circle => track.notes.push(Note::hit(object.time, &object.sound)),
                Kind::Spinner(length) | Kind::Hold(length) => {
                    track.notes.push(Note { strong: false, ..Note::new(object.time, Drum::Swell(*length), &object.sound) });
                }
                Kind::Slider(slider) => {
                    // Here the speed of a slider is the scroll speed of everything after it.
                    if map.mode == Mode::Osu && speed != slider.velocity {
                        speed = slider.velocity;
                        let kiai = track.effect_at(object.time).kiai;
                        put(&mut track.effects, Effect { time: object.time, kiai, scroll: speed });
                    }
                    let (length, spacing) = roll(map, slider, object.time);
                    match spacing {
                        Some(spacing) => {
                            let mut time = object.time;
                            for node in (0..=slider.spans() as usize).cycle() {
                                if time > object.time + length + spacing / 8.0 {
                                    break;
                                }
                                track.notes.push(Note::hit(time, object.sound_at(node)));
                                if spacing <= 1e-7 {
                                    break;
                                }
                                time += spacing;
                            }
                        }
                        None => track.notes.push(Note::new(object.time, Drum::Roll(length), &object.sound)),
                    }
                }
            }
        }
        track.notes.sort_by(|a, b| a.time.total_cmp(&b.time));
        if mods.has(Mod::SimplifiedRhythm) {
            track.simplify(map, mods.simpler);
        }
        if mods.has(Mod::Swap) {
            for note in &mut track.notes {
                note.drum = match note.drum {
                    // osu! leaves a small note red when it has a sound file of its own.
                    Drum::Centre if note.strong || !note.own_sound => Drum::Rim,
                    Drum::Rim => Drum::Centre,
                    other => other,
                };
            }
        }
        track
    }

    /// Kiai and scroll speed at a time.
    pub fn effect_at(&self, time: f64) -> Effect {
        last_at(&self.effects, time).copied().unwrap_or(crate::Timing::USUAL_EFFECT)
    }

    /// Turns fast rhythms into the next slower ones.
    fn simplify(&mut self, map: &Beatmap, [thirds, sixths, eighths]: [bool; 3]) {
        let hits: Vec<usize> = (0..self.notes.len()).filter(|i| self.notes[*i].is_hit()).collect();
        let mut gone = vec![false; self.notes.len()];
        for (on, from, to) in [(eighths, 8, 4.0), (sixths, 6, 4.0), (thirds, 3, 2.0)] {
            if !on {
                continue;
            }
            let mut start = None;
            for i in 1..=hits.len() {
                let same = i < hits.len() && {
                    let time = self.notes[hits[i - 1]].time;
                    snap(map, map.timing.beat_at(time).time + (self.notes[hits[i]].time - time)) == from
                };
                match (start, same) {
                    (None, true) => start = Some(i - 1),
                    (Some(first), false) => {
                        start = None;
                        for j in first..i {
                            if from == 8 {
                                gone[hits[j]] |= (j - first) % 2 == 1;
                            } else if (j - first) % 3 == 1 {
                                gone[hits[j]] = true;
                            } else if (j - first) % 3 == 2 {
                                let start = self.notes[hits[j - 2]].time;
                                let note = &mut self.notes[hits[j]];
                                note.time = start + map.timing.beat_at(note.time).length / to;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut gone = gone.into_iter();
        self.notes.retain(|_| !gone.next().unwrap_or(false));
        let depth = 2 * (self.notes.len().max(1).ilog2() + 1);
        shuffle_sort(&mut self.notes, depth);
    }
}

/// How long a slider is as a drum roll, and how far its notes are apart if it becomes single notes.
fn roll(map: &Beatmap, slider: &Slider, time: f64) -> (f64, Option<f64>) {
    let spans = f64::from(slider.spans());
    let distance = slider.path.wanted().unwrap_or(0.0) * FASTER * spans;
    let beat = map.timing.beat_at(time).length;
    let slowed = slowed_beat(slider, beat, 10000.0);
    let rate = map.settings.tick_rate;
    let pace = 100.0 * (map.settings.slider_speed * FASTER) / rate * rate;
    let length = f64::from((distance / pace * slowed) as i32);
    if map.mode == Mode::Taiko {
        return (length, None);
    }
    let seconds_pace = pace * (1000.0 / slowed);
    let beat = if map.format >= 8 { beat } else { slowed };
    let spacing = (beat / rate).min(length / spans);
    (length, (spacing > 0.0 && distance / seconds_pace * 1000.0 < 2.0 * beat).then_some(spacing))
}

/// The part of a beat that a time is closest to.
fn snap(map: &Beatmap, time: f64) -> u32 {
    let beat = map.timing.beat_at(time);
    let (mut best, mut nearest) = (0, f64::MAX);
    for parts in [1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 16] {
        let length = beat.length / f64::from(parts);
        let snapped = beat.time + ((time - beat.time) / length).round() * length;
        let off = (time - snapped).abs();
        if nearest - 1e-7 > off {
            (best, nearest) = (parts, off);
        }
    }
    best
}

/// Sorts by time, but notes at the same time end up in the order that .NET's sorting leaves them in.
fn shuffle_sort(mut notes: &mut [Note], mut depth: u32) {
    /// Swaps two notes if they are in the wrong order.
    fn order(notes: &mut [Note], a: usize, b: usize) {
        if notes[a].time > notes[b].time {
            notes.swap(a, b);
        }
    }
    while notes.len() > 16 && depth > 0 {
        depth -= 1;
        let last = notes.len() - 1;
        let middle = last / 2;
        order(notes, 0, middle);
        order(notes, 0, last);
        order(notes, middle, last);
        let pivot = notes[middle].time;
        notes.swap(middle, last - 1);
        let (mut left, mut right) = (1, last - 2);
        loop {
            while notes[left].time < pivot {
                left += 1;
            }
            while pivot < notes[right].time {
                right -= 1;
            }
            if left >= right {
                break;
            }
            notes.swap(left, right);
            left += 1;
            right -= 1;
        }
        notes.swap(left, last - 1);
        let (before, after) = notes.split_at_mut(left);
        shuffle_sort(&mut after[1..], depth);
        notes = before;
    }
    if notes.len() == 3 {
        order(notes, 0, 1);
        order(notes, 0, 2);
        order(notes, 1, 2);
    }
    notes.sort_by(|a, b| a.time.total_cmp(&b.time));
}
