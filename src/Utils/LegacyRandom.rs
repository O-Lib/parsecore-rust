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

//! The random number generator the classic client drew from.

/// The starting state of the second word, beyond the seed.
const Y: u32 = 842_502_087;
/// The starting state of the third word.
const Z: u32 = 3_579_807_591;
/// The starting state of the fourth word.
const W: u32 = 273_326_509;

/// The largest value a draw can return, which is also what scales it to one.
const INT_MASK: u32 = 0x7FFF_FFFF;

/// The step between two consecutive values of [`LegacyRandom::NextDouble`].
const INT_TO_REAL: f64 = 1.0 / (INT_MASK as f64 + 1.0);

/// The classic client's xorshift generator.
///
/// Reproduced rather than replaced, because the order values are drawn in is
/// part of the answer: a mania convert places its notes from this, and one draw
/// too many moves every note after it.
#[derive(Debug, Clone)]
pub struct LegacyRandom {
    X: u32,
    Y: u32,
    Z: u32,
    W: u32,
    bit_buffer: u32,
    bit_index: u32,
}

impl LegacyRandom {
    /// Create a generator starting from a seed.
    #[must_use]
    pub const fn new(seed: u32) -> Self {
        Self {
            X: seed,
            Y,
            Z,
            W,
            bit_buffer: 0,
            bit_index: 32,
        }
    }

    /// Return the next raw value and advance the state.
    pub fn NextUInt(&mut self) -> u32 {
        let t = self.X ^ (self.X << 11);
        self.X = self.Y;
        self.Y = self.Z;
        self.Z = self.W;
        self.W = self.W ^ (self.W >> 19) ^ t ^ (t >> 8);
        self.W
    }

    /// Return the next whole number, with its sign bit cleared.
    pub fn Next(&mut self) -> u32 {
        INT_MASK & self.NextUInt()
    }

    /// Return the next whole number below `upper_bound`.
    ///
    /// Truncated towards zero, the way the client casts it.
    pub fn NextBelow(&mut self, upper_bound: f64) -> i32 {
        (self.NextDouble() * upper_bound) as i32
    }

    /// Return the next whole number between two bounds.
    ///
    /// Truncated towards zero, the way the client casts it.
    pub fn NextBetween(&mut self, lower_bound: f64, upper_bound: f64) -> i32 {
        (lower_bound + self.NextDouble() * (upper_bound - lower_bound)) as i32
    }

    /// Return the next value between zero and one.
    pub fn NextDouble(&mut self) -> f64 {
        INT_TO_REAL * f64::from(self.Next())
    }

    /// Return the next single bit, drawing a fresh value when the last is spent.
    pub fn NextBool(&mut self) -> bool {
        if self.bit_index == 32 {
            self.bit_buffer = self.NextUInt();
            self.bit_index = 1;
            return (self.bit_buffer & 1) == 1;
        }

        self.bit_index += 1;
        self.bit_buffer >>= 1;
        (self.bit_buffer & 1) == 1
    }
}
