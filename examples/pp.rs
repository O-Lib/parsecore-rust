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

//! Stars and pp of a map: `cargo run --release --example pp -- map.osu HDDT`
//!
//! The mode can be named as a third part: `osu`, `taiko`, `catch` or `mania`.

use std::{env, error::Error};

use parsecore::{Beatmap, Mode, Mods};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let path = args.next().ok_or("which map? For example: map.osu HDDT")?;
    let letters = args.next().unwrap_or_default();
    let map = Beatmap::from_path(path)?;
    if map.is_extreme() {
        return Err("this map isn't meant to be played".into());
    }
    let mode = match args.next().as_deref() {
        None => map.mode,
        Some("osu") => Mode::Osu,
        Some("taiko") => Mode::Taiko,
        Some("catch") => Mode::Catch,
        Some("mania") => Mode::Mania,
        Some(other) => return Err(format!("there is no mode {other}").into()),
    };

    let difficulty = map.difficulty(mode, &Mods::parse(&letters, mode)?)?;
    println!("{} - {} [{}]", map.metadata.artist, map.metadata.title, map.metadata.version);
    println!("{mode:?} {}: {:.2} stars, {}x", difficulty.mods(), difficulty.stars(), difficulty.max_combo());
    println!("{:.2} pp", difficulty.pp(&difficulty.perfect_score()));
    Ok(())
}
