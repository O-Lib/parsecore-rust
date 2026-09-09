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

//! What the player achieved on a beatmap.

use std::collections::HashMap;

use crate::Beatmaps::BeatmapDifficulty::BeatmapDifficulty;
use crate::Rulesets::Mods::Mod::Mod;
use crate::Rulesets::Scoring::HitResult::HitResult;

/// What the player achieved on a beatmap.
#[derive(Debug, Default)]
pub struct ScoreInfo {
    /// How accurately the beatmap was played, from zero to one.
    pub Accuracy: f64,
    /// The highest combo reached.
    pub MaxCombo: i32,
    /// Which mode the score was set in.
    pub RulesetID: i32,
    /// The score the game recorded.
    pub TotalScore: i64,
    /// The total the classic client recorded.
    ///
    /// A score set on the modern client has none, and its absence is what
    /// tells the two apart.
    pub LegacyTotalScore: Option<i64>,
    /// The mods the score was set with.
    pub Mods: Vec<Box<dyn Mod>>,
    /// The beatmap's settings as the score was played on them.
    pub BeatmapDifficulty: BeatmapDifficulty,
    /// How many of each judgement the player earned.
    pub Statistics: HashMap<HitResult, i32>,
    /// How many of each judgement a perfect play would earn.
    pub MaximumStatistics: HashMap<HitResult, i32>,
}

impl ScoreInfo {
    /// Create a score with nothing played yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            Accuracy: 1.0,
            ..Self::default()
        }
    }

    /// Return how many times a judgement was earned.
    #[must_use]
    pub fn GetCount(&self, result: HitResult) -> i32 {
        self.Statistics.get(&result).copied().unwrap_or(0)
    }
}
