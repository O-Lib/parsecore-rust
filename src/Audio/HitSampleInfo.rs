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

//! One hit sound: which sound, from which bank, at which volume.

/// The plain hit sound.
pub const HIT_NORMAL: &str = "hitnormal";
/// The whistle addition.
pub const HIT_WHISTLE: &str = "hitwhistle";
/// The finish addition.
pub const HIT_FINISH: &str = "hitfinish";
/// The clap addition.
pub const HIT_CLAP: &str = "hitclap";

/// The normal sample bank.
pub const BANK_NORMAL: &str = "normal";
/// The soft sample bank.
pub const BANK_SOFT: &str = "soft";
/// The drum sample bank.
pub const BANK_DRUM: &str = "drum";

/// Every addition a hit object can carry.
pub const ALL_ADDITIONS: [&str; 3] = [HIT_WHISTLE, HIT_FINISH, HIT_CLAP];
/// Every bank a sample can come from.
pub const ALL_BANKS: [&str; 3] = [BANK_NORMAL, BANK_SOFT, BANK_DRUM];

/// Which of the three kinds of sample this is.
///
/// The kinds behave differently where a sample control point tries to fill in
/// what the beatmap left open, so what a sample is has to survive being put in
/// a list beside the other kinds.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum HitSampleKind {
    /// A sample named by bank and sound, with nothing remembered about where
    /// its fields came from.
    #[default]
    Plain,
    /// A sample a legacy beatmap described, which remembers what the beatmap
    /// stated and what it left to the control points.
    Legacy,
    /// A sample the beatmap named by file, carrying that file's name.
    File(String),
}

/// One sample: which sound, from which bank, at which volume.
///
/// A sample named by file is identified by that file and refuses to be
/// renamed. That refusal is visible in play — asking such a sample to become a
/// finish sound returns a normal one, which is how a converted note can fail to
/// turn strong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitSampleInfo {
    /// Which sound this is, such as `hitnormal`.
    pub Name: String,
    /// Which bank it comes from.
    pub Bank: String,
    /// The numbered variation of the bank, where the beatmap names one.
    pub Suffix: Option<String>,
    /// How loud it is played; zero means the control point decides.
    pub Volume: i32,
    /// Whether the editor may pick the bank itself.
    pub EditorAutoBank: bool,
    /// Which of the three kinds of sample this is.
    pub Kind: HitSampleKind,
    /// Which numbered custom bank the beatmap asked for, if any.
    pub CustomSampleBank: i32,
    /// Whether this sound plays under another rather than instead of it.
    pub IsLayered: bool,
    /// Whether the beatmap stated the bank outright.
    pub BankSpecified: bool,
}

impl Default for HitSampleInfo {
    fn default() -> Self {
        Self {
            Name: HIT_NORMAL.to_owned(),
            Bank: BANK_NORMAL.to_owned(),
            Suffix: None,
            Volume: 0,
            EditorAutoBank: true,
            Kind: HitSampleKind::Plain,
            CustomSampleBank: 0,
            IsLayered: false,
            BankSpecified: false,
        }
    }
}

impl HitSampleInfo {
    /// Create a sample of the given sound.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            Name: name.to_owned(),
            ..Self::default()
        }
    }

    /// Create a sample as a legacy beatmap described it.
    ///
    /// What the beatmap stated beyond the sound and the bank is filled in by
    /// the caller, because which of those fields it set is exactly what
    /// decides how much a sample control point may still change.
    #[must_use]
    pub fn LegacyHitSampleInfo(name: &str, bank: &str) -> Self {
        Self {
            Name: name.to_owned(),
            Bank: bank.to_owned(),
            Kind: HitSampleKind::Legacy,
            ..Self::default()
        }
    }

    /// Create a sample the beatmap names by file.
    ///
    /// The custom bank is forced to one, so a beatmap's own skin cannot fall
    /// back to the player's sounds for a sample the beatmap named by file.
    #[must_use]
    pub fn FileHitSampleInfo(filename: &str, bank: &str, volume: i32) -> Self {
        Self {
            Bank: bank.to_owned(),
            Volume: volume,
            Kind: HitSampleKind::File(filename.to_owned()),
            CustomSampleBank: 1,
            IsLayered: false,
            BankSpecified: true,
            ..Self::default()
        }
    }

    /// Return whether the beatmap named this sample by file.
    #[must_use]
    pub const fn IsFile(&self) -> bool {
        matches!(self.Kind, HitSampleKind::File(_))
    }

    /// Return whether this sample remembers what the beatmap stated about it.
    #[must_use]
    pub const fn IsLegacy(&self) -> bool {
        matches!(self.Kind, HitSampleKind::Legacy)
    }

    /// Return the file the beatmap named, if it named one.
    #[must_use]
    pub fn Filename(&self) -> Option<&str> {
        match &self.Kind {
            HitSampleKind::File(filename) => Some(filename),
            _ => None,
        }
    }

    /// Return the sample file names to try, most specific first.
    #[must_use]
    pub fn LookupNames(&self) -> Vec<String> {
        let mut names = Vec::new();

        if let HitSampleKind::File(filename) = &self.Kind {
            let stem = filename
                .rsplit_once('.')
                .map_or(filename.as_str(), |(stem, _)| stem);
            names.push(filename.clone());
            names.push(stem.to_owned());
        }

        if let Some(suffix) = &self.Suffix {
            if !suffix.is_empty() {
                names.push(format!("Gameplay/{}-{}{}", self.Bank, self.Name, suffix));
            }
        }
        names.push(format!("Gameplay/{}-{}", self.Bank, self.Name));
        names.push(format!("Gameplay/{}", self.Name));
        names
    }

    /// Return a copy with the given fields replaced.
    ///
    /// A sample named by file keeps everything but its volume: the file is
    /// what identifies it, so renaming it would make it a different sound.
    #[must_use]
    pub fn With(
        &self,
        name: Option<&str>,
        bank: Option<&str>,
        suffix: Option<&str>,
        volume: Option<i32>,
        editor_auto_bank: Option<bool>,
    ) -> Self {
        let mut copy = self.clone();
        copy.Volume = volume.unwrap_or(self.Volume);

        if self.IsFile() {
            return copy;
        }

        if let Some(name) = name {
            copy.Name = name.to_owned();
        }
        if let Some(bank) = bank {
            copy.Bank = bank.to_owned();
        }
        if let Some(suffix) = suffix {
            copy.Suffix = Some(suffix.to_owned());
        }
        if let Some(editor_auto_bank) = editor_auto_bank {
            copy.EditorAutoBank = editor_auto_bank;
        }
        copy
    }
}
