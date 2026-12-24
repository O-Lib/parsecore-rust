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

//! Writes `.osu` files. Reading them again gives exactly the same map.

use std::fmt::{Result, Write};

use super::{Beatmap, HitObject, Kind, Mode, Slider, Sound, Timing};
use crate::path::Curve;

/// Writes a whole file.
pub(super) fn write(map: &Beatmap) -> String {
    let mut out = String::with_capacity(4096 + map.objects.len() * 64);
    let writer = Writer { map, offset: if map.format < 5 { 24.0 } else { 0.0 } };
    // Writing to a string never fails.
    let _ = writer.head(&mut out).and_then(|()| writer.timing(&mut out)).and_then(|()| writer.objects(&mut out));
    out
}

/// The number next to `guess` that is read as `wanted`, because calculating backwards isn't always exact.
fn exact(guess: f64, wanted: f64, read: impl Fn(f64) -> f64) -> f64 {
    let (up, down) = (guess.next_up(), guess.next_down());
    [guess, up, down, up.next_up(), down.next_down()].into_iter().find(|one| read(*one) == wanted).unwrap_or(guess)
}

/// Like [`exact`], in single precision.
fn exact_f32(guess: f32, wanted: f32, read: impl Fn(f32) -> f32) -> f32 {
    [guess, guess.next_up(), guess.next_down()].into_iter().find(|one| read(*one) == wanted).unwrap_or(guess)
}

/// A map that is being written.
struct Writer<'a> {
    map: &'a Beatmap,
    /// Times in the oldest files are this much too early.
    offset: f64,
}

impl Writer<'_> {
    /// A time as it has to stand in the file.
    fn time(&self, time: f64) -> f64 {
        exact(time - self.offset, time, |text| text + self.offset)
    }

    /// Everything from the version to the colours.
    fn head(&self, out: &mut String) -> Result {
        let Beatmap { extras, metadata, settings, .. } = self.map;
        writeln!(out, "osu file format v{}\n\n[General]", self.map.format)?;
        let mut line = |key: &str, value: &str| {
            if value.is_empty() { Ok(()) } else { writeln!(out, "{key}: {}", value.replace(['\n', '\r'], " ")) }
        };
        let flag = |on: bool| if on { "1" } else { "" };
        line("AudioFilename", &metadata.audio)?;
        line("AudioLeadIn", &extras.audio_lead_in.to_string())?;
        let preview = if extras.preview_time == -1 { -1 } else { extras.preview_time.saturating_sub(self.offset as i32) };
        line("PreviewTime", &preview.to_string())?;
        line("Countdown", &extras.countdown.to_string())?;
        line("SampleSet", ["None", "Normal", "Soft", "Drum"][extras.default_bank as usize])?;
        if extras.default_volume != 100 {
            line("SampleVolume", &extras.default_volume.to_string())?;
        }
        line("StackLeniency", &self.map.stack_leniency.to_string())?;
        line("Mode", &(self.map.mode as u8).to_string())?;
        line("LetterboxInBreaks", if extras.letterbox { "1" } else { "0" })?;
        line("EpilepsyWarning", flag(extras.epilepsy_warning))?;
        if extras.countdown_offset != 0 {
            line("CountdownOffset", &extras.countdown_offset.to_string())?;
        }
        line("SpecialStyle", flag(extras.special_style))?;
        line("WidescreenStoryboard", if extras.widescreen { "1" } else { "0" })?;
        line("SamplesMatchPlaybackRate", flag(extras.samples_match_rate))?;

        line("\n[Editor]\nBookmarks", &list(&extras.bookmarks))?;
        line(
            if extras.bookmarks.is_empty() { "\n[Editor]\nDistanceSpacing" } else { "DistanceSpacing" },
            &extras.distance_spacing.to_string(),
        )?;
        line("BeatDivisor", &extras.beat_divisor.to_string())?;
        line("GridSize", &extras.grid_size.to_string())?;
        line("TimelineZoom", &extras.timeline_zoom.to_string())?;
        line("VelocityPresets", &list(&extras.velocity_presets))?;

        let title = if metadata.title.is_empty() { " " } else { &metadata.title };
        line("\n[Metadata]\nTitle", title)?;
        line("TitleUnicode", &metadata.title_unicode)?;
        line("Artist", &metadata.artist)?;
        line("ArtistUnicode", &metadata.artist_unicode)?;
        line("Creator", &metadata.creator)?;
        line("Version", &metadata.version)?;
        line("Source", &metadata.source)?;
        line("Tags", &metadata.tags)?;
        line("BeatmapID", &metadata.map_id.to_string())?;
        line("BeatmapSetID", &metadata.set_id.to_string())?;

        writeln!(out, "\n[Difficulty]\nHPDrainRate: {}\nCircleSize: {}", settings.hp, settings.cs)?;
        writeln!(out, "OverallDifficulty: {}\nApproachRate: {}", settings.od, settings.ar)?;
        writeln!(out, "SliderMultiplier: {}\nSliderTickRate: {}\n\n[Events]", settings.slider_speed, settings.tick_rate)?;
        if !metadata.background.is_empty() {
            writeln!(out, "0,0,\"{}\",0,0", metadata.background)?;
        }
        for pause in &self.map.breaks {
            writeln!(out, "2,{},{}", self.time(pause.start), self.time(pause.end))?;
        }
        out.push_str(&self.map.storyboard);
        if !self.map.colours.is_empty() || !self.map.named_colours.is_empty() {
            writeln!(out, "\n[Colours]")?;
        }
        for (i, [red, green, blue]) in self.map.colours.iter().enumerate() {
            writeln!(out, "Combo{}: {red},{green},{blue}", i + 1)?;
        }
        for (name, [red, green, blue]) in &self.map.named_colours {
            writeln!(out, "{}: {red},{green},{blue}", name.replace(['\n', '\r'], " "))?;
        }
        Ok(())
    }

    /// The timing points: one line for a tempo, one for what changes with it.
    fn timing(&self, out: &mut String) -> Result {
        let Timing { beats, speeds, effects, sounds } = &self.map.timing;
        let mut times: Vec<f64> = beats.iter().map(|one| one.time).collect();
        times.extend(speeds.iter().map(|one| one.time));
        times.extend(effects.iter().map(|one| one.time));
        times.extend(sounds.iter().map(|one| one.time));
        times.sort_by(f64::total_cmp);
        times.dedup();
        writeln!(out, "\n[TimingPoints]")?;
        for time in times {
            let timing = &self.map.timing;
            let (speed, effect, sound) = (timing.speed_at(time), timing.effect_at(time), timing.sounds_at(time));
            let beat = beats.iter().find(|beat| beat.time == time);
            let kiai = u8::from(effect.kiai);
            let sounds = format!("{},{},{}", sound.bank as u8, sound.index, sound.volume);
            let velocity = if matches!(self.map.mode, Mode::Taiko | Mode::Mania) { effect.scroll } else { speed.velocity };
            let text = self.time(time);
            if let Some(beat) = beat {
                let flags = kiai + if beat.hide_line { 8 } else { 0 };
                writeln!(out, "{text},{},{},{sounds},1,{flags}", beat.length, beat.bar)?;
            }
            if beat.is_none() || velocity != 1.0 || !speed.ticks {
                let length = exact(-100.0 / velocity, velocity, |length| 100.0 / -length);
                let length = if speed.ticks { length } else { f64::NAN };
                writeln!(out, "{text},{length},{},{sounds},0,{kiai}", timing.beat_at(time).bar)?;
            }
        }
        Ok(())
    }

    /// The objects.
    fn objects(&self, out: &mut String) -> Result {
        writeln!(out, "\n[HitObjects]")?;
        for object in &self.map.objects {
            let kind = match object.kind {
                Kind::Circle => 1,
                Kind::Slider(_) => 2,
                Kind::Spinner(_) => 8,
                Kind::Hold(_) => 128,
            };
            let combo = if object.new_combo { 4 + (object.skip_colours << 4) } else { 0 };
            let at = object.at;
            write!(out, "{},{},{},{},{},", at.x, at.y, self.time(object.time), kind + combo, object.sound.bits)?;
            match &object.kind {
                Kind::Circle => {}
                Kind::Slider(slider) => self.slider(out, object, slider)?,
                Kind::Spinner(length) | Kind::Hold(length) => {
                    let end = exact(object.time + length - self.offset, *length, |end| end + self.offset - object.time);
                    write!(out, "{end}{}", if kind == 8 { ',' } else { ':' })?;
                }
            }
            object.sound.write(out)?;
            out.push('\n');
        }
        Ok(())
    }

    /// The part of a line that only sliders have: curve, spans, length and sounds.
    fn slider(&self, out: &mut String, object: &HitObject, slider: &Slider) -> Result {
        let nodes = slider.path.nodes();
        let mut curve = None;
        for (i, node) in nodes.iter().enumerate() {
            let x = exact_f32(object.at.x + node.at.x, node.at.x, |x| x - object.at.x);
            let y = exact_f32(object.at.y + node.at.y, node.at.y, |y| y - object.at.y);
            if let Some(new) = node.curve {
                // osu! before lazer only knows a point that is there twice, not a second letter.
                let twice = curve == Some(new) && !matches!(new, Curve::Catmull | Curve::Arc) && i + 1 < nodes.len();
                if twice {
                    write!(out, "|{x}:{y}")?;
                } else {
                    out.push_str(if i == 0 { "" } else { "|" });
                    match new {
                        Curve::Linear => out.push('L'),
                        Curve::Bezier => out.push('B'),
                        Curve::BSpline(degree) => write!(out, "B{degree}")?,
                        Curve::Arc => out.push('P'),
                        Curve::Catmull => out.push('C'),
                    }
                }
                curve = Some(new);
            }
            if i > 0 {
                write!(out, "|{x}:{y}")?;
            }
            // A second point right on the head only counts if it is there twice.
            if i == 1 && node.at == nodes[0].at && nodes.len() > 2 {
                write!(out, "|{x}:{y}")?;
            }
        }
        write!(out, ",{},{},", slider.spans(), slider.path.wanted().unwrap_or(0.0))?;
        // Those that are left out sound like the slider itself.
        let count = slider.sounds.len().max(slider.spans().min(50) as usize + 1);
        for i in 0..count {
            write!(out, "{}{}", if i == 0 { "" } else { "|" }, object.sound_at(i).bits)?;
        }
        for i in 0..count {
            let sound = object.sound_at(i);
            out.push(if i == 0 { ',' } else { '|' });
            if sound.index == 0 && sound.volume == 0 && sound.file.is_none() {
                write!(out, "{}:{}", sound.bank as u8, sound.addition as u8)?;
            } else {
                sound.write(out)?;
            }
        }
        out.push(',');
        Ok(())
    }
}

impl Sound {
    /// The part of a line that says how the object sounds.
    fn write(&self, out: &mut String) -> Result {
        let file = self.file.as_deref().unwrap_or("");
        write!(out, "{}:{}:{}:{}:{file}", self.bank as u8, self.addition as u8, self.index, self.volume)
    }
}

/// Values with commas between them.
fn list<T: ToString>(values: &[T]) -> String {
    values.iter().map(T::to_string).collect::<Vec<_>>().join(",")
}
