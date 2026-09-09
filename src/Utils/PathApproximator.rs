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

//! Flattening a curve into the line segments a path is measured along.
//!
//! A slider is written down as a handful of control points and a curve type.
//! Before anything can be measured along it, the curve becomes a run of
//! straight segments, and how many segments it becomes is part of the answer:
//! one point too few moves every object placed along the path.

use crate::Utils::Vector2::Vector2;

/// How far a bezier may bow between two points before it is split again.
pub const BEZIER_TOLERANCE: f64 = 0.25;

/// How many samples a catmull segment is drawn with.
pub const CATMULL_DETAIL: usize = 50;

/// How far a circular arc may bend between two points.
///
/// Single precision, because it is divided by the radius before anything
/// widens it and the result decides how many points the arc gets.
pub const CIRCULAR_ARC_TOLERANCE: f32 = 0.1;

/// The tolerance the collinearity test allows.
const COLLINEAR_TOLERANCE: f64 = 1e-3;

/// The centre, radius and angular range of a three-point circular arc.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircularArcProperties {
    /// Whether the three points describe a circle at all.
    pub IsValid: bool,
    /// The angle the arc starts at.
    pub ThetaStart: f64,
    /// How far round the arc runs.
    pub ThetaRange: f64,
    /// Which way round it runs: `1.0` or `-1.0`.
    pub Direction: f64,
    /// The circle's radius.
    pub Radius: f32,
    /// The circle's centre.
    pub Centre: Vector2,
}

impl Default for CircularArcProperties {
    fn default() -> Self {
        Self {
            IsValid: false,
            ThetaStart: 0.0,
            ThetaRange: 0.0,
            Direction: 1.0,
            Radius: 0.0,
            Centre: Vector2::ZERO,
        }
    }
}

impl CircularArcProperties {
    /// Return the angle the arc ends at.
    #[must_use]
    pub fn ThetaEnd(&self) -> f64 {
        self.ThetaStart + self.ThetaRange * self.Direction
    }
}

/// Return whether a bezier segment is flat enough to stop subdividing.
fn bezier_is_flat_enough(control_points: &[Vector2]) -> bool {
    for i in 1..control_points.len().saturating_sub(1) {
        let d = control_points[i - 1] - control_points[i].scaled(2.0) + control_points[i + 1];
        if f64::from(d.length_squared()) > BEZIER_TOLERANCE * BEZIER_TOLERANCE * 4.0 {
            return false;
        }
    }
    true
}

/// Split a bezier segment in two using de Casteljau's algorithm.
///
/// `left` and `right` receive the halves; `midpoints` is scratch space of at
/// least `count` entries.
fn bezier_subdivide(
    control_points: &[Vector2],
    left: &mut [Vector2],
    right: &mut [Vector2],
    midpoints: &mut [Vector2],
    count: usize,
) {
    midpoints[..count].copy_from_slice(&control_points[..count]);

    for i in 0..count {
        left[i] = midpoints[0];
        right[count - i - 1] = midpoints[count - i - 1];

        for j in 0..count - i - 1 {
            midpoints[j] = (midpoints[j] + midpoints[j + 1]).divided(2.0);
        }
    }
}

/// Append a flat-enough bezier segment to `output` as line segments.
///
/// `scratch` is working space of at least `count` entries; the halves are built
/// in the two buffers and then read back end to end.
fn bezier_approximate(
    control_points: &[Vector2],
    output: &mut Vec<Vector2>,
    buffer1: &mut [Vector2],
    buffer2: &mut [Vector2],
    scratch: &mut [Vector2],
    count: usize,
) {
    bezier_subdivide(control_points, buffer2, buffer1, scratch, count);

    buffer2[count..count + count - 1].copy_from_slice(&buffer1[1..count]);

    output.push(control_points[0]);

    for i in 1..count - 1 {
        let index = 2 * i;
        let p = (buffer2[index - 1] + buffer2[index].scaled(2.0) + buffer2[index + 1]).scaled(0.25);
        output.push(p);
    }
}

/// Split a B-spline into bezier segments by repeated knot insertion.
///
/// Returns the segments as a stack, last entry first, and the degree actually
/// used.
fn b_spline_to_bezier_internal(
    control_points: &[Vector2],
    degree: usize,
) -> (Vec<Vec<Vector2>>, usize) {
    let point_count = control_points.len() - 1;
    let degree = degree.min(point_count);
    let mut points = control_points.to_vec();

    let mut result: Vec<Vec<Vector2>> = Vec::new();

    if degree == point_count {
        result.push(points);
        return (result, degree);
    }

    for i in 0..point_count - degree {
        let mut sub_bezier = vec![Vector2::ZERO; degree + 1];
        sub_bezier[0] = points[i];

        for j in 0..degree.saturating_sub(1) {
            sub_bezier[j + 1] = points[i + 1];

            for k in 1..degree - j {
                let weight = k.min(point_count - degree - i);
                points[i + k] = (points[i + k].scaled(weight as f64) + points[i + k + 1])
                    .divided((weight + 1) as f64);
            }
        }

        sub_bezier[degree] = points[i + 1];
        result.push(sub_bezier);
    }

    result.push(points[point_count - degree..].to_vec());

    result.reverse();
    (result, degree)
}

/// Approximate a B-spline, or a bezier when `degree` spans all the points.
///
/// # Panics
///
/// Panics if `degree` is below one.
#[must_use]
pub fn b_spline_to_piecewise_linear(control_points: &[Vector2], degree: usize) -> Vec<Vector2> {
    assert!(degree >= 1, "degree must be at least one");

    if control_points.len() < 2 {
        return control_points.first().map_or_else(Vec::new, |p| vec![*p]);
    }

    let point_count = control_points.len() - 1;
    let (mut to_flatten, degree) = b_spline_to_bezier_internal(control_points, degree);

    let mut output: Vec<Vector2> = Vec::new();
    let mut free_buffers: Vec<Vec<Vector2>> = Vec::new();

    let mut buffer1 = vec![Vector2::ZERO; degree + 1];
    let mut buffer2 = vec![Vector2::ZERO; degree * 2 + 1];
    let mut scratch = vec![Vector2::ZERO; degree + 1];

    while let Some(mut parent) = to_flatten.pop() {
        if bezier_is_flat_enough(&parent) {
            bezier_approximate(
                &parent,
                &mut output,
                &mut buffer1,
                &mut buffer2,
                &mut scratch,
                degree + 1,
            );
            free_buffers.push(parent);
            continue;
        }

        let mut right_child = free_buffers
            .pop()
            .unwrap_or_else(|| vec![Vector2::ZERO; degree + 1]);

        bezier_subdivide(
            &parent,
            &mut buffer2,
            &mut right_child,
            &mut buffer1,
            degree + 1,
        );

        parent[..=degree].copy_from_slice(&buffer2[..=degree]);

        to_flatten.push(right_child);
        to_flatten.push(parent);
    }

    output.push(control_points[point_count]);
    output
}

/// Approximate a bezier curve with a list of line segments.
#[must_use]
pub fn bezier_to_piecewise_linear(control_points: &[Vector2]) -> Vec<Vector2> {
    b_spline_to_piecewise_linear(control_points, control_points.len().saturating_sub(1))
}

/// Return one axis of a catmull point, at single precision throughout.
///
/// Every operation is narrowed on its own and applied left to right, because
/// the polynomial is evaluated in single precision and the order the partial
/// sums round in is visible in the result.
fn catmull_axis(a: f32, b: f32, c: f32, d: f32, t: f32, t2: f32, t3: f32) -> f32 {
    let linear = (-a + c) * t;

    let mut quadratic = 2.0 * a;
    quadratic -= 5.0 * b;
    quadratic += 4.0 * c;
    let quadratic = (quadratic - d) * t2;

    let mut cubic = -a + 3.0 * b;
    cubic -= 3.0 * c;
    let cubic = (cubic + d) * t3;

    let mut total = 2.0 * b;
    total += linear;
    total += quadratic;
    total += cubic;
    0.5 * total
}

/// Return the catmull-rom point at `t` between `v2` and `v3`.
#[must_use]
pub fn catmull_find_point(v1: Vector2, v2: Vector2, v3: Vector2, v4: Vector2, t: f64) -> Vector2 {
    let t = t as f32;
    let t2 = t * t;
    let t3 = t * t2;

    Vector2::new(
        catmull_axis(v1.X, v2.X, v3.X, v4.X, t, t2, t3),
        catmull_axis(v1.Y, v2.Y, v3.Y, v4.Y, t, t2, t3),
    )
}

/// Approximate a catmull-rom curve with a list of line segments.
#[must_use]
pub fn catmull_to_piecewise_linear(control_points: &[Vector2]) -> Vec<Vector2> {
    let mut result: Vec<Vector2> = Vec::new();
    let count = control_points.len();

    for i in 0..count.saturating_sub(1) {
        let v1 = if i > 0 {
            control_points[i - 1]
        } else {
            control_points[i]
        };
        let v2 = control_points[i];
        let v3 = if i < count - 1 {
            control_points[i + 1]
        } else {
            v2 + v2 - v1
        };
        let v4 = if i + 2 < count {
            control_points[i + 2]
        } else {
            v3 + v3 - v2
        };

        for c in 0..CATMULL_DETAIL {
            let detail = CATMULL_DETAIL as f64;
            result.push(catmull_find_point(v1, v2, v3, v4, c as f64 / detail));
            result.push(catmull_find_point(v1, v2, v3, v4, (c + 1) as f64 / detail));
        }
    }

    result
}

/// Return the circle through three points, or an invalid result.
///
/// Uses the Cartesian circumcircle formula, at the widths the framework does.
///
/// # Panics
///
/// Panics if fewer than three control points are given.
#[must_use]
pub fn circular_arc_properties(control_points: &[Vector2]) -> CircularArcProperties {
    assert!(
        control_points.len() >= 3,
        "an arc needs three control points"
    );
    let (a, b, c) = (control_points[0], control_points[1], control_points[2]);

    let cross = (f64::from(b.Y) - f64::from(a.Y)) * (f64::from(c.X) - f64::from(a.X))
        - (f64::from(b.X) - f64::from(a.X)) * (f64::from(c.Y) - f64::from(a.Y));
    if cross.abs() <= COLLINEAR_TOLERANCE {
        return CircularArcProperties::default();
    }

    let d = (2.0
        * f64::from(
            (f64::from(a.X * (b - c).Y) + f64::from(b.X * (c - a).Y) + f64::from(c.X * (a - b).Y))
                as f32,
        )) as f32;
    if d == 0.0 {
        return CircularArcProperties::default();
    }

    let a_sq = a.length_squared();
    let b_sq = b.length_squared();
    let c_sq = c.length_squared();

    let centre = Vector2::new(
        (f64::from(a_sq * (b - c).Y) + f64::from(b_sq * (c - a).Y) + f64::from(c_sq * (a - b).Y))
            as f32,
        (f64::from(a_sq * (c - b).X) + f64::from(b_sq * (a - c).X) + f64::from(c_sq * (b - a).X))
            as f32,
    )
    .divided(f64::from(d));

    let d_a = a - centre;
    let d_c = c - centre;

    let radius = d_a.length();

    let theta_start = f64::from(d_a.Y).atan2(f64::from(d_a.X));
    let mut theta_end = f64::from(d_c.Y).atan2(f64::from(d_c.X));

    while theta_end < theta_start {
        theta_end += 2.0 * std::f64::consts::PI;
    }

    let mut direction = 1.0;
    let mut theta_range = theta_end - theta_start;

    let ortho_a_to_c = c - a;
    let ortho_a_to_c = Vector2::new(ortho_a_to_c.Y, -ortho_a_to_c.X);

    if Vector2::dot(ortho_a_to_c, b - a) < 0.0 {
        direction = -direction;
        theta_range = 2.0 * std::f64::consts::PI - theta_range;
    }

    CircularArcProperties {
        IsValid: true,
        ThetaStart: theta_start,
        ThetaRange: theta_range,
        Direction: direction,
        Radius: radius,
        Centre: centre,
    }
}

/// Approximate a three-point circular arc with line segments.
///
/// Falls back to a bezier approximation when the three points are collinear.
#[must_use]
pub fn circular_arc_to_piecewise_linear(control_points: &[Vector2]) -> Vec<Vector2> {
    let pr = circular_arc_properties(control_points);
    if !pr.IsValid {
        return bezier_to_piecewise_linear(control_points);
    }

    let amount_points = if 2.0 * f64::from(pr.Radius) <= f64::from(CIRCULAR_ARC_TOLERANCE) {
        2
    } else {
        let cosine = 1.0f32 - CIRCULAR_ARC_TOLERANCE / pr.Radius;
        let step = 2.0 * f64::from(cosine).max(-1.0).acos();
        2.max((pr.ThetaRange / step).ceil() as usize)
    };

    let mut output = Vec::with_capacity(amount_points);
    for i in 0..amount_points {
        let fract = i as f64 / (amount_points - 1) as f64;
        let theta = pr.ThetaStart + pr.Direction * fract * pr.ThetaRange;
        let o = Vector2::new(theta.cos() as f32, theta.sin() as f32).scaled(f64::from(pr.Radius));
        output.push(pr.Centre + o);
    }

    output
}

/// Return the control points unchanged; a linear path is already flat.
#[must_use]
pub fn linear_to_piecewise_linear(control_points: &[Vector2]) -> Vec<Vector2> {
    control_points.to_vec()
}
