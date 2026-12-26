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

//! Reads `.osu` files in a single pass.

use std::mem::take;

use super::{Bank, Beat, Beatmap, Break, Effect, HitObject, Kind, Mode, Slider, Sound, SoundSet, Speed, Timing, timing::put};
use crate::{
    math::{Point, within},
    path::{Curve, Node, Path},
};

/// From this version on positions may have decimals, and curves aren't corrected any more.
const LAZER: i32 = 128;
/// No number in a file may be larger than this.
const MOST: f64 = 2_147_483_647.0;
/// No position and no slider length may be larger than this.
const FARTHEST: f64 = 131_072.0;

/// The rest of a line is left out when something in it makes no sense.
type Read<T = ()> = Option<T>;

/// The part of the file that a line belongs to.
#[derive(Clone, Copy)]
enum Section {
    General,
    Editor,
    Metadata,
    Difficulty,
    Events,
    TimingPoints,
    Colours,
    HitObjects,
    Other,
}

impl Section {
    /// The section with this name. Unknown ones are read like `General`.
    fn named(name: &str) -> Self {
        match name {
            "Editor" => Self::Editor,
            "Metadata" => Self::Metadata,
            "Difficulty" => Self::Difficulty,
            "Events" => Self::Events,
            "TimingPoints" => Self::TimingPoints,
            "Colours" => Self::Colours,
            "HitObjects" => Self::HitObjects,
            "Variables" | "Fonts" | "CatchTheBeat" | "Mania" => Self::Other,
            _ => Self::General,
        }
    }
}

/// A short whole number. Nearly all numbers of a map are, and this is much faster than reading any kind of number.
fn short(text: &str) -> Read<i32> {
    let (minus, digits) = text.strip_prefix('-').map_or((false, text), |digits| (true, digits));
    if digits.is_empty() || digits.len() > 9 {
        return None;
    }
    let number = digits.bytes().try_fold(0, |number, byte| byte.is_ascii_digit().then(|| number * 10 + i32::from(byte - b'0')))?;
    // Zero can have a minus, but not as a whole number.
    if minus { Some(-number).filter(|number| *number != 0) } else { Some(number) }
}

/// A number in double precision that isn't larger than `most`.
fn double(text: &str, most: f64) -> Read<f64> {
    maybe_nan(text, most).filter(|number| !number.is_nan())
}

/// Like [`double`], but it may be "not a number". Some maps use that for sliders without ticks.
fn maybe_nan(text: &str, most: f64) -> Read<f64> {
    let number = short(text).map_or_else(|| text.trim().parse().ok(), |number| Some(f64::from(number)));
    number.filter(|number| number.is_nan() || number.abs() <= most)
}

/// A number in single precision that isn't larger than `most`.
fn single(text: &str, most: f64) -> Read<f32> {
    // Up to 2^24 every whole number is exact in single precision.
    let exact = short(text).filter(|number| number.abs() <= 1 << 24);
    let number = exact.map_or_else(|| text.trim().parse().ok(), |number| Some(number as f32));
    number.filter(|number| f64::from(number.abs()) <= most)
}

/// A whole number.
fn whole(text: &str) -> Read<i32> {
    short(text).or_else(|| text.trim().parse().ok().filter(|number| *number != i32::MIN))
}

/// Splits a text at every one of these bytes, which have to be ASCII. The pieces of a map are so short that looking at each
/// byte once is the fastest way.
fn pieces(text: &str, is_border: impl Fn(u8) -> bool) -> impl Iterator<Item = &str> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let text = rest?;
        match text.bytes().position(&is_border) {
            Some(end) => {
                rest = Some(&text[end + 1..]);
                Some(&text[..end])
            }
            None => rest.take(),
        }
    })
}

/// Reads a whole file, line by line.
pub(super) fn read(text: &str) -> Beatmap {
    let mut reader = Reader::default();
    let mut section = Section::General;
    let mut lines = pieces(text.trim_start_matches('\u{feff}'), |byte| matches!(byte, b'\n' | b'\r'))
        .filter(|line| !line.trim_start().is_empty())
        .peekable();
    if let Some(version) = lines.peek().and_then(|line| line.trim().strip_prefix("osu file format v")) {
        reader.map.format = whole(version).unwrap_or(14);
        lines.next();
    }
    reader.offset = if reader.map.format < 5 { 24.0 } else { 0.0 };
    for line in lines {
        if line.trim_start().starts_with("//") {
            continue;
        }
        let line = match section {
            Section::Metadata => line,
            // Looking for a single letter first is faster, and most lines don't have it.
            _ if !line.contains('/') => line,
            _ => line.find("//").filter(|at| *at > 0).map_or(line, |at| &line[..at]),
        }
        .trim_end();
        if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            section = Section::named(name);
            if matches!(section, Section::HitObjects) && reader.map.objects.capacity() == 0 {
                // Nearly every line from here on is an object, and none is shorter than ten letters.
                let rest = &text.as_bytes()[line.as_ptr() as usize - text.as_ptr() as usize..];
                let lines = rest.iter().filter(|byte| **byte == b'\n').count();
                reader.map.objects.reserve_exact(lines.min(rest.len() / 10));
            }
            continue;
        }
        let _ = reader.line(section, line);
    }
    reader.finish()
}

/// Lines with the same time belong together. An inherited line then beats the tempo line it comes with.
#[derive(Clone, Copy)]
struct Pending<T> {
    tempo: Option<T>,
    inherited: Option<T>,
}

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Self { tempo: None, inherited: None }
    }
}

impl<T> Pending<T> {
    /// Remembers a line. The first tempo line counts, but the last inherited one.
    fn add(&mut self, new: T, tempo: bool) {
        if tempo {
            self.tempo.get_or_insert(new);
        } else {
            self.inherited = Some(new);
        }
    }

    /// Gives back what counts at this time, and is empty afterwards.
    fn take(&mut self) -> Option<T> {
        let tempo = self.tempo.take();
        self.inherited.take().or(tempo)
    }
}

/// A map that is being read.
#[derive(Default)]
struct Reader {
    map: Beatmap,
    offset: f64,
    has_ar: bool,
    after_spinner: bool,
    pending: f64,
    beat: Pending<Beat>,
    speed: Pending<Speed>,
    effect: Pending<Effect>,
    sounds: Pending<SoundSet>,
    // Kept, so that not every slider needs new memory.
    points: Vec<Point>,
    curves: Vec<(Curve, usize)>,
    named_sounds: Vec<Sound>,
}

impl Reader {
    /// Reads one line of a section.
    fn line(&mut self, section: Section, line: &str) -> Read {
        if matches!(section, Section::Events) {
            return self.event(line);
        }
        if matches!(section, Section::TimingPoints) {
            return self.timing(line);
        }
        if matches!(section, Section::HitObjects) {
            return self.object(line);
        }
        let (key, value) = line.split_once(':').unwrap_or((line, ""));
        let (key, value) = (key.trim(), value.trim());
        let map = &mut self.map;
        match section {
            Section::General => match key {
                "AudioFilename" => map.metadata.audio = value.into(),
                "AudioLeadIn" => map.extras.audio_lead_in = whole(value)?,
                "PreviewTime" => {
                    let time = whole(value)?;
                    map.extras.preview_time = if time == -1 { -1 } else { time.saturating_add(self.offset as i32) };
                }
                "SampleSet" => {
                    map.extras.default_bank = match value.to_ascii_lowercase().as_str() {
                        "none" => Bank::Auto,
                        "normal" => Bank::Normal,
                        "soft" => Bank::Soft,
                        "drum" => Bank::Drum,
                        _ => return None,
                    }
                }
                "SampleVolume" => map.extras.default_volume = whole(value)?,
                "StackLeniency" => map.stack_leniency = single(value, MOST)?,
                "Mode" => map.mode = Mode::from_number(whole(value)?.try_into().ok()?)?,
                "LetterboxInBreaks" => map.extras.letterbox = whole(value)? == 1,
                "SpecialStyle" => map.extras.special_style = whole(value)? == 1,
                "WidescreenStoryboard" => map.extras.widescreen = whole(value)? == 1,
                "EpilepsyWarning" => map.extras.epilepsy_warning = whole(value)? == 1,
                "SamplesMatchPlaybackRate" => map.extras.samples_match_rate = whole(value)? == 1,
                "Countdown" => map.extras.countdown = whole(value).filter(|kind| (0..4).contains(kind))?,
                "CountdownOffset" => map.extras.countdown_offset = whole(value)?,
                _ => {}
            },
            Section::Editor => match key {
                "Bookmarks" => map.extras.bookmarks = value.split(',').filter_map(whole).collect(),
                "VelocityPresets" => map.extras.velocity_presets = value.split(',').filter_map(|one| double(one, f64::MAX)).collect(),
                "DistanceSpacing" => map.extras.distance_spacing = double(value, MOST)?.max(0.0),
                "BeatDivisor" => map.extras.beat_divisor = whole(value)?,
                "GridSize" => map.extras.grid_size = whole(value)?,
                "TimelineZoom" => map.extras.timeline_zoom = double(value, MOST)?.max(0.0),
                _ => {}
            },
            Section::Metadata => match key {
                "Title" => map.metadata.title = value.into(),
                "TitleUnicode" => map.metadata.title_unicode = value.into(),
                "Artist" => map.metadata.artist = value.into(),
                "ArtistUnicode" => map.metadata.artist_unicode = value.into(),
                "Creator" => map.metadata.creator = value.into(),
                "Version" => map.metadata.version = value.into(),
                "Source" => map.metadata.source = value.into(),
                "Tags" => map.metadata.tags = value.into(),
                "BeatmapID" => map.metadata.map_id = whole(value)?,
                "BeatmapSetID" => map.metadata.set_id = whole(value)?,
                _ => {}
            },
            Section::Difficulty => match key {
                "HPDrainRate" => map.settings.hp = single(value, MOST)?,
                "CircleSize" => map.settings.cs = single(value, MOST)?,
                "OverallDifficulty" => {
                    map.settings.od = single(value, MOST)?;
                    if !self.has_ar {
                        map.settings.ar = map.settings.od;
                    }
                }
                "ApproachRate" => {
                    map.settings.ar = single(value, MOST)?;
                    self.has_ar = true;
                }
                "SliderMultiplier" => map.settings.slider_speed = double(value, MOST)?,
                "SliderTickRate" => map.settings.tick_rate = double(value, MOST)?,
                _ => {}
            },
            Section::Colours => {
                let mut parts = value.split(',').map(|part| part.trim().parse());
                let colour = [parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?];
                if key.starts_with("Combo") {
                    map.colours.push(colour);
                } else if let Some((_, known)) = map.named_colours.iter_mut().find(|(name, _)| name == key) {
                    *known = colour;
                } else {
                    map.named_colours.push((key.into(), colour));
                }
            }
            _ => {}
        }
        Some(())
    }

    /// Reads the background or a break. Everything else belongs to the storyboard.
    fn event(&mut self, line: &str) -> Read {
        let mut parts = line.split(',');
        match (parts.next().unwrap_or("").trim(), parts.next(), parts.next()) {
            ("0" | "Background", _, Some(file)) => self.map.metadata.background = file.trim().trim_matches('"').into(),
            ("2" | "Break", Some(start), Some(end)) => {
                let start = double(start, MOST)? + self.offset;
                let end = start.max(double(end, MOST)? + self.offset);
                self.map.breaks.push(Break { start, end });
            }
            _ => {
                self.map.storyboard.push_str(line);
                self.map.storyboard.push('\n');
            }
        }
        Some(())
    }

    /// Reads a timing point: a tempo, or a speed that builds on the tempo before.
    fn timing(&mut self, line: &str) -> Read {
        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() < 2 {
            return None;
        }
        let time = double(parts[0], MOST)? + self.offset;
        let length = maybe_nan(parts[1], MOST)?;
        let velocity = if length < 0.0 { 100.0 / -length } else { 1.0 };
        let bar = match parts.get(2) {
            Some(bar) if !bar.is_empty() && !bar.starts_with('0') => whole(bar).filter(|bar| *bar > 0)? as u32,
            _ => 4,
        };
        let bank = match parts.get(3) {
            Some(bank) => Bank::from_number(whole(bank)?),
            None => self.map.extras.default_bank,
        };
        let index = parts.get(4).map_or(Some(0), |index| whole(index))?;
        let volume = parts.get(5).map_or(Some(self.map.extras.default_volume), |volume| whole(volume))?.clamp(0, 100);
        let tempo = parts.get(6).is_none_or(|kind| kind.starts_with('1'));
        let flags = parts.get(7).map_or(Some(0), |flags| whole(flags))?;
        if tempo && length.is_nan() {
            return None;
        }

        if time != self.pending {
            self.flush();
        }
        self.pending = time;
        if tempo {
            self.beat.add(Beat { time, length: within(length, 6.0, 60000.0), bar, hide_line: flags & 8 != 0 }, true);
        }
        self.speed.add(Speed { time, velocity: within(velocity, 0.1, 10.0), ticks: !length.is_nan() }, tempo);
        let scroll = if matches!(self.map.mode, Mode::Taiko | Mode::Mania) { within(velocity, 0.01, 10.0) } else { 1.0 };
        self.effect.add(Effect { time, kiai: flags & 1 != 0, scroll }, tempo);
        let bank = if bank == Bank::Auto { Bank::Normal } else { bank };
        self.sounds.add(SoundSet { time, bank, index, volume }, tempo);
        Some(())
    }

    /// Moves everything that waited for lines with the same time into the map.
    fn flush(&mut self) {
        let Timing { beats, speeds, effects, sounds } = &mut self.map.timing;
        if let Some(new) = self.beat.take() {
            put(beats, new);
        }
        if let Some(new) = self.speed.take() {
            put(speeds, new);
        }
        if let Some(new) = self.effect.take() {
            put(effects, new);
        }
        if let Some(new) = self.sounds.take() {
            put(sounds, new);
        }
    }

    /// Reads one object of any kind.
    fn object(&mut self, line: &str) -> Read {
        let mut parts = [""; 11];
        let mut count = 0;
        for (place, part) in parts.iter_mut().zip(pieces(line, |byte| byte == b',')) {
            *place = part;
            count += 1;
        }
        if count < 5 {
            return None;
        }
        let on_field = |text| Some(self.whole_before_lazer(single(text, FARTHEST)?.clamp(0.0, 512.0)));
        let at = Point::new(on_field(parts[0])?, on_field(parts[1])?);
        let time = double(parts[2], MOST)? + self.offset;
        let bits = whole(parts[3])?;
        let sound_bits = whole(parts[4])? as u8;
        let mut sound = Sound::default();

        let kind = if bits & 1 != 0 {
            sound.read(parts[5], false)?;
            Kind::Circle
        } else if bits & 2 != 0 {
            let repeats = whole(parts[6]).filter(|repeats| *repeats <= 9000)?;
            let mut repeats = (repeats - 1).max(0) as u32;
            let wanted = if count > 7 { Some(double(parts[7], FARTHEST)?).filter(|length| *length > 0.0) } else { None };
            sound.read(parts[10], true)?;
            sound.bits = sound_bits;
            let mut sounds = take(&mut self.named_sounds);
            sounds.clear();
            // Only the sounds that are named, or a short line could ask for a lot of memory.
            let (mut bits_of, mut banks_of) = (parts[8].split('|'), parts[9].split('|'));
            while sounds.len() < repeats as usize + 2 {
                let (bits, banks) = (bits_of.next(), banks_of.next());
                if bits.is_none() && banks.is_none() {
                    break;
                }
                let mut one = sound.clone();
                one.read(banks.unwrap_or(""), false)?;
                if let Some(bits) = bits.filter(|_| !parts[8].is_empty()) {
                    one.bits = whole(bits).unwrap_or(0) as u8;
                }
                sounds.push(one);
            }
            let path = Path::new(self.nodes(parts[5], at)?, wanted);
            if path.is_point() {
                sounds.resize(repeats as usize + 2, sound.clone());
                sounds.drain(1..sounds.len() - 1);
                repeats = 0;
            }
            while sounds.last() == Some(&sound) {
                sounds.pop();
            }
            let slider = Slider { path, repeats, velocity: 1.0, ticks: true, pace: 1.0, sounds: Vec::from_iter(sounds.drain(..)) };
            self.named_sounds = sounds;
            Kind::Slider(Box::new(slider))
        } else if bits & 8 != 0 {
            let length = (double(parts[5], MOST)? + self.offset - time).max(0.0);
            sound.read(parts[6], false)?;
            Kind::Spinner(length)
        } else if bits & 128 != 0 {
            let mut end = time;
            if !parts[5].is_empty() {
                let (until, rest) = parts[5].split_once(':').unwrap_or((parts[5], ""));
                end = double(until, MOST)?.max(end);
                sound.read(rest, false)?;
            }
            Kind::Hold(end + self.offset - time)
        } else {
            return None;
        };

        sound.bits = sound_bits;
        let spinner = matches!(kind, Kind::Spinner(_));
        let new_combo = bits & 4 != 0;
        let forced = matches!(kind, Kind::Circle | Kind::Slider(_)) && (self.map.objects.is_empty() || self.after_spinner);
        self.after_spinner = spinner;
        self.map.objects.push(HitObject {
            time,
            at: if spinner { Point::new(256.0, 192.0) } else { at },
            kind,
            new_combo: new_combo || forced,
            skip_colours: if new_combo { (bits >> 4 & 7) as u8 } else { 0 },
            sound,
        });
        Some(())
    }

    /// Cuts off the decimals of a position, except in files that lazer wrote.
    fn whole_before_lazer(&self, number: f32) -> f32 {
        if self.map.format >= LAZER { number } else { number.trunc() }
    }

    /// Reads the position of a control point, which may lie outside of the playfield.
    fn point(&self, x: &str, y: &str) -> Read<Point> {
        Some(Point::new(self.whole_before_lazer(single(x, FARTHEST)?), self.whole_before_lazer(single(y, FARTHEST)?)))
    }

    /// The control points of a slider, written like `B|1:2|3:4`.
    fn nodes(&mut self, text: &str, head: Point) -> Read<Vec<Node>> {
        let (mut points, mut curves) = (take(&mut self.points), take(&mut self.curves));
        points.clear();
        curves.clear();
        for part in pieces(text, |byte| byte == b'|').filter(|part| !part.is_empty()) {
            if part.starts_with(|first: char| first.is_ascii_alphabetic()) {
                curves.push((curve_named(part), points.len()));
                if points.is_empty() {
                    points.push(Point::default());
                }
            } else {
                let mut numbers = pieces(part, |byte| byte == b':');
                points.push(self.point(numbers.next()?, numbers.next()?)? - head);
            }
        }
        let mut nodes = Vec::with_capacity(points.len());
        for (i, &(curve, start)) in curves.iter().enumerate() {
            let end = curves.get(i + 1).map_or(points.len(), |next| next.1);
            let after = if i + 1 < curves.len() { points.get(end).copied() } else { None };
            self.segment(curve, &points[start..end], after, &mut nodes);
        }
        (self.points, self.curves) = (points, curves);
        Some(nodes)
    }

    /// One curve. A point that is there twice splits it.
    fn segment(&self, mut curve: Curve, points: &[Point], after: Option<Point>, nodes: &mut Vec<Node>) {
        if points.is_empty() {
            return;
        }
        let old = self.map.format < LAZER;
        if curve == Curve::Arc {
            let count = points.len() + usize::from(after.is_some());
            if old && count == 3 {
                let (a, b, c) = (points[0], points[1], after.unwrap_or_else(|| points[2]));
                if ((b.y - a.y) * (c.x - a.x) - (b.x - a.x) * (c.y - a.y)).abs() <= 1e-3 {
                    curve = Curve::Linear;
                }
            } else if old || count > 3 {
                curve = Curve::Bezier;
            }
        }
        for (i, &at) in points.iter().enumerate() {
            let doubled = i > 0 && i + 1 < points.len() && at == points[i - 1] && !(old && curve == Curve::Catmull && i > 1);
            match nodes.last_mut() {
                Some(before) if doubled => before.curve = Some(curve),
                _ => nodes.push(Node { at, curve: (i == 0).then_some(curve) }),
            }
        }
    }

    /// Brings everything into its limits and into order, once the last line was read.
    fn finish(mut self) -> Beatmap {
        self.flush();
        let Beatmap { settings, mode, objects, breaks, timing, .. } = &mut self.map;
        settings.hp = settings.hp.clamp(0.0, 10.0);
        settings.cs = if *mode == Mode::Mania { settings.cs.clamp(1.0, 18.0) } else { settings.cs.clamp(0.0, 10.0) };
        settings.od = settings.od.clamp(0.0, 10.0);
        settings.ar = settings.ar.clamp(0.0, 10.0);
        settings.slider_speed = settings.slider_speed.clamp(0.4, 3.6);
        settings.tick_rate = settings.tick_rate.clamp(0.5, 8.0);

        if !objects.is_sorted_by(|a, b| a.time <= b.time) {
            objects.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        let mut passed = 0;
        for object in objects {
            let before = passed;
            while breaks.get(passed).is_some_and(|pause| pause.end < object.time) {
                passed += 1;
            }
            object.new_combo |= passed > before;
            if let Kind::Slider(slider) = &mut object.kind {
                let speed = timing.speed_at(object.time);
                (slider.velocity, slider.ticks) = (speed.velocity, speed.ticks);
                slider.pace = 100.0 * settings.slider_speed * speed.velocity / timing.beat_at(object.time).length;
            }
        }
        self.map
    }
}

/// The curve with this letter. What nobody knows is a catmull curve.
fn curve_named(name: &str) -> Curve {
    match name.as_bytes()[0] {
        b'B' => match name[1..].parse() {
            Ok(degree) if degree > 0 => Curve::BSpline(degree),
            _ => Curve::Bezier,
        },
        b'L' => Curve::Linear,
        b'P' => Curve::Arc,
        _ => Curve::Catmull,
    }
}

impl Sound {
    /// Reads `normal bank:addition bank:index:volume:file`. What isn't there stays as it is.
    fn read(&mut self, text: &str, banks_only: bool) -> Read {
        if text.is_empty() {
            return Some(());
        }
        let mut parts = pieces(text, |byte| byte == b':');
        self.bank = Bank::from_number(whole(parts.next()?)?);
        let addition = parts.next().map_or(Some(0), whole)?;
        self.addition = if addition == 0 { self.bank } else { Bank::from_number(addition) };
        if banks_only {
            return Some(());
        }
        if let Some(index) = parts.next() {
            self.index = whole(index)?;
        }
        if let Some(volume) = parts.next() {
            self.volume = whole(volume)?.max(0);
        }
        self.file = parts.next().filter(|file| !file.is_empty()).map(Into::into);
        Some(())
    }
}
