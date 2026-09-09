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

//! Sampling a value between two others.

/// Return a linear interpolation between two values.
#[must_use]
pub fn Lerp(start: f64, final_value: f64, amount: f64) -> f64 {
    start + (final_value - start) * amount
}

/// Return a linear interpolation the way the runtime's own `lerp` does.
///
/// The weights are applied to both ends rather than to their difference, which
/// makes an `amount` of one land exactly on `value2`. The last bit differs from
/// [`Lerp`], so the two are not interchangeable.
#[must_use]
pub fn DoubleLerp(value1: f64, value2: f64, amount: f64) -> f64 {
    (value1 * (1.0 - amount)) + (value2 * amount)
}
