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

//! One type for the results of all modes.

use crate::{Beatmap, ClassicScore, Error, Hits, Mod, Mode, Mods, Score, catch, classic::multiplier, mania, osu, taiko};

/// How hard a map is, in any mode.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Difficulty {
    /// osu!
    Osu(osu::Difficulty),
    /// osu!taiko
    Taiko(taiko::Difficulty),
    /// osu!catch
    Catch(catch::Difficulty),
    /// osu!mania
    Mania(mania::Difficulty),
}

/// What a play is worth, in any mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Performance {
    /// osu!
    Osu(osu::Performance),
    /// osu!taiko
    Taiko(taiko::Performance),
    /// osu!catch
    Catch(catch::Performance),
    /// osu!mania
    Mania(mania::Performance),
}

/// The notes of a map as they are played in one mode.
#[derive(Clone, Debug, PartialEq)]
pub enum Notes {
    /// osu!
    Osu(Vec<osu::Note>),
    /// osu!taiko
    Taiko(Vec<taiko::Note>),
    /// osu!catch, without tiny droplets and bananas
    Catch(Vec<catch::Catch>),
    /// osu!mania
    Mania {
        /// The number of columns.
        keys: u32,
        /// The notes, sorted by time.
        notes: Vec<mania::Note>,
    },
}

/// How many milliseconds off a hit may be for every result, in the time of the map. 0 if a mode doesn't have it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Windows {
    /// The best result, only in mania.
    pub perfect: f64,
    /// For a 300.
    pub great: f64,
    /// For a 200, only in mania.
    pub good: f64,
    /// For a 100.
    pub ok: f64,
    /// For a 50.
    pub meh: f64,
    /// Beyond this a hit is not even a miss.
    pub miss: f64,
}

macro_rules! each {
    ($value:expr, $one:ident => $result:expr) => {
        match $value {
            Difficulty::Osu($one) => $result,
            Difficulty::Taiko($one) => $result,
            Difficulty::Catch($one) => $result,
            Difficulty::Mania($one) => $result,
        }
    };
}

impl Difficulty {
    /// The star rating.
    pub fn stars(&self) -> f64 {
        each!(self, one => one.stars)
    }

    /// The highest possible combo.
    pub fn max_combo(&self) -> u32 {
        each!(self, one => one.max_combo)
    }

    /// The mods that this was worked out with.
    pub fn mods(&self) -> &Mods {
        each!(self, one => &one.mods)
    }

    /// The hits of a perfect play.
    pub fn perfect_hits(&self) -> Hits {
        each!(self, one => one.perfect_hits())
    }

    /// A perfect play.
    pub fn perfect_score(&self) -> Score {
        Score { accuracy: 1.0, combo: self.max_combo(), hits: self.perfect_hits(), classic_points: None }
    }

    /// The hit windows. In osu!catch there are none.
    pub fn windows(&self) -> Windows {
        match self {
            Self::Osu(one) => {
                let [great, ok, meh] = osu::windows(one.settings.od);
                Windows { great, ok, meh, miss: 400.0, ..Windows::default() }
            }
            Self::Taiko(one) => {
                let [great, ok, miss] = taiko::windows(one.settings.od);
                Windows { great, ok, miss, ..Windows::default() }
            }
            Self::Catch(_) => Windows::default(),
            Self::Mania(one) => {
                let [perfect, great, good, ok, meh, miss] = mania::windows(one);
                Windows { perfect, great, good, ok, meh, miss }
            }
        }
    }

    /// What a play is worth.
    pub fn performance(&self, score: &Score) -> Performance {
        match self {
            Self::Osu(one) => Performance::Osu(one.performance(score)),
            Self::Taiko(one) => Performance::Taiko(one.performance(score)),
            Self::Catch(one) => Performance::Catch(one.performance(score)),
            Self::Mania(one) => Performance::Mania(one.performance(score)),
        }
    }

    /// The performance points of a play.
    pub fn pp(&self, score: &Score) -> f64 {
        self.performance(score).pp()
    }
}

impl Performance {
    /// The performance points.
    pub fn pp(&self) -> f64 {
        match self {
            Self::Osu(one) => one.pp,
            Self::Taiko(one) => one.pp,
            Self::Catch(one) => one.pp,
            Self::Mania(one) => one.pp,
        }
    }
}

impl Beatmap {
    /// Whether the map can be played in this mode and with these mods.
    pub(crate) fn check(&self, mode: Mode, mods: &Mods) -> Result<(), Error> {
        if self.mode != Mode::Osu && self.mode != mode {
            return Err(Error::WrongMode);
        }
        match mods.iter().find(|one| matches!(one, Mod::Random | Mod::TargetPractice)) {
            Some(one) => Err(Error::NotSupported(one)),
            None => Ok(()),
        }
    }

    /// Works out how hard the map is. Maps for osu! can be rated in every mode, all others only in their own.
    pub fn difficulty(&self, mode: Mode, mods: &Mods) -> Result<Difficulty, Error> {
        self.check(mode, mods)?;
        Ok(match mode {
            Mode::Taiko => Difficulty::Taiko(taiko::difficulty(self, mods)),
            Mode::Catch => Difficulty::Catch(catch::difficulty(self, mods)),
            Mode::Mania => Difficulty::Mania(mania::difficulty(self, mods)),
            Mode::Osu => Difficulty::Osu(osu::difficulty(self, mods)),
        })
    }

    /// The notes as they are played in this mode, with all mods.
    pub fn notes(&self, mode: Mode, mods: &Mods) -> Result<Notes, Error> {
        self.check(mode, mods)?;
        Ok(match mode {
            Mode::Osu => Notes::Osu(osu::notes(self, mods)),
            Mode::Taiko => Notes::Taiko(taiko::notes(self, mods)),
            Mode::Catch => Notes::Catch(catch::notes(self, mods)),
            Mode::Mania => {
                let (keys, notes) = mania::notes(self, mods);
                Notes::Mania { keys, notes }
            }
        })
    }

    /// The points that a perfect play got before lazer.
    pub fn classic_score(&self, mode: Mode, mods: &Mods) -> Result<ClassicScore, Error> {
        self.check(mode, mods)?;
        let score = match mode {
            Mode::Osu => osu::classic(self, mods),
            Mode::Taiko => taiko::classic(self, mods),
            Mode::Catch => catch::classic(self, mods),
            Mode::Mania => return Ok(mania::classic(self, mods)),
        };
        Ok(ClassicScore { multiplier: multiplier(mods, mode), ..score })
    }
}
