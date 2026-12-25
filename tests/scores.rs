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

//! From a play to its pp.

mod made_up;

use parsecore::{Beatmap, Hits, Mod, Mode, Mods};

#[test]
fn old_scores_tell_their_combo_breaks() {
    let map: Beatmap = made_up::map(0, 300).parse().unwrap();
    let mods = Mods::none().with(Mod::Classic);
    let difficulty = map.difficulty(Mode::Osu, &mods).unwrap();
    let best = map.classic_score(Mode::Osu, &mods).unwrap();
    let mut score = made_up::played(&difficulty.perfect_score(), Mode::Osu);
    score.combo = best.max_combo / 12;
    let mut pp = |points: i64| {
        score.classic_points = Some(points as u64);
        difficulty.pp(&score)
    };
    // The same hits, but the combo was broken more often.
    assert!(pp(best.accuracy + best.combo / 50) < pp(best.accuracy + best.combo / 2));
}

#[test]
fn old_scores_without_sliders_only_lose_combo_by_misses() {
    let map: Beatmap = made_up::other(4).parse().unwrap();
    assert_eq!(map.counts()[1], 0);
    let difficulty = map.difficulty(Mode::Osu, &Mods::none().with(Mod::Classic)).unwrap();
    let mut score = made_up::played(&difficulty.perfect_score(), Mode::Osu);
    for points in [None, Some(1), Some(1_000_000)] {
        score.classic_points = points;
        let parsecore::Performance::Osu(performance) = difficulty.performance(&score) else { panic!("not osu!") };
        assert_eq!(performance.effective_misses, f64::from(score.hits.miss));
    }
}

#[test]
fn old_scores_know_what_mods_were_worth() {
    let map: Beatmap = made_up::map(0, 100).parse().unwrap();
    for (letters, multiplier) in [("NM", 1.0), ("SO", 0.9), ("RX", 0.0), ("AP", 0.0)] {
        assert_eq!(map.classic_score(Mode::Osu, &Mods::parse(letters, Mode::Osu).unwrap()).unwrap().multiplier, multiplier);
    }
}

#[test]
fn missing_everything_is_worth_nothing() {
    for mode in Mode::ALL {
        let map: Beatmap = made_up::map(mode as u8, 100).parse().unwrap();
        let difficulty = map.difficulty(mode, &Mods::none()).unwrap();
        let mut score = difficulty.perfect_score();
        let miss = score.hits.great + score.hits.perfect;
        (score.accuracy, score.combo, score.hits) = (0.0, 0, Hits { miss, ..Hits::default() });
        assert_eq!(difficulty.pp(&score), 0.0, "{mode:?}");
    }
    // Nothing to hit at all, but points for it.
    let nothing = Beatmap::default().difficulty(Mode::Osu, &Mods::none().with(Mod::Classic)).unwrap();
    assert_eq!(nothing.pp(&parsecore::Score { classic_points: Some(1000), ..nothing.perfect_score() }), 0.0);
}

#[test]
fn mania_was_judged_differently_before_lazer() {
    // The same overall difficulty of 8.3 twice, once made for mania and once for osu!.
    for (native, mods, expected) in [
        (3, "CL", [16.5, 39.5, 72.5, 102.5, 126.5, 163.5]),
        (0, "CL", [16.5, 34.5, 67.5, 97.5, 121.5, 158.5]),
        (0, "CLEZ", [22.5, 47.5, 93.5, 135.5, 169.5, 221.5]),
        (0, "CLHR", [11.5, 24.5, 47.5, 69.5, 86.5, 112.5]),
    ] {
        let map: Beatmap = made_up::map(native, 50).parse().unwrap();
        let windows = map.difficulty(Mode::Mania, &Mods::parse(mods, Mode::Mania).unwrap()).unwrap().windows();
        assert_eq!([windows.perfect, windows.great, windows.good, windows.ok, windows.meh, windows.miss], expected, "{native} {mods}");
    }
}

#[test]
fn a_perfect_play_is_the_best_one() {
    let map: Beatmap = made_up::map(0, 300).parse().unwrap();
    for mode in Mode::ALL {
        let difficulty = map.difficulty(mode, &Mods::none()).unwrap();
        let perfect = difficulty.perfect_score();
        assert_eq!((perfect.accuracy, perfect.combo), (1.0, difficulty.max_combo()));
        assert_eq!(perfect.hits, difficulty.perfect_hits());
        assert!(difficulty.pp(&perfect) > difficulty.pp(&made_up::played(&perfect, mode)));
        assert_eq!(difficulty.pp(&perfect), difficulty.performance(&perfect).pp());
    }
}

#[test]
fn any_score_has_a_number() {
    let map: Beatmap = made_up::map(0, 60).parse().unwrap();
    for mode in Mode::ALL {
        for mods in ["NM", "FL", "CL"] {
            let difficulty = map.difficulty(mode, &Mods::parse(mods, mode).unwrap()).unwrap();
            for (accuracy, combo, misses) in [(0.0, 0, 0), (1.0, u32::MAX, 0), (0.5, 3, 1_000_000), (0.0, 0, u32::MAX)] {
                let mut score = difficulty.perfect_score();
                (score.accuracy, score.combo, score.hits.miss) = (accuracy, combo, misses);
                let pp = difficulty.pp(&score);
                assert!(pp.is_finite() && pp >= 0.0, "{mode:?} {mods} {score:?}: {pp}");
            }
            let nothing = difficulty.pp(&Default::default());
            assert!(nothing.is_finite() && nothing >= 0.0, "{mode:?} {mods}: {nothing}");
        }
    }
}
