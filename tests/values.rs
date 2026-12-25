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

//! The values have to be the ones of osu!, down to the last digit.

mod made_up;

use parsecore::{Beatmap, Mod, Mode, Mods, Notes, Value, osu::Shape, taiko::Drum};

/// Every system brings its own `pow` and `sin`. The values were taken on Windows; elsewhere the last digits may differ.
fn same(ours: f64, theirs: f64) -> bool {
    if cfg!(windows) { ours == theirs } else { (ours - theirs).abs() <= theirs.abs() * 1e-11 }
}

/// One line of a file in `values`.
struct Line<'a> {
    text: &'a str,
    map: &'a Beatmap,
    mode: Mode,
    mods: Mods,
    values: Vec<&'a str>,
}

impl Line<'_> {
    /// Compares a number. The file has a `-` for what the game doesn't say.
    fn check(&self, name: &str, index: usize, ours: f64) {
        let theirs = self.values[index];
        assert!(theirs == "-" || same(ours, theirs.parse().unwrap()), "{name} is {ours}, not {theirs}: {}", self.text);
    }
}

/// Reads mods with settings, like `HD+DA:circle_size=2:approach_rate=11`.
fn mods(text: &str, mode: Mode) -> Mods {
    let mut mods = Mods::none();
    for one in text.split('+').filter(|one| *one != "NM") {
        let mut parts = one.split(':');
        let one = Mod::find(parts.next().unwrap(), mode).unwrap();
        mods.add(one);
        for (name, value) in parts.map(|part| part.split_once('=').unwrap()) {
            let value = value.parse::<bool>().map_or_else(|_| Value::Number(value.parse().unwrap()), Value::Switch);
            mods.set(one, name, value).unwrap();
        }
    }
    mods
}

/// Goes through a file and gives back how many lines there are.
fn each_line(file: &str, check: impl Fn(&Line)) -> usize {
    let maps = [0, 1, 2, 3].map(|mode| made_up::map(mode, 400).parse().unwrap());
    each_line_about(&maps, file, |text, mode| Mods::parse(text, mode).unwrap(), check)
}

/// The same with these maps, and with mods that are written in another way.
fn each_line_about(maps: &[Beatmap], file: &str, mods: impl Fn(&str, Mode) -> Mods, check: impl Fn(&Line)) -> usize {
    let lines = file.lines().filter(|line| !line.starts_with('#'));
    lines
        .map(|text| {
            let values: Vec<&str> = text.split(' ').collect();
            let mode = Mode::from_number(values[1].parse().unwrap()).unwrap();
            let mods = mods(values[2], mode);
            check(&Line { text, map: &maps[values[0].parse::<usize>().unwrap()], mode, mods, values: values[3..].to_vec() });
        })
        .count()
}

#[test]
fn stars_and_pp() {
    let lines = each_line(include_str!("values/stars.txt"), |line| {
        let difficulty = line.map.difficulty(line.mode, &line.mods).unwrap();
        let perfect = difficulty.perfect_score();
        line.check("star rating", 0, difficulty.stars());
        line.check("combo", 1, difficulty.max_combo().into());
        line.check("pp", 2, difficulty.pp(&perfect));
        line.check("pp of the worse play", 3, difficulty.pp(&made_up::played(&perfect, line.mode)));
    });
    assert_eq!(lines, 75);
}

#[test]
fn less_ordinary_maps_and_mods() {
    let maps: Vec<Beatmap> = (0..made_up::OTHERS).map(|number| made_up::other(number).parse().unwrap()).collect();
    let lines = each_line_about(&maps, include_str!("values/others.txt"), mods, |line| {
        let difficulty = line.map.difficulty(line.mode, &line.mods).unwrap();
        let perfect = difficulty.perfect_score();
        line.check("star rating", 0, difficulty.stars());
        line.check("combo", 1, difficulty.max_combo().into());
        line.check("pp", 2, difficulty.pp(&perfect));
        line.check("pp of the worse play", 3, difficulty.pp(&made_up::played(&perfect, line.mode)));
        line.check("pp of the bad play", 4, difficulty.pp(&made_up::played_badly(&perfect, line.mode)));
    });
    assert_eq!(lines, 205);
}

#[test]
fn scores_from_before_lazer() {
    let lines = each_line(include_str!("values/classic.txt"), |line| {
        let best = line.map.classic_score(line.mode, &line.mods).unwrap();
        line.check("points for accuracy", 0, best.accuracy as f64);
        line.check("points for combo", 1, best.combo as f64);
        line.check("bonus", 2, best.bonus as f64);
        line.check("share of the bonus", 3, best.bonus_ratio);
        line.check("combo", 4, best.max_combo.into());
        line.check("multiplier", 5, best.multiplier);
    });
    assert_eq!(lines, 53);
}

/// One number for all notes, in whatever order they are.
fn fingerprint(notes: &Notes) -> (usize, u64) {
    let mark = |values: &[f64]| {
        values.iter().fold(0xcbf2_9ce4_8422_2325_u64, |mark, value| {
            // Adding zero makes -0 the same as 0.
            let mark = (mark ^ (value + 0.0).to_bits()).wrapping_mul(0x0100_0000_01b3);
            mark ^ (mark >> 32)
        })
    };
    let yes = |yes: bool| f64::from(u8::from(yes));
    let marks: Vec<u64> = match notes {
        Notes::Osu(notes) => notes
            .iter()
            .map(|note| {
                let ticks = if let Shape::Slider(drag) = &note.shape { drag.ticks } else { 0 };
                mark(&[note.time, note.end, note.at.x.into(), note.at.y.into(), f64::from(ticks), note.preempt])
            })
            .collect(),
        Notes::Taiko(notes) => notes
            .iter()
            .map(|note| {
                let drum = match note.drum {
                    Drum::Centre => 0.0,
                    Drum::Rim => 1.0,
                    Drum::Roll(_) => 2.0,
                    _ => 3.0,
                };
                mark(&[note.time, note.end(), drum, yes(note.strong)])
            })
            .collect(),
        Notes::Catch(fruits) => fruits.iter().map(|fruit| mark(&[fruit.time, fruit.x.into(), yes(fruit.droplet)])).collect(),
        Notes::Mania { notes, .. } => notes.iter().map(|note| mark(&[note.time, note.end, note.column.into(), yes(note.held)])).collect(),
    };
    (marks.len(), marks.into_iter().fold(0, u64::wrapping_add))
}

#[test]
fn notes_and_hit_windows() {
    let lines = each_line(include_str!("values/notes.txt"), |line| {
        let (count, mark) = fingerprint(&line.map.notes(line.mode, &line.mods).unwrap());
        line.check("number of notes", 0, count as f64);
        if cfg!(windows) {
            assert_eq!(format!("{mark:016x}"), line.values[1], "other notes: {}", line.text);
        }
        let windows = line.map.difficulty(line.mode, &line.mods).unwrap().windows();
        for (i, window) in [windows.perfect, windows.great, windows.good, windows.ok, windows.meh, windows.miss].into_iter().enumerate() {
            line.check("hit window", 2 + i, window);
        }
    });
    assert_eq!(lines, 53);
}
