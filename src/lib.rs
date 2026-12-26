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

#![doc = include_str!("../README.md")]

pub mod catch;
mod classic;
mod gradual;
pub mod mania;
mod map;
mod math;
mod mods;
pub mod osu;
mod path;
mod result;
mod score;
mod skill;
mod slider;
pub mod taiko;

pub use classic::ClassicScore;
pub use gradual::{Gradual, Moment, Skill, Strains};
pub use map::{
    Bank, Beat, Beatmap, Break, Effect, Extras, HitObject, Kind, Metadata, Mode, Settings, Slider, Sound, SoundSet, Speed, Timing,
};
pub use math::Point;
pub use mods::{Mod, ModKind, Mods, Value};
pub use path::{Curve, Node, Path};
pub use result::{Difficulty, Notes, Performance, Windows};
pub use score::{Hits, Score};

/// What can go wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// These letters are no mod of this mode.
    UnknownMod(String),
    /// A setting of a mod got a value that it can't have.
    BadSetting(String),
    /// The result would depend on chance, or on something that this library doesn't know.
    NotSupported(Mod),
    /// Maps that weren't made for osu! can only be played in their own mode.
    WrongMode,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownMod(letters) => write!(f, "there is no mod {letters} in this mode"),
            Self::BadSetting(setting) => write!(f, "{setting} can't have this value"),
            Self::NotSupported(one) => write!(f, "{} isn't supported", one.name()),
            Self::WrongMode => f.write_str("this map can only be played in its own mode"),
        }
    }
}

impl std::error::Error for Error {}
