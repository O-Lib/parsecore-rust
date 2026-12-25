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

//! Live pp and strain graphs.

mod made_up;

use parsecore::{Beatmap, Difficulty, Error, Gradual, Mod, Mode, Mods, Skill};

fn map(mode: Mode, objects: u32) -> Beatmap {
    made_up::map(mode as u8, objects).parse().unwrap()
}

#[test]
fn the_last_moment_is_the_whole_map() {
    for native in Mode::ALL {
        let map = map(native, 120);
        for mode in Mode::ALL.into_iter().filter(|mode| native == Mode::Osu || native == *mode) {
            for letters in ["", "HDDT", "HRFL", "RX"] {
                let Ok(mods) = Mods::parse(letters, mode) else { continue };
                let whole = map.difficulty(mode, &mods).unwrap();
                let gradual = map.gradual(mode, &mods).unwrap();
                assert!(gradual.len() >= 120);
                assert_eq!(gradual.last().unwrap().difficulty, whole, "{mode:?} {letters}");
            }
        }
    }
}

#[test]
fn moments_count_what_was_played() {
    let map = map(Mode::Osu, 60);
    let whole = map.difficulty(Mode::Osu, &Mods::none()).unwrap();
    let mut before = 0;
    for (i, moment) in map.gradual(Mode::Osu, &Mods::none()).unwrap().enumerate() {
        let Difficulty::Osu(osu) = moment.difficulty else { panic!() };
        assert_eq!((osu.circles + osu.sliders + osu.spinners) as usize, i + 1);
        assert!((moment.time - map.objects[i].end()).abs() < 0.01);
        assert!(osu.max_combo > before && osu.max_combo <= whole.max_combo());
        assert!(moment.difficulty.pp(&moment.difficulty.perfect_score()).is_finite());
        before = osu.max_combo;
    }
    assert_eq!(before, whole.max_combo());
}

#[test]
fn objects_can_be_skipped() {
    for mode in Mode::ALL {
        let map = map(Mode::Osu, 80);
        let new = || map.gradual(mode, &Mods::none()).unwrap();
        let all: Vec<_> = new().collect();
        let mut some = new();
        assert_eq!(some.size_hint(), (all.len(), Some(all.len())));
        assert_eq!(some.next(), Some(all[0]));
        assert_eq!(some.nth(30), Some(all[31]));
        assert_eq!(some.next(), Some(all[32]));
        assert_eq!(some.len(), all.len() - 33);
        assert_eq!(some.nth(all.len()), None);
        assert_eq!(some.next(), None);
        assert_eq!((new().count(), new().last()), (all.len(), all.last().copied()));
    }
}

#[test]
fn fruits_during_a_slider_are_rated_with_it() {
    let text = "osu file format v14\n[Difficulty]\nSliderMultiplier:1\n[TimingPoints]\n0,500,4,2,1,60,1,0\n[HitObjects]\n\
                0,0,0,1,0\n0,0,500,2,0,L|400:0,1,400\n300,300,1000,1,0\n0,300,1500,1,0\n300,0,3000,1,0\n";
    let gradual = Beatmap::from_text(text).gradual(Mode::Catch, &Mods::none()).unwrap();
    let (stars, combo): (Vec<_>, Vec<_>) = gradual.map(|moment| (moment.difficulty.stars(), moment.difficulty.max_combo())).unzip();
    // The slider lasts until 2500. The two circles during it already count for the stars, but not yet for the combo.
    assert!(stars[0] == 0.0 && stars[1] > 0.0 && stars[1] == stars[2] && stars[2] == stars[3]);
    assert!(combo.is_sorted_by(|a, b| a < b));
}

#[test]
fn every_skill_has_a_value_for_every_note() {
    let skills = |mode: Mode, mods: &str| {
        let map = map(mode, 100);
        let strains = map.strains(mode, &Mods::parse(mods, mode).unwrap()).unwrap();
        assert!(strains.times.len() >= 98 && strains.times.is_sorted());
        for (skill, values) in &strains.skills {
            assert_eq!(values.len(), strains.times.len());
            assert!(values.iter().any(|value| *value > 0.0), "{skill:?}");
        }
        strains.skills.iter().map(|(skill, _)| *skill).collect::<Vec<_>>()
    };
    assert_eq!(skills(Mode::Osu, ""), [Skill::Aim, Skill::AimWithoutSliders, Skill::Speed, Skill::Reading]);
    assert_eq!(skills(Mode::Osu, "FL").last(), Some(&Skill::Flashlight));
    assert_eq!(skills(Mode::Taiko, ""), [Skill::Rhythm, Skill::Reading, Skill::Colour, Skill::Stamina]);
    assert_eq!(skills(Mode::Catch, ""), [Skill::Movement]);
    assert_eq!(skills(Mode::Mania, ""), [Skill::Keys]);
}

#[test]
fn times_are_those_of_the_map() {
    let map = map(Mode::Osu, 50);
    let strains = map.strains(Mode::Osu, &Mods::none().with(Mod::DoubleTime)).unwrap();
    let times: Vec<f64> = map.objects.iter().skip(1).map(|object| object.time).collect();
    assert_eq!(strains.times, times);
}

#[test]
fn bars_keep_the_highest_values() {
    let strains = map(Mode::Osu, 200).strains(Mode::Osu, &Mods::none()).unwrap();
    let bars = strains.bars(40);
    assert!(bars.times.len() == 40 && bars.times[0] == strains.times[0]);
    let highest = |values: &[f64]| values.iter().copied().fold(0.0, f64::max);
    for ((skill, bars), (same, all)) in bars.skills.iter().zip(&strains.skills) {
        assert_eq!((skill, bars.len(), highest(bars)), (same, 40, highest(all)));
    }
    assert!(strains.bars(0).times.is_empty());
}

#[test]
fn short_maps_have_little_to_show() {
    for mode in Mode::ALL {
        let empty = Beatmap::default();
        assert_eq!(empty.gradual(mode, &Mods::none()).unwrap().last(), None);
        assert!(empty.strains(mode, &Mods::none()).unwrap().bars(10).times.is_empty());
        let one = Beatmap::from_text("[HitObjects]\n256,192,1000,1,0\n");
        assert_eq!(one.gradual(mode, &Mods::none()).unwrap().map(|moment| moment.difficulty.max_combo()).collect::<Vec<_>>(), [1]);
        assert!(one.strains(mode, &Mods::none()).unwrap().times.is_empty());
        let three = Beatmap::from_text("[HitObjects]\n0,0,1000,1,0\n90,0,1200,1,0\n0,90,1400,1,0\n");
        assert_eq!(three.strains(mode, &Mods::none()).unwrap().bars(3).times.len(), 3);
    }
}

#[test]
fn looking_at_sliders_changes_nothing() {
    for mode in Mode::ALL {
        for letters in ["", "HR"] {
            let mods = Mods::parse(letters, Mode::Osu).unwrap();
            let map = map(Mode::Osu, 150);
            let before = map.difficulty(mode, &mods).unwrap();
            // From now on the map knows the lines of its sliders.
            assert!(map.objects.iter().all(|object| object.end() >= object.time));
            assert_eq!(map.difficulty(mode, &mods).unwrap(), before);
        }
    }
}

#[test]
fn rating_a_map_again_changes_nothing() {
    for mode in Mode::ALL {
        for letters in ["", "HR"] {
            let mods = Mods::parse(letters, Mode::Osu).unwrap();
            let again = map(Mode::Osu, 150);
            // The map keeps the lines of its sliders from the second time on.
            for _ in 0..4 {
                assert_eq!(again.difficulty(mode, &mods).unwrap(), map(Mode::Osu, 150).difficulty(mode, &mods).unwrap());
            }
        }
    }
}

#[test]
fn notes_can_be_out_of_order() {
    let mut map = map(Mode::Osu, 150);
    map.objects.reverse();
    for mode in Mode::ALL {
        let whole = map.difficulty(mode, &Mods::none()).unwrap();
        assert_eq!(whole.max_combo(), map.gradual(mode, &Mods::none()).unwrap().last().unwrap().difficulty.max_combo());
    }
}

#[test]
fn what_cannot_be_rated_says_why() {
    let map = map(Mode::Taiko, 20);
    assert_eq!(map.gradual(Mode::Osu, &Mods::none()).unwrap_err(), Error::WrongMode);
    assert_eq!(map.strains(Mode::Taiko, &Mods::none().with(Mod::Random)), Err(Error::NotSupported(Mod::Random)));
}

#[test]
fn a_running_play_can_move_to_another_thread() {
    fn can_move<T: Send + Sync>(_: &T) {}
    let gradual: Gradual = map(Mode::Osu, 20).gradual(Mode::Osu, &Mods::none()).unwrap();
    can_move(&gradual);
    assert_eq!(format!("{gradual:?}"), "Gradual { objects: 0, left: 20, .. }");
}
