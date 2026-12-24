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

//! Slider paths: from control points to a line that can be walked.

use std::f64::consts::PI;

use crate::math::Point;

/// A bezier curve is flat enough when its points are this close to a line.
const BEZIER_TOLERANCE: f32 = 0.25;
/// A line may be this far away from the arc that it stands for.
const ARC_TOLERANCE: f32 = 0.1;
/// How many pieces are drawn between two points of a catmull curve.
const CATMULL_STEPS: usize = 50;

/// How the points of a slider are joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    /// Straight lines.
    Linear,
    /// One smooth curve, pulled by all of its points.
    Bezier,
    /// Many smooth curves of this degree.
    BSpline(u32),
    /// A part of a circle through three points.
    Arc,
    /// A smooth curve through every point, only found in old maps.
    Catmull,
}

/// One control point, relative to the head of the slider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    /// Where it is.
    pub at: Point,
    /// The curve that starts here, if one does.
    pub curve: Option<Curve>,
}

/// The way a slider takes, relative to its head.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    nodes: Vec<Node>,
    wanted: Option<f64>,
    line: Vec<Point>,
    /// How far along the path every point of `line` is.
    reach: Vec<f64>,
}

impl Path {
    /// Works out the path through `nodes`. It is cut or stretched to `wanted`, if there is one.
    pub fn new(nodes: Vec<Node>, wanted: Option<f64>) -> Self {
        let mut path = Self { nodes, wanted, ..Self::default() };
        path.walk(false);
        path
    }

    /// The control points.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// The length that the map asks for.
    pub fn wanted(&self) -> Option<f64> {
        self.wanted
    }

    /// The length of the whole path.
    pub fn length(&self) -> f64 {
        self.reach.last().copied().unwrap_or(0.0)
    }

    /// Where something is that has gone this part of the path, from 0 to 1.
    pub fn at(&self, part: f64) -> Point {
        let far = part.clamp(0.0, 1.0) * self.length();
        let next = self.reach.partition_point(|reach| *reach < far);
        let (Some(first), Some(last)) = (self.line.first(), self.line.last()) else { return Point::default() };
        if next == 0 {
            return *first;
        }
        let Some(&to) = self.line.get(next) else { return *last };
        let (from, start, end) = (self.line[next - 1], self.reach[next - 1], self.reach[next]);
        if (start - end).abs() <= 1e-7 {
            return from;
        }
        from + (to - from) * (((far - start) / (end - start)) as f32)
    }

    /// The last point.
    pub fn end(&self) -> Point {
        self.at(1.0)
    }

    /// Whether there is a catmull curve in it.
    pub(crate) fn has_catmull(&self) -> bool {
        self.nodes.iter().any(|node| node.curve == Some(Curve::Catmull))
    }

    /// The same path with fewer points on its catmull curves. osu! plays them like this, the other modes don't.
    pub(crate) fn thinned(&self) -> Self {
        let mut path = Self { nodes: self.nodes.clone(), wanted: self.wanted, ..Self::default() };
        path.walk(true);
        path
    }

    /// The same path with its control points turned over.
    pub(crate) fn flipped(&self, x: bool, y: bool, thin: bool) -> Self {
        let turn = |at: Point| Point::new(if x { -at.x } else { at.x }, if y { -at.y } else { at.y });
        let nodes = self.nodes.iter().map(|node| Node { at: turn(node.at), curve: node.curve }).collect();
        let mut path = Self { nodes, wanted: self.wanted, ..Self::default() };
        path.walk(thin);
        path
    }

    /// Works out the line and the way along it. `thin` leaves out points of catmull curves.
    fn walk(&mut self, thin: bool) {
        let removed = self.draw(thin);
        self.measure(removed);
    }

    /// Fills the line. Returns how much shorter thinning made it.
    fn draw(&mut self, thin: bool) -> f64 {
        let (mut start, mut removed) = (0, 0.0);
        let mut memory = Memory::new();
        let points = memory.get(self.nodes.len());
        points.iter_mut().zip(&self.nodes).for_each(|(point, node)| *point = node.at);
        self.line.reserve(if self.nodes.len() == 2 { 2 } else { 24 });
        for i in 0..points.len() {
            if self.nodes[i].curve.is_none() && i + 1 < points.len() {
                continue;
            }
            let part = &points[start..=i];
            let curve = self.nodes[start].curve.unwrap_or(Curve::Linear);
            start = i;
            if let [only] = part {
                self.line.push(*only);
                continue;
            }
            let first = self.line.len();
            if thin && curve == Curve::Catmull {
                let mut full = Vec::new();
                catmull(part, &mut full);
                removed += thin_out(&full, &mut self.line);
            } else {
                flatten(curve, part, &mut self.line);
            }
            if first > 0 && self.line.len() > first && self.line[first - 1] == self.line[first] {
                self.line.remove(first);
            }
        }
        removed
    }

    /// Works out how far every point is along the path, and makes the path as long as the map asks for.
    fn measure(&mut self, removed: f64) {
        let mut length = removed;
        self.reach = Vec::with_capacity(self.line.len() + 1);
        self.reach.push(0.0);
        for pair in self.line.windows(2) {
            length += f64::from((pair[1] - pair[0]).length());
            self.reach.push(length);
        }
        let Some(wanted) = self.wanted.filter(|wanted| *wanted != length) else { return };
        if let [.., before, last] = self.line[..]
            && before == last
            && wanted > length
        {
            self.reach.push(length);
            return;
        }
        self.reach.pop();
        if length > wanted {
            while self.reach.last().is_some_and(|reach| *reach >= wanted) {
                self.reach.pop();
                self.line.pop();
            }
        }
        let count = self.line.len();
        if count <= 1 {
            self.reach.push(0.0);
            return;
        }
        let (from, to) = (self.line[count - 2], self.line[count - 1]);
        let left = wanted - self.reach.last().copied().unwrap_or(0.0);
        self.line[count - 1] = from + (to - from).unit() * (left as f32);
        self.reach.push(wanted);
    }
}

/// Room for a few points without asking for memory. Most sliders need no more.
struct Memory {
    few: [Point; 32],
    many: Vec<Point>,
}

impl Memory {
    /// No points yet.
    fn new() -> Self {
        Self { few: [Point::default(); 32], many: Vec::new() }
    }

    /// Room for `count` points. What was in there before may still be there.
    fn get(&mut self, count: usize) -> &mut [Point] {
        if let Some(few) = self.few.get_mut(..count) {
            return few;
        }
        self.many.resize(count, Point::default());
        &mut self.many
    }
}

/// Turns one curve into points that are joined by straight lines.
fn flatten(curve: Curve, points: &[Point], line: &mut Vec<Point>) {
    match curve {
        Curve::Linear => line.extend_from_slice(points),
        Curve::Catmull => catmull(points, line),
        Curve::Arc => {
            if let [a, b, c] = *points
                && let Some(arc) = Arc::through(a, b, c)
                && arc.steps() < 1000.0
            {
                arc.draw(line);
            } else {
                spline(points, points.len(), line);
            }
        }
        Curve::Bezier => spline(points, points.len(), line),
        Curve::BSpline(degree) => spline(points, degree as usize, line),
    }
}

/// A part of a circle.
struct Arc {
    centre: Point,
    radius: f32,
    from: f64,
    range: f64,
    direction: f64,
}

impl Arc {
    /// The arc from `a` over `b` to `c`, unless they are all on one line.
    fn through(a: Point, b: Point, c: Point) -> Option<Self> {
        if ((b.y - a.y) * (c.x - a.x) - (b.x - a.x) * (c.y - a.y)).abs() <= 1e-3 {
            return None;
        }
        let d = 2.0 * (a.x * (b - c).y + b.x * (c - a).y + c.x * (a - b).y);
        if d == 0.0 {
            return None;
        }
        let (aa, bb, cc) = (a.length_squared(), b.length_squared(), c.length_squared());
        let centre = Point::new(aa * (b - c).y + bb * (c - a).y + cc * (a - b).y, aa * (c - b).x + bb * (a - c).x + cc * (b - a).x) / d;
        let (to_a, to_c) = (a - centre, c - centre);
        let from = f64::from(to_a.y).atan2(f64::from(to_a.x));
        let mut to = f64::from(to_c.y).atan2(f64::from(to_c.x));
        while to < from {
            to += 2.0 * PI;
        }
        let across = c - a;
        let backwards = Point::new(across.y, -across.x).dot(b - a) < 0.0;
        let range = to - from;
        Some(Self {
            centre,
            radius: to_a.length(),
            from,
            range: if backwards { 2.0 * PI - range } else { range },
            direction: if backwards { -1.0 } else { 1.0 },
        })
    }

    /// How many points it is drawn with.
    fn steps(&self) -> f64 {
        if 2.0 * self.radius <= ARC_TOLERANCE {
            return 2.0;
        }
        let bend = f64::from(1.0 - ARC_TOLERANCE / self.radius);
        (self.range / (2.0 * bend.acos())).ceil().max(2.0)
    }

    /// Adds the points of the arc to a line.
    fn draw(&self, line: &mut Vec<Point>) {
        let steps = self.steps() as usize;
        line.extend((0..steps).map(|i| {
            let angle = self.from + self.direction * (i as f64 / (steps - 1) as f64) * self.range;
            self.centre + Point::new(angle.cos() as f32, angle.sin() as f32) * self.radius
        }));
    }
}

/// Adds the points of a catmull curve to a line.
fn catmull(points: &[Point], line: &mut Vec<Point>) {
    let axis = |a: f32, b: f32, c: f32, d: f32, t: f32| {
        let (t2, t3) = (t * t, t * (t * t));
        0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
    };
    for i in 0..points.len() - 1 {
        let (b, c) = (points[i], points[i + 1]);
        let a = if i > 0 { points[i - 1] } else { b };
        let d = points.get(i + 2).copied().unwrap_or(c + c - b);
        let at = |step: usize| {
            let t = step as f32 / CATMULL_STEPS as f32;
            Point::new(axis(a.x, b.x, c.x, d.x, t), axis(a.y, b.y, c.y, d.y, t))
        };
        for step in 0..CATMULL_STEPS {
            line.extend([at(step), at(step + 1)]);
        }
    }
}

/// Drops the points of a catmull curve that lie closer than six pixels together.
fn thin_out(full: &[Point], line: &mut Vec<Point>) -> f64 {
    let (mut removed, mut since, mut start) = (0.0, 0.0, None);
    for (i, &point) in full.iter().enumerate() {
        let Some(from) = start else {
            line.push(point);
            start = Some(point);
            continue;
        };
        let direct = f64::from(point.distance(from));
        since += f64::from(full[i - 1].distance(point));
        if direct > 6.0 || (i + 1) % (CATMULL_STEPS * 2) == 0 || i + 1 == full.len() {
            line.push(point);
            removed += since - direct;
            (start, since) = (None, 0.0);
        }
    }
    removed
}

/// Halves a curve until it is flat, with a stack instead of recursion. All pieces live in one buffer.
fn spline(points: &[Point], degree: usize, line: &mut Vec<Point>) {
    let [.., last] = *points else { return };
    if points.len() == 1 {
        line.push(last);
        return;
    }
    let degree = degree.min(points.len() - 1);
    let size = degree + 1;
    let mut stack = pieces(points, degree);
    let mut memory = Memory::new();
    let (left, rest) = memory.get(size * 4).split_at_mut(size * 2 - 1);
    let (right, rest) = rest.split_at_mut(size);
    let middle = &mut rest[..size];
    while stack.len() >= size {
        let start = stack.len() - size;
        let piece = &mut stack[start..];
        let flat = piece.windows(3).all(|p| (p[0] - p[1] * 2.0 + p[2]).length_squared() <= BEZIER_TOLERANCE * BEZIER_TOLERANCE * 4.0);
        middle.copy_from_slice(piece);
        for i in 0..size {
            left[i] = middle[0];
            right[size - i - 1] = middle[size - i - 1];
            for j in 0..size - i - 1 {
                middle[j] = (middle[j] + middle[j + 1]) / 2.0;
            }
        }
        if flat {
            left[size..].copy_from_slice(&right[1..]);
            line.push(piece[0]);
            line.extend((1..degree).map(|i| (left[2 * i - 1] + left[2 * i] * 2.0 + left[2 * i + 1]) * 0.25));
            stack.truncate(start);
        } else {
            piece.copy_from_slice(right);
            stack.extend_from_slice(&left[..size]);
        }
    }
    line.push(last);
}

/// Cuts a B-spline into bezier curves, the first one at the end.
fn pieces(points: &[Point], degree: usize) -> Vec<Point> {
    let last = points.len() - 1;
    if degree == last {
        return points.to_vec();
    }
    let mut points = points.to_vec();
    let mut found = Vec::with_capacity(last - degree + 1);
    for i in 0..last - degree {
        let mut piece = vec![points[i]];
        for j in 0..degree - 1 {
            piece.push(points[i + 1]);
            for k in 1..degree - j {
                let weight = k.min(last - degree - i) as f32;
                points[i + k] = (points[i + k] * weight + points[i + k + 1]) / (weight + 1.0);
            }
        }
        piece.push(points[i + 1]);
        found.push(piece);
    }
    found.push(points[last - degree..].to_vec());
    found.into_iter().rev().flatten().collect()
}
