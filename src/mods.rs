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

//! Mods, their settings and what they do to the settings of a map.

use std::fmt;

use crate::{
    Error,
    map::{Mode, Settings},
    math::within,
};

/// osu! has this mod.
const O: u8 = 1;
/// osu!taiko has this mod.
const T: u8 = 2;
/// osu!catch has this mod.
const C: u8 = 4;
/// osu!mania has this mod.
const M: u8 = 8;
/// Every mode has this mod.
const ALL: u8 = O | T | C | M;

macro_rules! mods {
    ($($variant:ident $short:literal $name:literal $kind:ident $modes:expr;)*) => {
        /// A mod of any mode.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Mod {
            $(#[doc = $name] $variant,)*
        }

        const TABLE: &[(Mod, &str, &str, ModKind, u8)] = &[$((Mod::$variant, $short, $name, ModKind::$kind, $modes),)*];
    };
}

mods! {
    Easy "EZ" "Easy" Easier ALL;
    NoFail "NF" "No Fail" Easier ALL;
    HalfTime "HT" "Half Time" Easier ALL;
    Daycore "DC" "Daycore" Easier ALL;
    Hidden "HD" "Hidden" Harder ALL;
    HardRock "HR" "Hard Rock" Harder ALL;
    SuddenDeath "SD" "Sudden Death" Harder ALL;
    Perfect "PF" "Perfect" Harder ALL;
    DoubleTime "DT" "Double Time" Harder ALL;
    Nightcore "NC" "Nightcore" Harder ALL;
    Flashlight "FL" "Flashlight" Harder ALL;
    Accuracy "AC" "Accuracy Challenge" Harder ALL;
    Classic "CL" "Classic" Conversion ALL;
    Adjust "DA" "Difficulty Adjust" Conversion ALL;
    Autoplay "AT" "Autoplay" Automation ALL;
    Cinema "CN" "Cinema" Automation ALL;
    WindUp "WU" "Wind Up" Fun ALL;
    WindDown "WD" "Wind Down" Fun ALL;
    Muted "MU" "Muted" Fun ALL;
    ScoreV2 "SV2" "Score V2" System ALL;
    Relax "RX" "Relax" Automation O | T | C;
    AdaptiveSpeed "AS" "Adaptive Speed" Fun O | T | M;
    Mirror "MR" "Mirror" Conversion O | C | M;
    Random "RD" "Random" Conversion O | T | M;
    SingleTap "SG" "Single Tap" Conversion O | T;
    NoScope "NS" "No Scope" Fun O | C;
    Synesthesia "SY" "Synesthesia" Fun O | C;
    ConstantSpeed "CS" "Constant Speed" Conversion T | M;
    Traceable "TC" "Traceable" Harder O;
    Blinds "BL" "Blinds" Harder O;
    StrictTracking "ST" "Strict Tracking" Harder O;
    Autopilot "AP" "Autopilot" Automation O;
    SpunOut "SO" "Spun Out" Automation O;
    TargetPractice "TP" "Target Practice" Conversion O;
    Alternate "AL" "Alternate" Conversion O;
    Transform "TR" "Transform" Fun O;
    Wiggle "WG" "Wiggle" Fun O;
    SpinIn "SI" "Spin In" Fun O;
    Grow "GR" "Grow" Fun O;
    Deflate "DF" "Deflate" Fun O;
    BarrelRoll "BR" "Barrel Roll" Fun O;
    ApproachDifferent "AD" "Approach Different" Fun O;
    Magnetised "MG" "Magnetised" Fun O;
    Repel "RP" "Repel" Fun O;
    FreezeFrame "FR" "Freeze Frame" Fun O;
    Bubbles "BU" "Bubbles" Fun O;
    Depth "DP" "Depth" Fun O;
    Bloom "BM" "Bloom" Fun O;
    TouchDevice "TD" "Touch Device" System O;
    Swap "SW" "Swap" Conversion T;
    SimplifiedRhythm "SR" "Simplified Rhythm" Conversion T;
    FloatingFruits "FF" "Floating Fruits" Fun C;
    MovingFast "MF" "Moving Fast" Fun C;
    NoRelease "NR" "No Release" Easier M;
    FadeIn "FI" "Fade In" Harder M;
    Cover "CO" "Cover" Harder M;
    DualStages "DS" "Dual Stages" Conversion M;
    Invert "IN" "Invert" Conversion M;
    HoldOff "HO" "Hold Off" Conversion M;
    Key1 "1K" "One Key" Conversion M;
    Key2 "2K" "Two Keys" Conversion M;
    Key3 "3K" "Three Keys" Conversion M;
    Key4 "4K" "Four Keys" Conversion M;
    Key5 "5K" "Five Keys" Conversion M;
    Key6 "6K" "Six Keys" Conversion M;
    Key7 "7K" "Seven Keys" Conversion M;
    Key8 "8K" "Eight Keys" Conversion M;
    Key9 "9K" "Nine Keys" Conversion M;
    Key10 "10K" "Ten Keys" Conversion M;
}

/// What a mod is there for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModKind {
    /// Makes a map easier.
    Easier,
    /// Makes a map harder.
    Harder,
    /// Changes how it is played.
    Conversion,
    /// Plays a part of it by itself.
    Automation,
    /// For fun.
    Fun,
    /// Set by the game.
    System,
}

impl Mod {
    /// The mod with these letters, in this mode.
    pub fn find(letters: &str, mode: Mode) -> Option<Self> {
        TABLE.iter().find(|row| row.1.eq_ignore_ascii_case(letters) && row.0.is_in(mode)).map(|row| row.0)
    }

    /// Every mod of a mode.
    pub fn all(mode: Mode) -> impl Iterator<Item = Self> {
        TABLE.iter().map(|row| row.0).filter(move |one| one.is_in(mode))
    }

    /// Whether a mode has this mod.
    fn is_in(self, mode: Mode) -> bool {
        TABLE[self as usize].4 & 1 << mode as u8 != 0
    }

    /// Its letters, like `HD`.
    pub fn letters(self) -> &'static str {
        TABLE[self as usize].1
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        TABLE[self as usize].2
    }

    /// What it is there for.
    pub fn kind(self) -> ModKind {
        TABLE[self as usize].3
    }

    /// Whether it changes the speed of the music.
    fn changes_rate(self) -> bool {
        use Mod::*;
        matches!(self, DoubleTime | Nightcore | HalfTime | Daycore | WindUp | WindDown | AdaptiveSpeed)
    }

    /// How many keys it asks for, if it is a key mod.
    fn keys(self) -> Option<u32> {
        let number = (self as u8).checked_sub(Self::Key1 as u8)?;
        (number < 10).then_some(u32::from(number) + 1)
    }

    /// Whether two mods can't be used together.
    pub fn clashes_with(self, other: Self) -> bool {
        use Mod::*;
        if self == other {
            return false;
        }
        let pair = |a, b| (self, other) == (a, b) || (self, other) == (b, a);
        self.changes_rate() && other.changes_rate()
            || self.keys().is_some() && other.keys().is_some()
            || pair(Easy, HardRock)
            || pair(SuddenDeath, Perfect)
            || pair(HardRock, Mirror)
            || pair(Hidden, Traceable)
            || pair(Blinds, Flashlight)
            || pair(Autoplay, TouchDevice)
            || pair(SpunOut, Autoplay)
            || pair(SpunOut, Autopilot)
            || pair(TouchDevice, Autopilot)
            || [Relax, Autopilot, Magnetised, Autoplay].contains(&self) && [Relax, Autopilot, Magnetised, Autoplay].contains(&other)
    }
}

/// The value of a setting of a mod.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    /// A number.
    Number(f64),
    /// On or off.
    Switch(bool),
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Switch(value)
    }
}

/// Mods and their settings.
///
/// ```
/// use parsecore::{Mod, Mode, Mods};
///
/// let mut mods = Mods::parse("HDDT", Mode::Osu)?;
/// mods.set(Mod::DoubleTime, "speed_change", 1.3)?;
/// assert_eq!(mods.rate(), 1.3);
/// # Ok::<(), parsecore::Error>(())
/// ```
#[derive(Clone, Copy, PartialEq)]
pub struct Mods {
    on: u128,
    rate: f64,
    /// Where Wind Up and Wind Down end.
    last_rate: f64,
    cs: Option<f32>,
    ar: Option<f32>,
    od: Option<f32>,
    hp: Option<f32>,
    scroll: Option<f32>,
    /// Difficulty Adjust moves fruits like Hard Rock.
    pub(crate) hard_rock_offsets: bool,
    /// Mirror turns the map over from left to right, from top to bottom.
    pub(crate) mirror: (bool, bool),
    /// Classic judges slider heads like osu! did before lazer.
    pub(crate) easy_heads: bool,
    /// Hidden only hides the approach circles.
    pub(crate) only_approach: bool,
    /// Deflate starts with circles of this size.
    pub(crate) start_scale: f32,
    /// How strongly Magnetised pulls.
    pub(crate) pull: f32,
    /// What Simplified Rhythm makes simpler: thirds, sixths and eighths of a beat.
    pub(crate) simpler: [bool; 3],
}

impl Default for Mods {
    fn default() -> Self {
        Self {
            on: 0,
            rate: 1.0,
            last_rate: 1.0,
            cs: None,
            ar: None,
            od: None,
            hp: None,
            scroll: None,
            hard_rock_offsets: false,
            mirror: (true, false),
            easy_heads: true,
            only_approach: false,
            start_scale: 2.0,
            pull: 0.5,
            simpler: [false, true, false],
        }
    }
}

impl Mods {
    /// No mods.
    pub fn none() -> Self {
        Self::default()
    }

    /// Reads letters like `HDDT` or `HD, DT`.
    pub fn parse(letters: &str, mode: Mode) -> Result<Self, Error> {
        let mut mods = Self::default();
        let clean: String = letters.chars().filter(char::is_ascii_alphanumeric).collect();
        let mut rest = clean.as_str();
        while !rest.is_empty() {
            let found = [3, 2].into_iter().find_map(|length| {
                let (one, after) = rest.split_at_checked(length)?;
                Some((Mod::find(one, mode)?, after))
            });
            match found {
                Some((one, after)) => {
                    mods.add(one);
                    rest = after;
                }
                None if rest.eq_ignore_ascii_case("NM") => break,
                None => return Err(Error::UnknownMod(rest.into())),
            }
        }
        Ok(mods)
    }

    /// Reads the number that osu! used for mods before lazer. Add [`Mod::Classic`] for scores of that time.
    pub fn from_bits(bits: u32, mode: Mode) -> Self {
        use Mod::*;
        const BITS: [(u32, Mod); 31] = [
            (0, NoFail),
            (1, Easy),
            (2, TouchDevice),
            (3, Hidden),
            (4, HardRock),
            (5, SuddenDeath),
            (6, DoubleTime),
            (7, Relax),
            (8, HalfTime),
            (9, Nightcore),
            (10, Flashlight),
            (11, Autoplay),
            (12, SpunOut),
            (13, Autopilot),
            (14, Perfect),
            (15, Key4),
            (16, Key5),
            (17, Key6),
            (18, Key7),
            (19, Key8),
            (20, FadeIn),
            (21, Random),
            (22, Cinema),
            (23, TargetPractice),
            (24, Key9),
            (25, DualStages),
            (26, Key1),
            (27, Key3),
            (28, Key2),
            (29, ScoreV2),
            (30, Mirror),
        ];
        let mut mods = Self::default();
        for (bit, one) in BITS {
            let doubled = one == DoubleTime && bits & 1 << 9 != 0 || one == SuddenDeath && bits & 1 << 14 != 0;
            if bits & 1 << bit != 0 && !doubled && one.is_in(mode) {
                mods.add(one);
            }
        }
        mods
    }

    /// Adds a mod with its usual settings.
    pub fn add(&mut self, one: Mod) {
        self.on |= 1 << one as u8;
        match one {
            Mod::DoubleTime | Mod::Nightcore => self.rate = 1.5,
            Mod::HalfTime | Mod::Daycore => self.rate = 0.75,
            Mod::WindUp => self.last_rate = 1.5,
            Mod::WindDown => self.last_rate = 0.75,
            _ => {}
        }
    }

    /// The same mods and one more.
    pub fn with(mut self, one: Mod) -> Self {
        self.add(one);
        self
    }

    /// Whether a mod is on.
    pub fn has(&self, one: Mod) -> bool {
        self.on & 1 << one as u8 != 0
    }

    /// The mods that are on.
    pub fn iter(&self) -> impl Iterator<Item = Mod> + '_ {
        TABLE.iter().map(|row| row.0).filter(|one| self.has(*one))
    }

    /// Changes a setting. The names are the ones of the osu! API, like `speed_change` or `circle_size`.
    ///
    /// The mod is added if it isn't on yet. Numbers are kept inside of what osu! allows. Settings that only
    /// change how the game looks or sounds do nothing.
    pub fn set(&mut self, one: Mod, name: &str, value: impl Into<Value>) -> Result<(), Error> {
        let value = value.into();
        let wrong = || Error::BadSetting(format!("{one:?} {name}"));
        let number = || match value {
            Value::Number(number) if !number.is_nan() => Ok(number),
            _ => Err(wrong()),
        };
        let switch = || match value {
            Value::Switch(on) => Ok(on),
            Value::Number(_) => Err(wrong()),
        };
        let limit = |low: f64, high: f64| number().map(|number| Some(number.clamp(low, high) as f32));
        // Rounded to one of `parts` steps between two whole numbers. 1.035 has to be exactly in the middle of two
        // hundredths, so what a computer gets wrong in the last digits goes first.
        let steps = |low: f64, high: f64, parts: f64| {
            number().map(|number| ((number.clamp(low, high) * parts * 1e10).round() / 1e10).round_ties_even() / parts)
        };
        let hundredths = |low: f64, high: f64| steps(low, high, 100.0);
        if !self.has(one) {
            self.add(one);
        }
        match (one, name) {
            (_, "speed_change" | "initial_rate") if one.changes_rate() => {
                self.rate = match one {
                    Mod::DoubleTime | Mod::Nightcore | Mod::WindDown => hundredths(if one == Mod::WindDown { 0.51 } else { 1.01 }, 2.0)?,
                    Mod::HalfTime | Mod::Daycore => hundredths(0.5, 0.99)?,
                    Mod::WindUp => hundredths(0.5, 1.99)?,
                    _ => hundredths(0.5, 2.0)?,
                };
                match one {
                    Mod::WindUp => self.last_rate = self.last_rate.max(self.rate + 0.01),
                    Mod::WindDown => self.last_rate = self.last_rate.min(self.rate - 0.01),
                    _ => {}
                }
            }
            (Mod::WindUp, "final_rate") => {
                self.last_rate = hundredths(0.51, 2.0)?;
                self.rate = self.rate.min(self.last_rate - 0.01);
            }
            (Mod::WindDown, "final_rate") => {
                self.last_rate = hundredths(0.5, 1.99)?;
                self.rate = self.rate.max(self.last_rate + 0.01);
            }
            (Mod::Adjust, "circle_size") => self.cs = limit(0.0, 11.0)?,
            (Mod::Adjust, "approach_rate") => self.ar = limit(-10.0, 11.0)?,
            (Mod::Adjust, "overall_difficulty") => self.od = limit(0.0, 11.0)?,
            (Mod::Adjust, "drain_rate") => self.hp = limit(0.0, 11.0)?,
            (Mod::Adjust, "scroll_speed") => self.scroll = limit(0.25, 4.0)?,
            (Mod::Adjust, "hard_rock_offsets") => self.hard_rock_offsets = switch()?,
            (Mod::Mirror, "reflection") => {
                self.mirror = match number()? {
                    0.0 => (true, false),
                    1.0 => (false, true),
                    2.0 => (true, true),
                    _ => return Err(wrong()),
                }
            }
            (Mod::Classic, "no_slider_head_accuracy") => self.easy_heads = switch()?,
            (Mod::Hidden, "only_fade_approach_circles") => self.only_approach = switch()?,
            (Mod::Deflate, "start_scale") => {
                self.start_scale = steps(1.0, 25.0, 10.0)? as f32;
            }
            (Mod::Magnetised, "attraction_strength") => {
                self.pull = steps(0.05, 1.0, 20.0)? as f32;
            }
            (Mod::SimplifiedRhythm, "one_third_conversion") => self.simpler[0] = switch()?,
            (Mod::SimplifiedRhythm, "one_sixth_conversion") => self.simpler[1] = switch()?,
            (Mod::SimplifiedRhythm, "one_eighth_conversion") => self.simpler[2] = switch()?,
            _ => {}
        }
        Ok(())
    }

    /// How fast the music is, 1.0 without mods. Speeds that change count as fast as they start.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// How fast a map counts as that begins and ends at these times. osu! asks for the speed at 0:00, and Wind Up is
    /// on its way already if the first note is earlier.
    pub(crate) fn rate_between(&self, first: f64, last: impl FnOnce() -> f64) -> f64 {
        if first >= 0.0 || !(self.has(Mod::WindUp) || self.has(Mod::WindDown)) {
            return self.rate;
        }
        let way = -first / (first + 0.75 * (last() - first) - first).max(1.0);
        let rate = self.rate + (self.last_rate - self.rate) * within(way, 0.0, 1.0);
        (rate * 100.0).round_ties_even() / 100.0
    }

    /// The first two mods that can't be used together.
    pub fn clash(&self) -> Option<(Mod, Mod)> {
        self.iter().find_map(|a| self.iter().find(|b| a.clashes_with(*b)).map(|b| (a, b)))
    }

    /// What lazer multiplies a score with, or nothing if there is a mod without a known value.
    pub fn multiplier(&self) -> Option<f64> {
        use Mod::*;
        let mut total = 1.0;
        for one in self.iter() {
            total *= match one {
                Easy | NoFail | Magnetised => 0.5,
                HardRock | Hidden => 1.06,
                Flashlight | Blinds => 1.12,
                Classic => 0.96,
                Relax | Autopilot => 0.1,
                SpunOut => 0.9,
                DoubleTime | Nightcore | HalfTime | Daycore => {
                    let steps = (self.rate * 10.0).trunc() / 10.0 - 1.0;
                    if self.rate >= 1.0 { 1.0 + steps / 5.0 } else { 0.6 + steps }
                }
                SuddenDeath | Perfect | Autoplay | Cinema | Mirror | Traceable | Deflate | TouchDevice | ScoreV2 | DualStages => 1.0,
                one if one.keys().is_some() => 1.0,
                _ => return None,
            }
        }
        Some(total)
    }

    /// The number of keys that a key mod asks for.
    pub(crate) fn keys(&self) -> Option<u32> {
        self.iter().find_map(Mod::keys)
    }

    /// Whether objects fade out before they are hit.
    pub(crate) fn hides(&self) -> bool {
        self.has(Mod::Hidden) && !self.only_approach
    }

    /// Whether it counts like a score from before lazer.
    pub(crate) fn is_classic(&self) -> bool {
        self.has(Mod::Classic) && self.easy_heads
    }

    /// The settings of a map with these mods.
    pub fn apply(&self, mut map: Settings, mode: Mode) -> Settings {
        let harder = |setting: f32, by: f32| (setting * by).min(10.0);
        if self.has(Mod::Easy) {
            map.cs *= 0.5;
            map.ar *= 0.5;
            map.hp *= 0.5;
            if mode != Mode::Mania {
                map.od *= 0.5;
            }
            if mode == Mode::Taiko {
                map.slider_speed *= 0.8;
            }
        }
        if self.has(Mod::HardRock) {
            map.hp = harder(map.hp, 1.4);
            if mode != Mode::Mania {
                map.od = harder(map.od, 1.4);
            }
            if matches!(mode, Mode::Osu | Mode::Catch) {
                map.cs = harder(map.cs, 1.3);
                map.ar = harder(map.ar, 1.4);
            }
            if mode == Mode::Taiko {
                map.slider_speed *= 1.4 * 4.0 / 3.0;
            }
        }
        if self.has(Mod::Adjust) {
            map.cs = self.cs.unwrap_or(map.cs);
            // Only osu! itself goes below zero.
            map.ar = self.ar.map_or(map.ar, |ar| if mode == Mode::Osu { ar } else { ar.max(0.0) });
            map.od = self.od.unwrap_or(map.od);
            map.hp = self.hp.unwrap_or(map.hp);
            if let (Mode::Taiko, Some(scroll)) = (mode, self.scroll) {
                map.slider_speed *= f64::from(scroll);
            }
        }
        map
    }
}

impl fmt::Display for Mods {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.on == 0 {
            return f.write_str("NM");
        }
        self.iter().try_for_each(|one| f.write_str(one.letters()))
    }
}

impl fmt::Debug for Mods {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Mods({self}, {}x)", self.rate)
    }
}

impl FromIterator<Mod> for Mods {
    fn from_iter<I: IntoIterator<Item = Mod>>(mods: I) -> Self {
        mods.into_iter().fold(Self::default(), Self::with)
    }
}
