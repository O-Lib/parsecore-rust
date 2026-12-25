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

/// How many maps [`other`] can make.
#[allow(dead_code)]
pub const OTHERS: usize = 9;

/// The text of a map that is less ordinary: old formats, stacks, objects at the same time, every curve and all kinds of rhythms.
#[allow(dead_code)]
pub fn other(number: usize) -> String {
    /// The format, the mode, HP, CS, OD and AR, how many of twelve objects are sliders, and how far everything is apart.
    const KINDS: [(u8, u8, [f64; 4], u64, f64); OTHERS] = [
        (14, 0, [3.0, 3.0, 4.0, 7.0], 8, 1.0),
        (5, 0, [5.0, 6.0, 2.0, 5.0], 3, 1.0),
        (7, 0, [8.0, 4.0, 9.0, 10.0], 2, 0.5),
        (14, 0, [1.0, 5.0, 6.0, 3.0], 5, 5.0),
        (9, 0, [6.0, 4.2, 8.0, 9.0], 0, 1.0),
        (14, 1, [5.0, 5.0, 6.0, 5.0], 2, 1.0),
        (14, 2, [5.0, 3.6, 8.0, 8.0], 4, 1.0),
        (14, 3, [7.0, 12.0, 3.0, 5.0], 0, 1.0),
        (14, 3, [7.0, 4.0, 8.0, 5.0], 0, 1.0),
    ];
    let (format, mode, [hp, cs, od, ar], sliders, apart) = KINDS[number];
    let mut seed = 4400 + number as u64;
    let mut next = |most: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % most
    };
    let mut text = format!(
        "osu file format v{format}\n\n[General]\nStackLeniency: 1\nMode: {mode}\n\n\
         [Difficulty]\nHPDrainRate:{hp}\nCircleSize:{cs}\nOverallDifficulty:{od}\nApproachRate:{ar}\n\
         SliderMultiplier:1.4\nSliderTickRate:1\n\n\
         [TimingPoints]\n0,300,4,2,1,60,1,0\n12000,-50,4,2,1,60,0,1\n24000,-200,4,3,1,60,0,0\n30000,NaN,4,2,1,60,0,0\n36000,-100,4,2,1,60,0,1\n\n[HitObjects]\n"
    );
    // Some songs start before the first second.
    let (mut time, mut x, mut y) = (if number == 4 { -1500.0 } else { 300.0 }, 200, 200);
    let mut parts = 2.0;
    for i in 0..260 {
        if i % 9 == 0 {
            parts = [1.0, 2.0, 2.3, 3.0, 4.0, 6.0, 8.0][next(7) as usize];
        }
        // Every third object stays about where the last one was.
        if next(3) > 0 {
            (x, y) = (next(513) as i32, next(385) as i32);
        }
        let start = time as i32;
        let sound = [0, 0, 2, 4, 8, 12][next(6) as usize];
        let combo = if next(6) == 0 { 4 } else { 0 };
        let kind = next(24);
        let mut length = 0.0;
        let _ = if mode == 3 {
            let x = ((next(cs as u64) as f64 + 0.5) * 512.0 / cs) as i32;
            let end = start + [40, 150, 600][next(3) as usize];
            if kind < 8 {
                writeln!(text, "{x},192,{start},128,{sound},{end}:0:0:0:0:")
            } else {
                writeln!(text, "{x},192,{start},1,{sound}")
            }
        } else if kind == 23 {
            length = [0.0, 60.0, 700.0, 2500.0][next(4) as usize];
            writeln!(text, "256,192,{start},12,{sound},{}", start + length as i32)
        } else if kind < sliders * 2 {
            let head = format!("{x},{y}");
            let mut point = || format!("{}:{}", x + next(161) as i32 - 80, y + next(161) as i32 - 80);
            let (a, b, c, d) = (point(), point(), point(), point());
            let spans = [1, 1, 2, 3, 5][next(5) as usize];
            let mut long = [2.0, 20.0, 45.0, 60.0, 85.0, 140.0, 250.0][next(7) as usize];
            let path = match next(9) {
                0 => format!("L|{a}"),
                1 => format!("P|{a}|{b}"),
                2 => format!("C|{a}|{b}|{c}"),
                3 => format!("B|{a}|{b}|{b}|{c}|{d}"),
                4 => format!("B2|{a}|{b}|{c}|{d}"),
                5 => format!("P|{}:{}|{}:{}", x + 20, y + 10, x + 40, y + 20),
                6 => format!("B{}", format!("|{a}|{b}|{c}|{d}").repeat(10)),
                7 => {
                    // The next object is exactly on its end.
                    long = 60.0;
                    (x, y) = (x + 60, y);
                    format!("L|{x}:{y}")
                }
                _ => format!("B|{a}|{b}|{c}"),
            };
            // Now and then the next object doesn't wait for the end.
            length = if next(4) == 0 { 0.0 } else { long / 140.0 * 300.0 * f64::from(spans) };
            writeln!(text, "{head},{start},{},{sound},{path},{spans},{long}", 2 + combo)
        } else {
            writeln!(text, "{x},{y},{start},{},{sound}", 1 + combo)
        };
        time += length + if next(40) == 0 { 0.0 } else { 300.0 / parts * apart };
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

/// A play where almost nothing went well.
#[allow(dead_code)]
pub fn played_badly(perfect: &Score, mode: Mode) -> Score {
    let mut score = *perfect;
    score.accuracy = 0.3125;
    score.combo = perfect.combo / 9;
    let best = if mode == Mode::Mania { &mut score.hits.perfect } else { &mut score.hits.great };
    let all = std::mem::take(best);
    score.hits.miss = all / 4;
    if mode == Mode::Catch {
        *best = all - all / 4;
    } else {
        score.hits.ok = all - all / 4;
    }
    score
}
