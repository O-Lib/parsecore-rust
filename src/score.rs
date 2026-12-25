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

//! What a player hit.

/// How often every result happened. Which ones there are depends on the mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hits {
    /// The best result, only in mania.
    pub perfect: u32,
    /// 300s, or fruits.
    pub great: u32,
    /// 200s, only in mania.
    pub good: u32,
    /// 100s.
    pub ok: u32,
    /// 50s.
    pub meh: u32,
    /// Misses.
    pub miss: u32,
    /// Slider ticks and repeats, and droplets.
    pub large_tick_hit: u32,
    /// Slider ticks, repeats and droplets that were missed.
    pub large_tick_miss: u32,
    /// Tiny droplets.
    pub small_tick_hit: u32,
    /// Tiny droplets that were missed.
    pub small_tick_miss: u32,
    /// Sliders that were held to their end.
    pub slider_tail_hit: u32,
}

impl Hits {
    /// Everything that isn't a tick or a slider end.
    pub fn total(&self) -> u64 {
        [self.perfect, self.great, self.good, self.ok, self.meh, self.miss].map(u64::from).iter().sum()
    }
}

/// A play.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Score {
    /// From 0 to 1.
    pub accuracy: f64,
    /// The highest combo.
    pub combo: u32,
    /// What was hit.
    pub hits: Hits,
    /// The points of a score from before lazer. They tell how many combo breaks there were.
    pub classic_points: Option<u64>,
}
