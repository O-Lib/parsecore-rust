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

//! Maps in every mode.

mod made_up;

use parsecore::{Beatmap, Difficulty, Error, Mod, Mode, Mods, Notes};

#[test]
fn maps_can_be_played_in_other_modes() {
    let map: Beatmap = made_up::map(0, 100).parse().unwrap();
    let Notes::Mania { keys, notes } = map.notes(Mode::Mania, &Mods::none().with(Mod::Key4)).unwrap() else { panic!() };
    assert!(keys == 4 && notes.len() >= 100 && notes.iter().all(|note| (0..4).contains(&note.column)));
    let taiko: Beatmap = made_up::map(1, 100).parse().unwrap();
    assert_eq!(taiko.difficulty(Mode::Osu, &Mods::none()), Err(Error::WrongMode));
}

#[test]
fn only_maps_for_osu_can_be_played_in_other_modes() {
    for native in Mode::ALL {
        let map: Beatmap = made_up::map(native as u8, 50).parse().unwrap();
        for mode in Mode::ALL {
            let result = map.difficulty(mode, &Mods::none());
            if native == mode || native == Mode::Osu {
                assert!(result.unwrap().stars() > 0.0);
            } else {
                assert_eq!(result, Err(Error::WrongMode));
                assert_eq!(map.notes(mode, &Mods::none()), Err(Error::WrongMode));
            }
        }
    }
}

#[test]
fn every_mode_has_its_own_parts() {
    let map: Beatmap = made_up::map(0, 200).parse().unwrap();
    for mode in Mode::ALL {
        let fits = match map.difficulty(mode, &Mods::none()).unwrap() {
            Difficulty::Osu(osu) => mode == Mode::Osu && osu.aim > 0.0 && osu.speed > 0.0 && osu.flashlight.is_none(),
            Difficulty::Taiko(taiko) => mode == Mode::Taiko && taiko.convert && taiko.stamina > 0.0,
            Difficulty::Catch(catch) => mode == Mode::Catch && catch.convert && catch.max_combo == catch.fruits + catch.droplets,
            Difficulty::Mania(mania) => mode == Mode::Mania && mania.convert && mania.notes > 0,
        };
        assert!(fits, "{mode:?}");
    }
}

#[test]
fn a_faster_map_is_harder() {
    let map: Beatmap = made_up::map(0, 300).parse().unwrap();
    for mode in Mode::ALL {
        let stars = |mods: &str| map.difficulty(mode, &Mods::parse(mods, mode).unwrap()).unwrap().stars();
        assert!(stars("HT") < stars("NM") && stars("NM") < stars("DT"), "{mode:?}");
    }
}
