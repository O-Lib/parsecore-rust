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

use parsecore::{Beatmap, Mod, Mode, Mods};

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
