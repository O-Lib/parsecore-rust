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

//! A map that nobody made: every number comes from a small generator, so no real map has to be here.

use std::fmt::Write;

#[allow(unused_imports)]
use parsecore::{Mode, Score};

/// The text of a map with a bit of everything, for the mode with this number.
#[allow(dead_code)]
pub fn map(mode: u8, objects: u32) -> String {
    let mut seed = 7 + u64::from(mode);
    let mut next = |most: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % most
    };
    let keys = if mode == 3 { 7 } else { 4 };
    let mut text = format!(
        "osu file format v14\n\n[General]\nAudioFilename: song.mp3\nStackLeniency: 0.7\nMode: {mode}\n\n\
         [Metadata]\nTitle:Made up\nArtist:Nobody\nCreator:A generator\nVersion:Mode {mode}\n\n\
         [Difficulty]\nHPDrainRate:6\nCircleSize:{keys}\nOverallDifficulty:8.3\nApproachRate:9.2\n\
         SliderMultiplier:1.7\nSliderTickRate:2\n\n\
         [Events]\n0,0,\"back.jpg\",0,0\n2,9000,11000\n\n\
         [TimingPoints]\n500,340.909090909091,4,2,1,60,1,0\n7000,-80,4,2,1,60,0,1\n15000,-133.333333333333,4,1,0,45,0,0\n\
         24000,272.727272727273,3,2,1,70,1,9\n\n[HitObjects]\n"
    );
    let mut time = 500.0;
    for _ in 0..objects {
        let beat = if time < 24000.0 { 340.909090909091 } else { 272.727272727273 };
        let (x, y) = if mode == 3 { ((next(7) * 73 + 36) as i32, 192) } else { (next(513) as i32, next(385) as i32) };
        let sound = [0, 0, 2, 4, 8, 12][next(6) as usize];
        let combo = if next(5) == 0 { 4 } else { 0 };
        let start = time as i32;
        let mut length = 0.0;
        let _ = match next(12) {
            0 if mode != 3 => {
                length = beat * 2.0;
                writeln!(text, "256,192,{start},12,{sound},{},0:0:0:0:", start + 600)
            }
            0..=3 if mode == 3 => {
                length = beat / 2.0;
                writeln!(text, "{x},{y},{start},128,{sound},{}:0:0:0:0:", start + 150)
            }
            kind @ 1..=4 => {
                let (a, b) = (next(513), next(385));
                let (c, d) = (next(513), next(385));
                let path = match kind {
                    1 => format!("L|{a}:{b}"),
                    2 => format!("P|{a}:{b}|{c}:{d}"),
                    3 => format!("B|{a}:{b}|{c}:{d}|{c}:{d}|{}:{}", next(513), next(385)),
                    _ => format!("B|{a}:{b}|{c}:{d}"),
                };
                let spans = 1 + next(3);
                length = beat * spans as f64;
                writeln!(text, "{x},{y},{start},{},{sound},{path},{spans},127.5,2|0,0:0|0:0,0:0:0:0:", 2 + combo)
            }
            _ => writeln!(text, "{x},{y},{start},{},{sound},0:0:0:0:", 1 + combo),
        };
        time += length + beat / [1.0, 2.0, 2.0, 4.0, 4.0, 3.0][next(6) as usize];
        if time > 8500.0 && time < 11500.0 {
            time = 11750.0;
        }
    }
    text
}

/// A play that isn't perfect, made from one that is.
#[allow(dead_code)]
pub fn played(perfect: &Score, mode: Mode) -> Score {
    let mut score = *perfect;
    score.accuracy = 0.9625;
    score.combo = perfect.combo * 2 / 3;
    let best = if mode == Mode::Mania { &mut score.hits.perfect } else { &mut score.hits.great };
    *best -= 14;
    score.hits.miss = 3;
    if mode == Mode::Catch {
        score.hits.small_tick_miss = 5;
    } else {
        score.hits.ok = 11;
    }
    score
}
