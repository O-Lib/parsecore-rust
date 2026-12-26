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

//! Beatmaps: what is in an `.osu` file.

mod read;
mod timing;
mod write;

use std::{fmt, path::Path as FilePath, str::FromStr};

pub use timing::{Bank, Beat, Effect, SoundSet, Speed, Timing};

pub(crate) use timing::{last_at, put};

use crate::{math::Point, path::Path};

/// The four ways to play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// osu!
    #[default]
    Osu,
    /// osu!taiko
    Taiko,
    /// osu!catch
    Catch,
    /// osu!mania
    Mania,
}

impl Mode {
    /// All of them, in the order of their numbers.
    pub const ALL: [Self; 4] = [Self::Osu, Self::Taiko, Self::Catch, Self::Mania];

    /// The mode with this number, from 0 to 3.
    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL.get(usize::from(number)).copied()
    }
}

/// The settings that make a map easy or hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// How fast life drains.
    pub hp: f32,
    /// How big circles are. In mania it is the number of keys.
    pub cs: f32,
    /// How exactly notes have to be hit.
    pub od: f32,
    /// How early notes appear.
    pub ar: f32,
    /// The speed of sliders, in hundreds of pixels per beat.
    pub slider_speed: f64,
    /// Slider ticks per beat.
    pub tick_rate: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { hp: 5.0, cs: 5.0, od: 5.0, ar: 5.0, slider_speed: 1.4, tick_rate: 1.0 }
    }
}

/// Names and where the map comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    /// The title in Latin letters.
    pub title: String,
    /// The title in its own script.
    pub title_unicode: String,
    /// The artist in Latin letters.
    pub artist: String,
    /// The artist in its own script.
    pub artist_unicode: String,
    /// Who made the map.
    pub creator: String,
    /// The name of the difficulty.
    pub version: String,
    /// What the song is from.
    pub source: String,
    /// Words that help to find the map.
    pub tags: String,
    /// The number of the map on the website, or -1.
    pub map_id: i32,
    /// The number of its set on the website, or -1.
    pub set_id: i32,
    /// The file with the song.
    pub audio: String,
    /// The file with the picture behind it.
    pub background: String,
}

/// Settings that change nothing about stars or pp.
#[derive(Clone, Debug, PartialEq)]
pub struct Extras {
    /// How long it is quiet before the song starts, in milliseconds.
    pub audio_lead_in: i32,
    /// Where the preview starts, in milliseconds. -1 for the usual place.
    pub preview_time: i32,
    /// Black bars in breaks.
    pub letterbox: bool,
    /// The first column of a mania map is a special one.
    pub special_style: bool,
    /// The storyboard is made for wide screens.
    pub widescreen: bool,
    /// Warns of flashing lights.
    pub epilepsy_warning: bool,
    /// Hit sounds change with the speed of the music.
    pub samples_match_rate: bool,
    /// The countdown before the first object: 0 none, 1 normal, 2 half as fast, 3 twice as fast.
    pub countdown: i32,
    /// How many beats earlier the countdown starts.
    pub countdown_offset: i32,
    /// Marked times in the editor, in milliseconds.
    pub bookmarks: Vec<i32>,
    /// Slider speeds that the editor offers.
    pub velocity_presets: Vec<f64>,
    /// How far apart the editor places objects.
    pub distance_spacing: f64,
    /// Into how many parts the editor cuts a beat.
    pub beat_divisor: i32,
    /// The size of the grid in the editor.
    pub grid_size: i32,
    /// How large the timeline of the editor is.
    pub timeline_zoom: f64,
    /// The bank of sounds that don't name one.
    pub default_bank: Bank,
    /// The volume of sounds that don't name one.
    pub default_volume: i32,
}

impl Default for Extras {
    fn default() -> Self {
        Self {
            audio_lead_in: 0,
            preview_time: -1,
            letterbox: false,
            special_style: false,
            widescreen: false,
            epilepsy_warning: false,
            samples_match_rate: false,
            countdown: 0,
            countdown_offset: 0,
            bookmarks: Vec::new(),
            velocity_presets: vec![0.75, 1.0, 1.5],
            distance_spacing: 1.0,
            beat_divisor: 4,
            grid_size: 0,
            timeline_zoom: 1.0,
            default_bank: Bank::Normal,
            default_volume: 100,
        }
    }
}

/// A pause without objects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Break {
    /// When it starts, in milliseconds.
    pub start: f64,
    /// When it ends, in milliseconds.
    pub end: f64,
}

impl Break {
    /// Only breaks of at least 650 milliseconds are shown.
    pub fn counts(&self) -> bool {
        self.end - self.start >= 650.0
    }
}

/// What is heard when an object is hit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sound {
    /// 1 normal, 2 whistle, 4 finish, 8 clap, added up.
    pub bits: u8,
    /// The bank of the normal sound.
    pub bank: Bank,
    /// The bank of whistle, finish and clap.
    pub addition: Bank,
    /// The number of the own sounds of the map, 0 for whatever is set at this time.
    pub index: i32,
    /// 0 for whatever is set at this time.
    pub volume: i32,
    /// A file that is played instead of the normal sound.
    pub file: Option<Box<str>>,
}

impl Sound {
    /// The bit of a whistle.
    pub(crate) const WHISTLE: u8 = 2;
    /// The bit of a finish.
    pub(crate) const FINISH: u8 = 4;
    /// The bit of a clap.
    pub(crate) const CLAP: u8 = 8;

    /// Whether at least one of these bits is set.
    pub(crate) fn has(&self, bit: u8) -> bool {
        self.bits & bit != 0
    }
}

/// The parts of an object that only sliders have.
#[derive(Clone, Debug, PartialEq)]
pub struct Slider {
    /// The way it takes, relative to the head.
    pub path: Path,
    /// How often it turns around.
    pub repeats: u32,
    /// The slider speed at its head, from 0.1 to 10.
    pub velocity: f64,
    /// Whether it has ticks.
    pub ticks: bool,
    /// Pixels per millisecond.
    pub pace: f64,
    /// The sounds of the head, every repeat and the tail. Those that are missing at the end sound like the object.
    pub sounds: Vec<Sound>,
}

impl Slider {
    /// How often it is slid along.
    pub fn spans(&self) -> u32 {
        self.repeats + 1
    }

    /// How long all of it takes, in milliseconds.
    pub fn duration(&self) -> f64 {
        f64::from(self.spans()) * self.path.length() / self.pace
    }
}

/// What kind of object it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A circle.
    Circle,
    /// A slider.
    Slider(Box<Slider>),
    /// A spinner with its length in milliseconds.
    Spinner(f64),
    /// A long note of osu!mania with its length in milliseconds.
    Hold(f64),
}

/// One object of a map.
#[derive(Clone, Debug, PartialEq)]
pub struct HitObject {
    /// When it has to be hit, in milliseconds.
    pub time: f64,
    /// Where it is, on a playfield of 512 by 384.
    pub at: Point,
    /// What it is.
    pub kind: Kind,
    /// Starts a new combo.
    pub new_combo: bool,
    /// How many combo colours are left out.
    pub skip_colours: u8,
    /// What is heard.
    pub sound: Sound,
}

impl HitObject {
    /// When it is over, in milliseconds.
    pub fn end(&self) -> f64 {
        self.time
            + match &self.kind {
                Kind::Circle => return self.time,
                Kind::Slider(slider) => slider.duration(),
                Kind::Spinner(length) | Kind::Hold(length) => *length,
            }
    }

    /// What is heard at the head of a slider (0), at its repeats and at its tail.
    pub fn sound_at(&self, node: usize) -> &Sound {
        match &self.kind {
            Kind::Slider(slider) => slider.sounds.get(node).unwrap_or(&self.sound),
            _ => &self.sound,
        }
    }

    /// Whether it has a length, like everything but circles.
    pub(crate) fn lasts(&self) -> bool {
        !matches!(self.kind, Kind::Circle)
    }
}

/// A beatmap.
#[derive(Clone, Debug, PartialEq)]
pub struct Beatmap {
    /// The version of the file format.
    pub format: i32,
    /// The mode it was made for.
    pub mode: Mode,
    /// How far apart in time circles still stack, from 0 to 1.
    pub stack_leniency: f32,
    /// Names and where it comes from.
    pub metadata: Metadata,
    /// How hard it is.
    pub settings: Settings,
    /// Everything else in the head of the file.
    pub extras: Extras,
    /// Combo colours as red, green and blue.
    pub colours: Vec<[u8; 3]>,
    /// Other colours by their name in the file, like `SliderBorder`.
    pub named_colours: Vec<(String, [u8; 3])>,
    /// Pauses.
    pub breaks: Vec<Break>,
    /// The lines of the storyboard, just as they are in the file.
    pub storyboard: String,
    /// Everything that changes over time.
    pub timing: Timing,
    /// The objects, sorted by time.
    pub objects: Vec<HitObject>,
}

impl Default for Beatmap {
    fn default() -> Self {
        Self {
            format: 14,
            mode: Mode::Osu,
            stack_leniency: 0.7,
            metadata: Metadata { map_id: -1, set_id: -1, ..Metadata::default() },
            settings: Settings::default(),
            extras: Extras::default(),
            colours: Vec::new(),
            named_colours: Vec::new(),
            breaks: Vec::new(),
            storyboard: String::new(),
            timing: Timing::default(),
            objects: Vec::new(),
        }
    }
}

impl Beatmap {
    /// When the last object is over.
    pub(crate) fn end(&self) -> f64 {
        self.objects.iter().map(HitObject::end).fold(f64::MIN, f64::max)
    }

    /// Reads an `.osu` file.
    pub fn from_path(path: impl AsRef<FilePath>) -> std::io::Result<Self> {
        Ok(Self::from_bytes(&std::fs::read(path)?))
    }

    /// Reads the content of an `.osu` file.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self::from_text(&String::from_utf8_lossy(bytes))
    }

    /// Reads the text of an `.osu` file. Lines that make no sense are left out, just like osu! does.
    pub fn from_text(text: &str) -> Self {
        read::read(text)
    }

    /// Writes the map as the text of an `.osu` file.
    pub fn to_text(&self) -> String {
        write::write(self)
    }

    /// The length of a beat that is heard for most of the map, in milliseconds.
    pub fn main_beat(&self) -> f64 {
        let beats = &self.timing.beats;
        let Some(last_beat) = beats.last() else { return 0.0 };
        let last = if self.objects.is_empty() { last_beat.time } else { self.end() };
        let mut all: Vec<(f64, f64)> = Vec::new();
        for (i, beat) in beats.iter().enumerate() {
            let start = if i == 0 { 0.0 } else { beat.time };
            let heard = if beat.time > last { 0.0 } else { beats.get(i + 1).map_or(last, |next| next.time) - start };
            let length = (beat.length * 1000.0).round_ties_even() / 1000.0;
            match all.iter_mut().find(|(known, _)| *known == length) {
                Some((_, time)) => *time += heard,
                None => all.push((length, heard)),
            }
        }
        let mut most = all[0];
        for one in all {
            if one.1 > most.1 {
                most = one;
            }
        }
        let lengths = beats.iter().map(|beat| beat.length);
        most.0.max(lengths.clone().fold(f64::INFINITY, f64::min)).min(lengths.fold(0.0, f64::max))
    }

    /// Whether the map is so extreme that rating it could take seconds and gigabytes: longer than a day, or with
    /// more than 100,000 objects or a million slider parts. No map that is meant to be played is like that.
    /// Ask this first if strangers can send you maps.
    pub fn is_extreme(&self) -> bool {
        // No path is longer than the map asks for, and that is known without drawing any.
        let at_most = |path: &Path| path.wanted().map_or_else(|| path.length(), |wanted| wanted.max(0.0));
        self.is_too_much(at_most) && self.is_too_much(Path::length)
    }

    /// Whether there is too much in the map if its sliders are this long.
    fn is_too_much(&self, length_of: impl Fn(&Path) -> f64) -> bool {
        const DAY: f64 = 24.0 * 60.0 * 60.0 * 1000.0;
        let start = self.objects.first().map_or(0.0, |object| object.time);
        let (mut parts, mut too_late) = (0.0, start.abs() > DAY);
        for object in &self.objects {
            let duration = match &object.kind {
                Kind::Circle => 0.0,
                Kind::Slider(slider) => {
                    let (length, spans) = (length_of(&slider.path), f64::from(slider.spans()));
                    let beat = self.timing.beat_at(object.time).length;
                    let ticks = length / (slider.pace * beat / self.settings.tick_rate);
                    let duration = spans * length / slider.pace;
                    parts += spans * (1.0 + ticks + duration / spans / 50.0);
                    duration
                }
                Kind::Spinner(length) | Kind::Hold(length) => *length,
            };
            too_late |= (object.time + duration - start.min(0.0)).abs() > DAY;
        }
        too_late || self.objects.len() > 100_000 || parts > 1e6
    }

    /// How many circles, sliders, and spinners or long notes there are.
    pub fn counts(&self) -> [usize; 3] {
        let mut counts = [0; 3];
        for object in &self.objects {
            counts[match object.kind {
                Kind::Circle => 0,
                Kind::Slider(_) => 1,
                Kind::Spinner(_) | Kind::Hold(_) => 2,
            }] += 1;
        }
        counts
    }
}

impl FromStr for Beatmap {
    type Err = std::convert::Infallible;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self::from_text(text))
    }
}

/// The file format, the same as [`Beatmap::to_text`].
impl fmt::Display for Beatmap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_text())
    }
}
