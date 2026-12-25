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

use std::{f64::consts::PI, mem::take, sync::OnceLock};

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

/// One point of the line that is drawn for a path.
#[derive(Clone, Copy, Debug)]
struct Step {
    at: Point,
    /// How far along the path it is.
    far: f64,
}

/// The way a slider takes, relative to its head.
#[derive(Clone, Debug, Default)]
pub struct Path {
    nodes: Vec<Node>,
    wanted: Option<f64>,
    /// The way as a line. Many questions can be answered without it, so it is only drawn when somebody needs it.
    line: OnceLock<Box<[Step]>>,
    /// Filled as soon as the path was drawn once.
    drawn: OnceLock<()>,
}

/// Room to draw in. A map needs only one for all of its sliders.
#[derive(Default)]
pub(crate) struct Paper {
    line: Vec<Step>,
    /// The pieces of a curve that aren't drawn yet.
    pieces: Vec<Point>,
}

/// The line of a path.
#[derive(Clone, Copy)]
pub(crate) struct Line<'a>(&'a [Step]);

/// How a path is drawn.
#[derive(Clone, Copy, Default)]
pub(crate) struct Style {
    /// Turned over from left to right.
    pub flip_x: bool,
    /// Turned over from top to bottom.
    pub flip_y: bool,
    /// Leaves out points of catmull curves. osu! plays them like this, the other modes don't.
    pub thin: bool,
}

/// The line follows from everything else.
impl PartialEq for Path {
    fn eq(&self, other: &Self) -> bool {
        (&self.nodes, self.wanted) == (&other.nodes, other.wanted)
    }
}

impl Path {
    /// The path through `nodes`. It is cut or stretched to `wanted`, if there is one.
    pub fn new(nodes: Vec<Node>, wanted: Option<f64>) -> Self {
        Self { nodes, wanted, ..Self::default() }
    }

    /// The line, drawn once and kept.
    fn line(&self) -> Line<'_> {
        Line(self.line.get_or_init(|| {
            let mut paper = Paper::default();
            draw(&self.nodes, self.wanted, Style::default(), &mut paper);
            paper.line.into_boxed_slice()
        }))
    }

    /// The line for a moment. All lines together take more memory than the map itself, so the first time none is kept.
    /// Whoever rates a map again will probably do it more often, for example with other mods. That is when lines are kept.
    pub(crate) fn draw<'a>(&'a self, style: Style, paper: &'a mut Paper) -> Line<'a> {
        let plain = !(style.flip_x || style.flip_y || style.thin && self.has_catmull());
        if plain && let Some(line) = self.line.get() {
            return Line(line);
        }
        draw(&self.nodes, self.wanted, style, paper);
        if plain && self.drawn.set(()).is_err() {
            return Line(self.line.get_or_init(|| paper.line.as_slice().into()));
        }
        Line(&paper.line)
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
        self.line().length()
    }

    /// Whether it is so short that it goes nowhere.
    pub(crate) fn is_point(&self) -> bool {
        !self.surely_moves() && self.length().abs() <= 1e-7
    }

    /// Whether it can be told without the line that it goes somewhere: when both ends are more than a pixel apart. The
    /// circle of an arc must not be so large that rounding could bring them together.
    fn surely_moves(&self) -> bool {
        let (Some(first), Some(last)) = (self.nodes.first(), self.nodes.last()) else { return false };
        if self.wanted.is_some_and(|wanted| wanted <= 1e-7) || (last.at - first.at).length_squared() <= 1.0 {
            return false;
        }
        if self.nodes.iter().all(|node| node.curve != Some(Curve::Arc)) {
            return true;
        }
        let [a, b, c] = self.nodes[..] else { return false };
        let (ab, bc, ca) = (b.at - a.at, c.at - b.at, a.at - c.at);
        let sides = f64::from(ab.length_squared()) * f64::from(bc.length_squared()) * f64::from(ca.length_squared());
        let twice_area = f64::from(ab.x) * f64::from(bc.y) - f64::from(ab.y) * f64::from(bc.x);
        b.curve.is_none() && c.curve.is_none() && sides.sqrt() < 2.0 * 10_000.0 * twice_area.abs()
    }

    /// Where something is that has gone this part of the path, from 0 to 1.
    pub fn at(&self, part: f64) -> Point {
        self.line().at(part)
    }

    /// The last point.
    pub fn end(&self) -> Point {
        self.at(1.0)
    }

    /// Whether there is a catmull curve in it.
    fn has_catmull(&self) -> bool {
        self.nodes.iter().any(|node| node.curve == Some(Curve::Catmull))
    }
}

impl Line<'_> {
    /// How long it is.
    pub fn length(self) -> f64 {
        self.0.last().map_or(0.0, |step| step.far)
    }

    /// Where something is that has gone this part of the line, from 0 to 1.
    pub fn at(self, part: f64) -> Point {
        let line = self.0;
        let (Some(first), Some(last)) = (line.first(), line.last()) else { return Point::default() };
        let far = part.clamp(0.0, 1.0) * last.far;
        let next = line.partition_point(|step| step.far < far);
        if next == 0 {
            return first.at;
        }
        let Some(to) = line.get(next) else { return last.at };
        let from = &line[next - 1];
        if (from.far - to.far).abs() <= 1e-7 {
            return from.at;
        }
        from.at + (to.at - from.at) * (((far - from.far) / (to.far - from.far)) as f32)
    }
}

/// Draws a line and measures it on the way.
struct Pen<'a> {
    line: &'a mut Vec<Step>,
    pieces: &'a mut Vec<Point>,
    length: f64,
    /// Whatever comes after this length is cut off anyway.
    enough: f64,
    /// The next point is left out if it is where the pen is already.
    joint: bool,
}

impl Pen<'_> {
    /// Goes to the next point. Returns whether the line is long enough.
    fn go(&mut self, at: Point) -> bool {
        if let Some(last) = self.line.last() {
            if self.joint && last.at == at {
                self.joint = false;
                return false;
            }
            self.length += f64::from((at - last.at).length());
        }
        self.joint = false;
        self.line.push(Step { at, far: self.length });
        self.length > self.enough
    }

    /// Goes through all of these points, or until the line is long enough.
    fn follow(&mut self, points: impl IntoIterator<Item = Point>) -> bool {
        points.into_iter().any(|at| self.go(at))
    }
}

/// Draws the line through `nodes`.
fn draw(nodes: &[Node], wanted: Option<f64>, style: Style, paper: &mut Paper) {
    let Style { flip_x, flip_y, thin } = style;
    let turn = |at: Point| Point::new(if flip_x { -at.x } else { at.x }, if flip_y { -at.y } else { at.y });
    let mut memory = Memory::new();
    let points = memory.get(nodes.len());
    points.iter_mut().zip(nodes).for_each(|(point, node)| *point = turn(node.at));
    let thin = thin && nodes.iter().any(|node| node.curve == Some(Curve::Catmull));
    // Thinning makes a line longer in the end, so nobody knows on the way how long it is.
    let enough = wanted.filter(|_| !thin).unwrap_or(f64::INFINITY);
    let Paper { line, pieces } = paper;
    line.clear();
    line.reserve(if nodes.len() == 2 { 2 } else { 24 });
    let mut pen = Pen { line, pieces, length: 0.0, enough, joint: false };
    let (mut start, mut removed) = (0, 0.0);
    for i in 0..points.len() {
        if nodes[i].curve.is_none() && i + 1 < points.len() {
            continue;
        }
        let part = &points[start..=i];
        let curve = nodes[start].curve.unwrap_or(Curve::Linear);
        start = i;
        pen.joint = part.len() > 1;
        let done = if let [only] = part {
            pen.go(*only)
        } else if thin && curve == Curve::Catmull {
            let mut few = Vec::new();
            removed += thin_out(&catmull(part).collect::<Vec<_>>(), &mut few);
            pen.follow(few)
        } else {
            flatten(curve, part, &mut pen)
        };
        if done {
            break;
        }
    }
    let Pen { line, mut length, .. } = pen;
    if thin {
        length = removed;
        for i in 1..line.len() {
            length += f64::from((line[i].at - line[i - 1].at).length());
            line[i].far = length;
        }
    }
    if let Some(wanted) = wanted {
        fit(line, length, wanted);
    }
}

/// Makes a line as long as the map asks for.
fn fit(line: &mut Vec<Step>, length: f64, wanted: f64) {
    let [.., before, last] = line[..] else {
        return;
    };
    if wanted == length || before.at == last.at && wanted > length {
        return;
    }
    if wanted <= 0.0 {
        return line.truncate(1);
    }
    // Everything behind the first point that is too far away goes, and the way there ends where it has to.
    while line.len() > 2 && line[line.len() - 2].far >= wanted {
        line.pop();
    }
    if let [.., from, to] = &mut line[..] {
        let left = wanted - from.far;
        *to = Step { at: from.at + (to.at - from.at).unit() * (left as f32), far: wanted };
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

/// Draws one curve as straight lines. Returns whether the line is long enough.
fn flatten(curve: Curve, points: &[Point], pen: &mut Pen) -> bool {
    match curve {
        Curve::Linear => pen.follow(points.iter().copied()),
        Curve::Catmull => pen.follow(catmull(points)),
        Curve::Arc => {
            if let [a, b, c] = *points
                && let Some(arc) = Arc::through(a, b, c)
                && let steps = arc.steps()
                && steps < 1000.0
            {
                pen.follow(arc.points(steps as usize))
            } else {
                spline(points, points.len(), pen)
            }
        }
        Curve::Bezier => spline(points, points.len(), pen),
        Curve::BSpline(degree) => spline(points, degree as usize, pen),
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

    /// The points of the arc.
    fn points(&self, steps: usize) -> impl Iterator<Item = Point> {
        (0..steps).map(move |i| {
            let angle = self.from + self.direction * (i as f64 / (steps - 1) as f64) * self.range;
            self.centre + Point::new(angle.cos() as f32, angle.sin() as f32) * self.radius
        })
    }
}

/// The points of a catmull curve.
fn catmull(points: &[Point]) -> impl Iterator<Item = Point> {
    let axis = |a: f32, b: f32, c: f32, d: f32, t: f32| {
        let (t2, t3) = (t * t, t * (t * t));
        0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
    };
    (0..points.len() - 1).flat_map(move |i| {
        let (b, c) = (points[i], points[i + 1]);
        let a = if i > 0 { points[i - 1] } else { b };
        let d = points.get(i + 2).copied().unwrap_or(c + c - b);
        let at = move |step: usize| {
            let t = step as f32 / CATMULL_STEPS as f32;
            Point::new(axis(a.x, b.x, c.x, d.x, t), axis(a.y, b.y, c.y, d.y, t))
        };
        (0..CATMULL_STEPS).flat_map(move |step| [at(step), at(step + 1)])
    })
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
fn spline(points: &[Point], degree: usize, pen: &mut Pen) -> bool {
    let [.., last] = *points else { return false };
    if points.len() == 1 {
        return pen.go(last);
    }
    let degree = degree.min(points.len() - 1);
    let size = degree + 1;
    let mut stack = take(pen.pieces);
    cut(points, degree, &mut stack);
    stack.reserve(size * 6);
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
            let inner = (1..degree).map(|i| (left[2 * i - 1] + left[2 * i] * 2.0 + left[2 * i + 1]) * 0.25);
            if pen.go(piece[0]) || pen.follow(inner) {
                *pen.pieces = stack;
                return true;
            }
            stack.truncate(start);
        } else {
            piece.copy_from_slice(right);
            stack.extend_from_slice(&left[..size]);
        }
    }
    *pen.pieces = stack;
    pen.go(last)
}

/// Cuts a B-spline into bezier curves, the first one at the end.
fn cut(points: &[Point], degree: usize, pieces: &mut Vec<Point>) {
    pieces.clear();
    let last = points.len() - 1;
    if degree == last {
        return pieces.extend_from_slice(points);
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
    pieces.extend(found.into_iter().rev().flatten());
}
