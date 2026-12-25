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

//! Mods and their settings.

mod made_up;

use parsecore::{Beatmap, Difficulty, Error, Mod, Mode, Mods, Notes, Settings};

#[test]
fn mods_are_read_in_every_way() {
    let mods = Mods::parse("HDDT", Mode::Osu).unwrap();
    assert_eq!(mods, Mods::parse("dt, hd", Mode::Osu).unwrap());
    assert_eq!(mods, Mods::from_bits(8 | 64, Mode::Osu));
    assert_eq!(mods, [Mod::Hidden, Mod::DoubleTime].into_iter().collect());
    assert_eq!((mods.rate(), mods.to_string().as_str()), (1.5, "HDDT"));
    assert_eq!(Mods::parse("4K", Mode::Osu), Err(Error::UnknownMod("4K".into())));
    assert_eq!(Mods::parse("EZHR", Mode::Osu).unwrap().clash(), Some((Mod::Easy, Mod::HardRock)));
}

#[test]
fn speed_can_be_set() {
    let map: Beatmap = made_up::map(0, 200).parse().unwrap();
    let stars = |mods: &Mods| map.difficulty(Mode::Osu, mods).unwrap().stars();
    let mut mods = Mods::none().with(Mod::DoubleTime);
    let usual = stars(&mods);
    mods.set(Mod::DoubleTime, "speed_change", 1.2).unwrap();
    assert!(stars(&Mods::none()) < stars(&mods) && stars(&mods) < usual);
    assert!(mods.set(Mod::DoubleTime, "speed_change", true).is_err());
}

#[test]
fn settings_are_rounded_like_in_osu() {
    let mut mods = Mods::none();
    for (speed, rounded) in [(1.035, 1.04), (1.245, 1.24), (1.3, 1.3)] {
        mods.set(Mod::DoubleTime, "speed_change", speed).unwrap();
        assert_eq!(mods.rate(), rounded);
    }

    // Notes are seen for 374 milliseconds in osu!, not for 375.
    let map: Beatmap = made_up::map(0, 10).parse().unwrap();
    let mut mods = Mods::none();
    mods.set(Mod::Adjust, "approach_rate", 10.5).unwrap();
    let Notes::Osu(notes) = map.notes(Mode::Osu, &mods).unwrap() else { panic!("not osu!") };
    assert!(notes.iter().all(|note| note.preempt == 374.0));
}

#[test]
fn deflate_and_magnetised_are_rounded_too() {
    let with = |one: Mod, name: &str, value: f64| {
        let mut mods = Mods::none();
        mods.set(one, name, value).unwrap();
        mods
    };
    for (one, name, value, rounded) in [(Mod::Deflate, "start_scale", 3.04, 3.0), (Mod::Magnetised, "attraction_strength", 0.46, 0.45)] {
        assert_eq!(with(one, name, value), with(one, name, rounded));
        assert_ne!(with(one, name, value), Mods::none().with(one));
    }
}

#[test]
fn only_approach_circles_can_be_hidden() {
    let map: Beatmap = made_up::map(0, 200).parse().unwrap();
    let flashlight = |mods: &Mods| match map.difficulty(Mode::Osu, mods).unwrap() {
        Difficulty::Osu(osu) => osu.flashlight,
        _ => panic!("not osu!"),
    };
    let mut mods = Mods::parse("FL", Mode::Osu).unwrap();
    let without = flashlight(&mods);
    mods.set(Mod::Hidden, "only_fade_approach_circles", true).unwrap();
    let approach = flashlight(&mods);
    mods.set(Mod::Hidden, "only_fade_approach_circles", false).unwrap();
    assert!(without < approach && approach < flashlight(&mods));
}

#[test]
fn every_mod_is_known_by_its_letters() {
    for mode in Mode::ALL {
        for one in Mod::all(mode) {
            assert_eq!(Mod::find(one.letters(), mode), Some(one));
            assert_eq!(Mods::parse(one.letters(), mode).unwrap().iter().collect::<Vec<_>>(), [one]);
        }
    }
    assert_eq!(Mod::find("4K", Mode::Osu), None);
}

#[test]
fn every_mod_can_be_rated_or_says_why_not() {
    for mode in Mode::ALL {
        let map: Beatmap = made_up::map(mode as u8, 60).parse().unwrap();
        for one in Mod::all(mode) {
            match map.difficulty(mode, &Mods::none().with(one)) {
                Ok(difficulty) => assert!(difficulty.stars().is_finite() && difficulty.mods().has(one), "{one:?}"),
                Err(error) => assert_eq!(error, Error::NotSupported(one)),
            }
        }
    }
}

#[test]
fn settings_of_a_map_change() {
    let map = Settings { cs: 4.0, od: 8.0, ar: 9.0, hp: 6.0, ..Settings::default() };
    let hard = Mods::none().with(Mod::HardRock).apply(map, Mode::Osu);
    assert_eq!((hard.cs, hard.od, hard.ar, hard.hp), (5.2, 10.0, 10.0, 8.4));
    let easy = Mods::none().with(Mod::Easy).apply(map, Mode::Osu);
    assert_eq!((easy.cs, easy.od, easy.ar, easy.hp), (2.0, 4.0, 4.5, 3.0));
    let mut own = Mods::none();
    own.set(Mod::Adjust, "approach_rate", 10.3).unwrap();
    let changed = own.apply(map, Mode::Osu);
    assert_eq!((changed.ar, changed.cs), (10.3, 4.0));
    own.set(Mod::Adjust, "approach_rate", -2.0).unwrap();
    assert_eq!((own.apply(map, Mode::Osu).ar, own.apply(map, Mode::Catch).ar), (-2.0, 0.0));
}
