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

//! Points, curves of numbers and the random generator that converts depend on.
//!
//! A formula that looks clumsy here is clumsy on purpose. Writing it more nicely rounds differently,
//! and then the last digits of a star rating are wrong.

use std::hint::black_box;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// A place on the playfield, in single precision like everything that is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// From the left.
    pub x: f32,
    /// From the top.
    pub y: f32,
}

impl Point {
    /// A new point.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// How far this is from zero.
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }

    /// The square of the length.
    pub(crate) fn length_squared(self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    /// How far apart two points are.
    pub fn distance(self, other: Self) -> f32 {
        (self - other).length()
    }

    /// The dot product.
    pub(crate) fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    /// The same direction with a length of one.
    pub(crate) fn unit(self) -> Self {
        let length = self.length();
        if length == 0.0 { Self::default() } else { self * (1.0 / length) }
    }
}

impl Add for Point {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f32> for Point {
    type Output = Self;
    fn mul(self, by: f32) -> Self {
        Self::new(self.x * by, self.y * by)
    }
}

impl Div<f32> for Point {
    type Output = Self;
    fn div(self, by: f32) -> Self {
        Self::new(self.x / by, self.y / by)
    }
}

impl Neg for Point {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

/// `value` between `low` and `high`. Other than `f64::clamp` it never panics.
pub(crate) fn within(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// Where a setting from 0 to 10 lands between three values.
pub(crate) fn between(setting: f64, (at_0, at_5, at_10): (f64, f64, f64)) -> f64 {
    if setting > 5.0 {
        at_5 + (at_10 - at_5) * ((setting - 5.0) / 5.0)
    } else if setting < 5.0 {
        at_5 + (at_5 - at_0) * ((setting - 5.0) / 5.0)
    } else {
        at_5
    }
}

/// The setting that lands on `value`, the way back from [`between`].
pub(crate) fn setting_for(value: f64, (at_0, at_5, at_10): (f64, f64, f64)) -> f64 {
    let harder = (value - at_5).is_sign_negative() == (at_10 - at_5).is_sign_negative();
    let step = if harder { at_10 - at_5 } else { at_5 - at_0 };
    (value - at_5) / step * 5.0 + 5.0
}

/// A value between two others: `from` at 0 and `to` at 1.
pub(crate) fn mix(from: f64, to: f64, amount: f64) -> f64 {
    from + (to - from) * amount
}

/// The same as [`mix`], but rounded differently. osu! has both.
pub(crate) fn blend(from: f64, to: f64, amount: f64) -> f64 {
    from.mul_add(1.0 - amount, to * amount)
}

/// Adds from left to right, starting at a zero without a minus.
pub(crate) fn add_up(values: impl IntoIterator<Item = f64>) -> f64 {
    values.into_iter().fold(0.0, |total, value| total + value)
}

/// How far `x` is on the way from `start` to `end`, from 0 to 1.
pub(crate) fn progress(x: f64, start: f64, end: f64) -> f64 {
    if start == end { 0.0 } else { within((x - start) / (end - start), 0.0, 1.0) }
}

/// Goes from 0 to 1 between `start` and `end`, slowly at both ends.
pub(crate) fn smooth(x: f64, start: f64, end: f64) -> f64 {
    let x = progress(x, start, end);
    x * x * (3.0 - 2.0 * x)
}

/// Like [`smooth`], with even softer ends.
pub(crate) fn smoother(x: f64, start: f64, end: f64) -> f64 {
    let x = progress(x, start, end);
    x * x * x * (x * (6.0 * x - 15.0) + 10.0)
}

/// Rises to 1 in the middle and falls again.
pub(crate) fn smooth_bell(x: f64) -> f64 {
    let x = within((0.5 - (x - 0.5).abs()) * 2.0, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A bell curve that is `height` high at `mean`.
pub(crate) fn bell(x: f64, mean: f64, width: f64, height: f64) -> f64 {
    height * (std::f64::consts::E * -(pow(x - mean, 2.0) / pow(width, 2.0))).exp()
}

/// An S-curve from 0 to `most` that is halfway up at `middle`.
pub(crate) fn logistic(x: f64, middle: f64, steepness: f64, most: f64) -> f64 {
    most / (1.0 + (steepness * (middle - x)).exp())
}

/// An S-curve from `most` down to 0, for an exponent that is known already.
pub(crate) fn logistic_exp(exponent: f64, most: f64) -> f64 {
    most / (1.0 + exponent.exp())
}

/// The nearest whole number, or the even one if two are equally near. It does the same as `round_ties_even`, but that one
/// is slow on processors without an instruction for it.
#[inline]
pub(crate) fn round(x: f64) -> f64 {
    /// From here on there are no digits left behind the point.
    const WHOLE: f64 = 6_755_399_441_055_744.0;
    if x.abs() < WHOLE / 4.0 { (x + WHOLE) - WHOLE } else { x.round_ties_even() }
}

/// The third power, multiplied out.
pub(crate) fn cube(x: f64) -> f64 {
    x * x * x
}

/// A power by the maths library. The compiler may not swap it for something that rounds differently.
#[inline]
pub(crate) fn pow(base: f64, exponent: f64) -> f64 {
    black_box(base).powf(black_box(exponent))
}

/// A power by multiplying, but only up to five times. After that it is [`pow`].
pub(crate) fn pow_whole(base: f64, exponent: u32) -> f64 {
    if exponent > 5 { pow(base, f64::from(exponent)) } else { (0..exponent).fold(1.0, |total, _| total * base) }
}

/// Adds up values so that the larger ones count more, the higher `p` is.
pub(crate) fn norm(p: f64, values: &[f64]) -> f64 {
    let mut total = 0.0;
    for value in values.iter().filter(|value| **value != 0.0) {
        total += pow(*value, p);
    }
    pow(total, 1.0 / p)
}

/// The cosine of an angle that is stretched, so that `most` degrees are a quarter turn. Beyond that it stays where it is.
pub(crate) fn cos_until(most: f64, angle: f64) -> f64 {
    let most_angle = most.to_radians();
    if angle < most_angle { (90.0 / most * angle).cos() } else { 6.123_233_995_736_766e-17 }
}

/// Not quite the root of two: osu! writes one digit less.
#[allow(clippy::approx_constant)]
pub(crate) const ROOT_2: f64 = 1.414_213_562_373_095_0;

/// The share of good hits that a player has for sure (to 99 %), after `share` of `count` were good.
pub(crate) fn sure_share(count: f64, share: f64) -> f64 {
    /// How many standard deviations a chance of 99 % is.
    const Z: f64 = 2.32634787404;
    let (n, p) = (count, share);
    (n * p + Z * Z / 2.0) / (n + Z * Z) - Z / (n + Z * Z) * (n * p * (1.0 - p) + Z * Z / 4.0).sqrt()
}

/// The error function, with the approximation that the game uses.
pub(crate) fn erf(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    if x.is_infinite() {
        return x.signum();
    }
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let tau = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let erf = 1.0 - tau * (-x * x).exp();
    if x >= 0.0 { erf } else { -erf }
}

/// The other way round: the number whose [`erf`] is `x`.
pub(crate) fn erf_inv(x: f64) -> f64 {
    if x <= -1.0 {
        return f64::NEG_INFINITY;
    }
    if x >= 1.0 {
        return f64::INFINITY;
    }
    if x == 0.0 {
        return 0.0;
    }
    /// The constant of this approximation.
    const A: f64 = 0.147;
    let (sign, x) = (x.signum(), x.abs());
    let ln = (1.0 - x * x).ln();
    let t1 = 2.0 / (std::f64::consts::PI * A) + ln / 2.0;
    let t2 = ln / A;
    let base = (t1 * t1 - t2).sqrt() - t1;
    let correction = if x >= 0.85 { pow((x - 0.85) / 0.293, 8.0) } else { 0.0 };
    sign * (base.sqrt() + correction)
}

/// Beats per minute of something that comes every `ms`, `per_beat` times a beat.
pub(crate) fn to_bpm(ms: f64, per_beat: f64) -> f64 {
    60000.0 / (ms * per_beat)
}

/// How many milliseconds are between two notes at this tempo, with `per_beat` notes for every beat.
pub(crate) fn from_bpm(bpm: f64, per_beat: f64) -> f64 {
    60000.0 / per_beat / bpm
}

/// The xorshift generator of the first osu! client. Converts scatter their objects with it.
#[derive(Clone, Debug)]
pub(crate) struct Dice {
    state: [u32; 4],
    bits: u32,
    used: u32,
}

impl Dice {
    /// Dice that always fall the same way for the same seed.
    pub fn new(seed: i32) -> Self {
        Self { state: [seed as u32, 842_502_087, 3_579_807_591, 273_326_509], bits: 0, used: 32 }
    }

    /// The next 32 random bits.
    fn roll(&mut self) -> u32 {
        let [x, y, z, w] = self.state;
        let t = x ^ (x << 11);
        let next = w ^ (w >> 19) ^ t ^ (t >> 8);
        self.state = [y, z, w, next];
        next
    }

    /// A whole number that isn't negative.
    pub fn whole(&mut self) -> i32 {
        (self.roll() & 0x7fff_ffff) as i32
    }

    /// From 0 to just below 1.
    pub fn part(&mut self) -> f64 {
        (1.0 / 2_147_483_648.0) * f64::from(self.whole())
    }

    /// A whole number from `from` up to, but not including, `to`.
    pub fn range(&mut self, from: f64, to: f64) -> i32 {
        (from + self.part() * (to - from)) as i32
    }

    /// Heads or tails. One roll is enough for 32 of them.
    pub fn coin(&mut self) -> bool {
        if self.used == 32 {
            self.bits = self.roll();
            self.used = 1;
        } else {
            self.used += 1;
            self.bits >>= 1;
        }
        self.bits & 1 == 1
    }
}
