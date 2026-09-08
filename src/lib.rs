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

//! A Rust library for osu! beatmaps: parsing, mods, star rating and
//! performance points.
//!
//! The module tree follows the same shape as the rest of ParseCore, so that a
//! reader can move between the two without translating: `Beatmaps` decodes and
//! writes files, `Rulesets` holds each mode's objects, conversion, skills and
//! scoring, `Scoring` describes a score, and `Utils` carries the arithmetic
//! everything else is built on.
//!
//! # Precision
//!
//! Star ratings and performance points are identical, to the last bit, to the
//! ones the game awards. Much of the geometry runs in [`f32`] and narrows at
//! every step rather than at the end. Where a value is deliberately held at one
//! width or the other, it is spelled out in the type rather than left to a
//! conversion, and the places where the two mix are commented.

#![forbid(unsafe_code)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]

pub mod Audio;
pub mod Beatmaps;
pub mod Rulesets;
pub mod Scoring;
pub mod Utils;
