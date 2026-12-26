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

//! Where on a slider its ticks are.

/// A ride along a slider, there and back again.
pub(crate) struct Ride {
    start: f64,
    /// How long one way takes, in milliseconds.
    pub span: f64,
    spans: u32,
    /// How far along the path the ticks are, from 0 to 1. They are the same on the way back.
    pub ticks: Vec<f64>,
    moves: bool,
}

impl Ride {
    /// Places the ticks of a slider. They are the same for every span. `ticks` is room for them that was used before.
    pub fn new(start: f64, span: f64, pace: f64, tick_distance: f64, length: f64, spans: u32, mut ticks: Vec<f64>) -> Self {
        let length = length.min(100_000.0);
        let step = tick_distance.max(0.0).min(length);
        ticks.clear();
        if step != 0.0 {
            // No tick in the last ten milliseconds.
            let last = length - pace * 10.0;
            let mut distance = step;
            while distance < last {
                ticks.push(distance / length);
                distance += step;
            }
        }
        Self { start, span, spans, ticks, moves: step != 0.0 }
    }

    /// Whether there is anything between its head and its tail.
    pub fn repeats(&self) -> bool {
        self.moves
    }

    /// When a span starts, in milliseconds.
    pub fn span_start(&self, span: u32) -> f64 {
        self.start + f64::from(span) * self.span
    }

    /// When a tick comes, counted in the order of time.
    pub fn tick_time(&self, span: u32, index: usize) -> f64 {
        let part = if span % 2 == 1 { 1.0 - self.ticks[self.ticks.len() - 1 - index] } else { self.ticks[index] };
        self.span_start(span) + part * self.span
    }

    /// When the last tick of all is, if there are any.
    pub fn last_tick(&self) -> Option<f64> {
        let last = self.ticks.len().checked_sub(1)?;
        Some(self.tick_time(self.spans - 1, last))
    }

    /// Where osu! before lazer had the last tick: its time and how far along the path it is.
    pub fn old_last_tick(&self) -> (f64, f64) {
        let last_start = self.span_start(self.spans - 1);
        let time = (self.start + f64::from(self.spans) * self.span / 2.0).max(last_start + self.span - 36.0);
        let part = (time - last_start) / self.span;
        (time, if self.spans.is_multiple_of(2) { 1.0 - part } else { part })
    }
}
