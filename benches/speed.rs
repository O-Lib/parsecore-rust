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

//! `cargo bench`: how long one map takes. The map is made up, so nothing has to be downloaded.

#[path = "../tests/made_up/mod.rs"]
mod made_up;

use std::{hint::black_box, time::Instant};

use parsecore::{Beatmap, Mode, Mods};

/// The median of 200 runs in microseconds.
fn measure<T>(name: &str, mut work: impl FnMut() -> T) {
    let mut times: Vec<f64> = (0..200)
        .map(|_| {
            let start = Instant::now();
            black_box(work());
            start.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!("{name:<14}{:>10.2} µs", times[100]);
}

fn main() {
    let text = made_up::map(0, 2000);
    let map = Beatmap::from_text(&text);
    println!("one map with {} objects, {} bytes\n", map.objects.len(), text.len());
    measure("read", || Beatmap::from_text(&text));
    measure("write", || map.to_text());
    for mode in Mode::ALL {
        measure(&format!("{mode:?} stars"), || map.difficulty(mode, &Mods::none()));
    }
    let difficulty = map.difficulty(Mode::Osu, &Mods::none()).unwrap();
    let score = difficulty.perfect_score();
    measure("Osu pp", || difficulty.pp(&score));
}
