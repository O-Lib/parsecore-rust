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

//! Files from strangers can contain anything.

mod made_up;

use parsecore::{Beatmap, Mode, Mods};

fn with_objects(objects: &str) -> Beatmap {
    let text = format!("osu file format v14\n\n[TimingPoints]\n0,300,4,2,0,60,1,0\n\n[HitObjects]\n{objects}");
    Beatmap::from_text(&text)
}

#[test]
fn nonsense_is_left_out() {
    let map = with_objects("hello\n1,2\n100,100,NaN,1,0\n100,100,1000,1,0,0:0:0:0:\n5,5,2000,2,0,B|?:1,1,10\n9,9,3000,1,0");
    assert_eq!(map.objects.len(), 2);
    for text in ["", "\u{feff}", "[HitObjects]", "osu file format v\n[", "[HitObjects]\n,,,,,,,,,,,,,", "\0\0\0"] {
        let map = Beatmap::from_text(text);
        assert!(map.objects.is_empty());
        for mode in Mode::ALL {
            assert_eq!(map.difficulty(mode, &Mods::none()).unwrap().stars(), 0.0);
        }
    }
}

#[test]
fn a_single_object_is_enough() {
    for object in ["9,9,900,1,0", "9,9,900,2,0,L|99:9,1,90", "256,192,900,12,0,1900"] {
        let map = with_objects(object);
        for mode in Mode::ALL {
            let difficulty = map.difficulty(mode, &Mods::none()).unwrap();
            let pp = difficulty.pp(&difficulty.perfect_score());
            assert!(difficulty.stars().is_finite() && pp.is_finite() && pp >= 0.0, "{mode:?} {object}: {pp}");
        }
    }
}

#[test]
fn a_short_file_can_not_ask_for_too_much() {
    assert!(with_objects("0,0,0,2,0,L|300:300,9000,131072\n0,0,0,2,0,L|300:300,9000,131072").is_extreme());
    assert!(with_objects("0,0,0,1,0\n0,0,2000000000,1,0").is_extreme());
    assert!(!made_up::map(0, 3000).parse::<Beatmap>().unwrap().is_extreme());
}

/// Takes made-up maps apart and puts them together wrongly. None of that may panic.
#[test]
fn broken_maps_do_no_harm() {
    let mut seed = 44_u64;
    let mut next = |most: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % most
    };
    let maps = [0, 1, 2, 3].map(|mode| made_up::map(mode, 40));
    let odd = ["", "-1", "0", "NaN", "1e308", "-2147483648", "99999999999", "|", ":", ",", "B|0:0", "\u{1f3b5}", "\n", "[HitObjects]"];
    let mut rated = 0;
    for _ in 0..1500 {
        let mut text = maps[next(4)].clone();
        for _ in 0..=next(6) {
            let ends = |at: usize| text[at..].find([',', '|', ':', '\n']).map_or(text.len(), |length| at + length);
            let start = ends(next(text.len()));
            let end = if start < text.len() { ends(start + 1) } else { start };
            text.replace_range((start + 1).min(end)..end, odd[next(odd.len())]);
        }
        let map = Beatmap::from_text(&text);
        assert_eq!(Beatmap::from_text(&map.to_text()).objects.len(), map.objects.len());
        if map.is_extreme() {
            continue;
        }
        for mode in Mode::ALL {
            if let Ok(difficulty) = map.difficulty(mode, &Mods::none()) {
                let _ = difficulty.pp(&difficulty.perfect_score());
                let _ = map.classic_score(mode, &Mods::none());
                rated += 1;
            }
        }
    }
    assert!(rated > 1000);
}
