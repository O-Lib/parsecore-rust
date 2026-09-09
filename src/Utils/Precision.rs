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

//! How close two values have to be to count as the same.

/// The tolerance two double-precision values are allowed by default.
pub const DOUBLE_EPSILON: f64 = 1e-14;

/// The tolerance two single-precision values are allowed by default.
pub const FLOAT_EPSILON: f32 = 1e-3;

/// Return whether one value is bigger than another, or close enough to it.
#[must_use]
pub fn AlmostBigger(value1: f64, value2: f64, acceptable_difference: f64) -> bool {
    value1 > value2 - acceptable_difference
}

/// Return whether one value is bigger than another by a clear margin.
#[must_use]
pub fn DefinitelyBigger(value1: f64, value2: f64, acceptable_difference: f64) -> bool {
    value1 - acceptable_difference > value2
}

/// Return whether two values are close enough to be treated as equal.
#[must_use]
pub fn AlmostEquals(value1: f64, value2: f64, acceptable_difference: f64) -> bool {
    (value1 - value2).abs() <= acceptable_difference
}
