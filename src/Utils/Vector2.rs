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

//! A point or offset on the playfield.

/// A point or offset on the playfield, held at single precision.
///
/// Every component is an [`f32`], because that is the width the game works in.
/// Rust rounds each operation on its own, which is what makes the result match:
/// a sum computed at double width and narrowed once at the end is a different
/// number on a good many beatmaps.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Vector2 {
    /// Distance from the left edge of the playfield.
    pub X: f32,
    /// Distance from the top edge of the playfield.
    pub Y: f32,
}

impl Vector2 {
    /// The origin.
    pub const ZERO: Self = Self { X: 0.0, Y: 0.0 };

    /// Return a vector with the given components.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { X: x, Y: y }
    }

    /// Return this vector scaled by a double-precision factor.
    ///
    /// The factor stays at double width for the multiplication and the result
    /// narrows once, which is where a scale drawn from a difficulty setting or
    /// a clock rate comes from. Narrowing the factor first would round twice.
    #[must_use]
    pub fn scaled(self, scalar: f64) -> Self {
        Self {
            X: (f64::from(self.X) * scalar) as f32,
            Y: (f64::from(self.Y) * scalar) as f32,
        }
    }

    /// Return this vector divided by a double-precision factor.
    #[must_use]
    pub fn divided(self, scalar: f64) -> Self {
        Self {
            X: (f64::from(self.X) / scalar) as f32,
            Y: (f64::from(self.Y) / scalar) as f32,
        }
    }

    /// Return the vector's squared length.
    ///
    /// Each product is narrowed on its own, because the game computes this at
    /// single precision and the intermediate rounding is observable.
    #[must_use]
    pub fn length_squared(self) -> f32 {
        self.X * self.X + self.Y * self.Y
    }

    /// Return the vector's length.
    #[must_use]
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }

    /// Return a unit vector in the same direction; the zero vector stays zero.
    ///
    /// The length is inverted and multiplied rather than divided by, because
    /// that is what the framework does and the two round differently. Dividing
    /// zero would hand back a NaN that spreads; no real path reaches it, and
    /// returning zero keeps it from doing so.
    #[must_use]
    pub fn normalised(self) -> Self {
        let length = self.length();
        if length == 0.0 {
            return Self::ZERO;
        }
        let scale = 1.0f32 / length;
        Self {
            X: self.X * scale,
            Y: self.Y * scale,
        }
    }

    /// Return the distance between two points.
    #[must_use]
    pub fn distance(a: Self, b: Self) -> f32 {
        (a - b).length()
    }

    /// Return the dot product of two vectors.
    #[must_use]
    pub fn dot(a: Self, b: Self) -> f32 {
        a.X * b.X + a.Y * b.Y
    }
}

impl std::ops::Add for Vector2 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            X: self.X + other.X,
            Y: self.Y + other.Y,
        }
    }
}

impl std::ops::Sub for Vector2 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self {
            X: self.X - other.X,
            Y: self.Y - other.Y,
        }
    }
}

impl std::ops::Mul<f32> for Vector2 {
    type Output = Self;

    fn mul(self, scalar: f32) -> Self {
        Self {
            X: self.X * scalar,
            Y: self.Y * scalar,
        }
    }
}

impl std::ops::Div<f32> for Vector2 {
    type Output = Self;

    fn div(self, scalar: f32) -> Self {
        Self {
            X: self.X / scalar,
            Y: self.Y / scalar,
        }
    }
}

impl std::ops::Neg for Vector2 {
    type Output = Self;

    fn neg(self) -> Self {
        Self {
            X: -self.X,
            Y: -self.Y,
        }
    }
}
