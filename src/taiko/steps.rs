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

//! How hard every single note is, by colour, rhythm, speed and scroll speed.
//!
//! Colours and rhythms are looked at in groups, and groups of groups. All of them lie next to each other in
//! one list, so a group is nothing but a range.

use std::{
    f64::consts::{E, PI},
    ops::Range,
};

use super::{
    AT_ONCE,
    notes::{Drum, Track},
};
use crate::{
    map::Beatmap,
    math::{bell, logistic, logistic_exp, pow, progress},
    skill::Known,
};

/// Rhythms that differ less than this feel the same.
const TOLERANCE: f64 = 5.0;

/// A note and what came before it. The four last values say how hard it is.
#[derive(Default)]
pub(super) struct Step {
    pub time: f64,
    pub delta: f64,
    pub hit: bool,
    rim: bool,
    ratio: f64,
    streak: usize,
    /// How many notes of the same colour came right before.
    pub in_streak: f64,
    pub colour: f64,
    pub rhythm: f64,
    pub reading: f64,
    pub stamina: f64,
}

/// Looks at every note from the third one on. `great` is the hit window of a 300.
pub(super) fn steps(track: &Track, map: &Beatmap, slider_speed: f64, rate: f64, great: f64) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::with_capacity(track.notes.len());
    for pair in track.notes.windows(2).skip(1) {
        let (last, note) = (&pair[0], &pair[1]);
        let mut step = Step {
            time: note.time / rate,
            delta: (note.time - last.time) / rate,
            hit: note.is_hit(),
            rim: note.drum == Drum::Rim,
            ratio: 1.0,
            ..Step::default()
        };
        if let Some(before) = steps.last() {
            step.ratio = usual_ratio(step.delta / before.delta);
        }
        if step.hit {
            let time = step.time * rate;
            let scroll = slider_speed * track.effect_at(time).scroll * rate;
            step.reading = 60000.0 / map.timing.beat_at(time).length * scroll;
        }
        steps.push(step);
    }
    let hits: Vec<usize> = (0..steps.len()).filter(|i| steps[*i].hit).collect();
    colours(&mut steps, &hits);
    rhythms(&mut steps, &hits, great);
    steps.chunks_mut(AT_ONCE).for_each(readings);
    // A rhythm is only hard if there is something to do.
    for step in &mut steps {
        step.rhythm *= logistic(step.stamina - 0.5, 1.0 / 15.0, 50.0, 1.0);
    }
    steps
}

/// The nearest one of the ratios that are common between two rhythms.
fn usual_ratio(ratio: f64) -> f64 {
    /// From the same speed to five notes in the time of four.
    const USUAL: [f64; 9] = [1.0, 2.0, 1.0 / 2.0, 3.0, 1.0 / 3.0, 3.0 / 2.0, 2.0 / 3.0, 5.0 / 4.0, 4.0 / 5.0];
    USUAL.into_iter().fold(1.0, |best, one| if (one - ratio).abs() < (best - ratio).abs() { one } else { best })
}

/// Fast scrolling is hard to read, a bit less if there are many notes. Turns the tempo in `reading` into how hard it is, for
/// at most [`AT_ONCE`] steps.
fn readings(steps: &mut [Step]) {
    let mut dense = [0.0; AT_ONCE];
    for (dense, step) in dense.iter_mut().zip(&*steps).filter(|(_, step)| step.hit) {
        *dense = logistic(21000.0 / step.reading.max(1.0) / step.delta.max(1.0), 0.925, 15.0, 1.0);
    }
    for (dense, step) in dense.into_iter().zip(steps).filter(|(_, step)| step.hit) {
        let bpm = step.reading.max(1.0);
        let quick = 0.5 * logistic(bpm, 420.0, 1.0 / (120.0 / 10.0), 1.0);
        step.reading = quick + (1.0 - 0.33 * dense) * logistic(bpm, 560.0 + 8.0 * dense, (1.0 + 0.5 * dense) / (160.0 / 10.0), 1.0);
    }
}

/// Notes of one colour in a row. A drum roll or swell starts a new one.
struct Streak {
    objects: Range<usize>,
    rim: Option<bool>,
}

/// Rates how the colours change. `hits` are the places of the single hits.
fn colours(steps: &mut [Step], hits: &[usize]) {
    let mut streaks: Vec<Streak> = Vec::new();
    let mut colour = None;
    for (i, step) in steps.iter_mut().enumerate() {
        match streaks.last_mut() {
            Some(streak) if step.hit && colour == Some(step.rim) => streak.objects.end = i + 1,
            _ => streaks.push(Streak { objects: i..i + 1, rim: step.hit.then_some(step.rim) }),
        }
        if step.hit {
            colour = Some(step.rim);
        }
        step.streak = streaks.len() - 1;
        step.in_streak = (i - streaks[step.streak].objects.start) as f64;
    }

    // Streaks of the same length make a pattern, and patterns that take turns make a group.
    let count = |streak: usize| streaks[streak].objects.len();
    let mut patterns: Vec<Range<usize>> = Vec::new();
    for i in 0..streaks.len() {
        match patterns.last_mut() {
            Some(pattern) if count(i) == count(i - 1) => pattern.end = i + 1,
            _ => patterns.push(i..i + 1),
        }
    }
    let as_long = |a: usize, b: usize| count(patterns[a].start) == count(patterns[b].start);
    let returns = |i: usize| {
        i + 2 < patterns.len()
            && as_long(i, i + 2)
            && patterns[i].len() == patterns[i + 2].len()
            && streaks[patterns[i].start].rim == streaks[patterns[i + 2].start].rim
    };
    let mut groups: Vec<Range<usize>> = Vec::new();
    let mut next = 0;
    while next < patterns.len() {
        let start = next;
        while returns(next) {
            next += 1;
        }
        next += if next > start { 2 } else { 1 };
        groups.push(start..next);
    }
    let alike = |a: usize, b: usize| {
        let (a, b) = (&groups[a], &groups[b]);
        a.len() == b.len() && a.clone().zip(b.clone()).take(2).all(|(a, b)| as_long(a, b))
    };

    let settled = |index: usize| logistic_exp(E * index as f64 - 2.0 * E, 1.0);
    for (g, group) in groups.iter().enumerate() {
        let since = (1..16).find(|back| *back <= g && alike(g, g - back)).unwrap_or(17);
        let by_group = 2.0 * (1.0 - settled(since));
        for (p, pattern) in group.clone().enumerate() {
            let by_pattern = settled(p) * by_group;
            for (s, streak) in patterns[pattern].clone().enumerate() {
                let mut value = settled(s) * by_pattern * 0.5;
                if s == 0 {
                    value += by_pattern;
                    if p == 0 {
                        value += by_group;
                    }
                }
                let first = streaks[streak].objects.start;
                steps[first].colour = value * steady(steps, first);
            }
        }
    }

    // Close to a change of colour there are only two fingers for each one.
    let mut same: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    for (n, &i) in hits.iter().enumerate() {
        let (time, streak) = (steps[i].time, &streaks[steps[i].streak].objects);
        let from_start = if steps[streak.start].hit { i - streak.start } else { usize::MAX };
        let changed = n.checked_sub(from_start).and_then(|first| first.checked_sub(1)).map(|before| steps[hits[before]].time);
        let changes = hits.get(n + streak.end - i).map(|after| steps[*after].time);
        let close = changed.is_some_and(|before| time - before < 300.0) || changes.is_some_and(|after| after - time < 300.0);
        let fingers = if close { 2 } else { 8 };

        let times = &mut same[usize::from(steps[i].rim)];
        let bonus = |ms: f64| 20.0 / ms.max(1.0);
        let mut stamina = 0.5;
        if let (Some(last), Some(finger)) = (i.checked_sub(2), times.len().checked_sub(fingers)) {
            stamina += bonus(time - times[finger]) + 0.5 * bonus(time - steps[last].time);
        }
        times.push(time);
        steps[i].stamina = stamina;
    }
}

/// Colours are easier when the rhythm stays the same.
fn steady(steps: &[Step], i: usize) -> f64 {
    let Some(last) = i.checked_sub(2) else { return 1.0 };
    let (ratio, before) = (steps[i].ratio, steps[last].ratio);
    if (1.0 - ratio / before).abs() <= 0.01 {
        1.0 - ratio / 2.0 * 0.80
    } else if last <= 1 {
        1.0
    } else {
        1.0 - before / 2.0 * 0.80
    }
}

/// Hits in the same rhythm.
struct Group {
    start: f64,
    length: f64,
    count: usize,
    /// The time before its first hit.
    delta: f64,
    /// The time from hit to hit.
    every: Option<f64>,
    ratio: f64,
    /// The time from the group before.
    away: f64,
}

/// Puts neighbours together that come after about the same time.
fn alike(times: &[f64]) -> Vec<Range<usize>> {
    let near = |a: f64, b: f64| (a - b).abs() <= TOLERANCE;
    let (count, mut next, mut groups) = (times.len(), 0, Vec::new());
    while next < count {
        let start = next;
        next += 1;
        while next + 1 < count && near(times[next], times[next + 1]) {
            next += 1;
        }
        if next + 1 < count {
            // The last note of a fast group still belongs to it.
            next += usize::from(times[next + 1] > times[next] + TOLERANCE);
        } else if count > 2 && next < count && near(times[count - 1], times[count - 2]) {
            next += 1;
        }
        groups.push(start..next);
    }
    groups
}

/// The middle of all times in a group that are about the same as its second one.
fn usual_time(times: &[f64]) -> Option<f64> {
    let wanted = *times.get(1)?;
    let mut sorted = times.to_vec();
    sorted.sort_unstable_by(f64::total_cmp);
    sorted.dedup();
    let mut rest = &sorted[..];
    loop {
        let (near, after) = rest.split_at(rest.iter().position(|time| (time - rest[0]).abs() > TOLERANCE).unwrap_or(rest.len()));
        if near.contains(&wanted) {
            let half = near.len() / 2;
            let middle = if near.len() % 2 == 1 { near[half] } else { (near[half - 1] + near[half]) / 2.0 };
            return Some(middle.round_ties_even());
        }
        rest = after;
    }
}

/// Rates how the rhythm changes. `hits` are the places of the single hits.
fn rhythms(steps: &mut [Step], hits: &[usize], great: f64) {
    let deltas: Vec<f64> = hits.iter().map(|i| steps[*i].delta).collect();
    let ranges = alike(&deltas);
    let mut groups: Vec<Group> = Vec::with_capacity(ranges.len());
    for range in &ranges {
        let last = groups.last();
        let start = steps[hits[range.start]].time;
        let before = last.and_then(|last| last.every);
        let every =
            usual_time(&deltas[range.clone()]).map(|every| before.filter(|before| (every - before).abs() <= TOLERANCE).unwrap_or(every));
        groups.push(Group {
            start,
            length: steps[hits[range.end - 1]].time - start,
            count: range.len(),
            delta: deltas[range.start],
            every,
            ratio: every.zip(before).map_or(1.0, |(every, before)| every / before),
            away: last.map_or(f64::INFINITY, |last| if (start - last.start).abs() <= TOLERANCE { 0.0 } else { start - last.start }),
        });
    }

    let mut by_pattern = vec![0.0; groups.len()];
    let away: Vec<f64> = groups.iter().map(|group| group.away).collect();
    let mut known = Known::new();
    let mut before = None;
    for pattern in alike(&away) {
        let every = if pattern.len() > 1 { away[pattern.start + 1] } else { away[pattern.start] };
        by_pattern[pattern.start] = 1.15 * change(before.map_or(1.0, |before| every / before), &mut known);
        before = Some(every);
    }
    for (g, range) in ranges.iter().enumerate() {
        let boring = boring(&groups, g, great);
        let by_group = 10.0 * by_group(&groups, g, great, boring, &mut known);
        let after_gap = g.checked_sub(1).map_or(1.0, |last| after_gap(&groups[last]));
        steps[hits[range.start]].rhythm = by_group.max(by_pattern[g]) * boring * after_gap;
    }
}

/// How hard the rhythm of a group is after the one before it.
fn by_group(groups: &[Group], g: usize, great: f64, boring: f64, known: &mut Known) -> f64 {
    let group = &groups[g];
    let mut value = change(group.ratio, known) * boring;
    if let Some(every) = g.checked_sub(1).and_then(|last| groups[last].every)
        && group.count > 1
    {
        let longer = group.length - every * group.count as f64;
        if longer > 0.0 {
            value *= logistic(longer / great, 0.35, 2.0, 1.0);
        }
    }
    pow(value * logistic(group.length / great, 0.3, 2.0, 1.0), 0.75)
}

/// How little there is to gain from a rhythm that was there just before.
fn boring(groups: &[Group], g: usize, great: f64) -> f64 {
    let repeats = |count: usize| {
        let last: Vec<f64> = groups[(g + 1).saturating_sub(count)..=g].iter().rev().filter_map(|group| group.every).collect();
        let same = |i: usize| last[i + 1..].iter().any(|older| (1.0 - last[i] / older).abs() <= 0.1);
        if last.len() == count && (0..count).any(same) { 0.80 } else { 1.0 }
    };
    let long = repeats(3);
    let short = if groups[g].count < 6 { repeats(4) } else { 1.0 };
    f64::min(long, short) * (1.0 - groups[g].length * 2.0 / great).max(0.5)
}

/// A new rhythm is easier after a short group with a pause behind it.
fn after_gap(last: &Group) -> f64 {
    let gap = last.delta / last.every.unwrap_or(last.delta).max(1.0);
    1.0 - 0.75 * logistic(gap, 1.75, 20.0, 1.0) * progress(last.count as f64, 8.0, 2.0)
}

/// How hard it is to change the speed by this factor. Whole numbers and simple fractions are easy.
fn change(ratio: f64, known: &mut Known) -> f64 {
    let ratio = if ratio.is_normal() { ratio } else { 0.0 };
    known.get(ratio, || {
        let mut value = 0.0;
        for part in 1..=8 {
            value += -pow((f64::from(part) * PI * ratio).cos(), 4.0);
        }
        value += 8.0 / (1.0 + ratio);
        value += bell(ratio, 1.0, 0.5, 1.0);
        value -= bell(ratio, 1.0, 0.3, 1.0);
        value.max(0.0) / 8_f64.sqrt()
    })
}
