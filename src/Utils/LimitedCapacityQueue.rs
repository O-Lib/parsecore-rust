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

//! A queue that holds a fixed number of items and drops the oldest.

/// A first-in first-out queue with a fixed capacity.
///
/// Adding to a full queue drops the oldest item rather than growing, which is
/// how a skill keeps a window of recent objects without the window creeping.
#[derive(Debug, Clone)]
pub struct LimitedCapacityQueue<T> {
    items: Vec<Option<T>>,
    start: usize,
    end: usize,
    Count: usize,
}

impl<T> LimitedCapacityQueue<T> {
    /// Create an empty queue holding at most `capacity` items.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let mut items = Vec::with_capacity(capacity);
        items.resize_with(capacity, || None);
        Self {
            items,
            start: 0,
            end: capacity.wrapping_sub(1),
            Count: 0,
        }
    }

    /// Remove every item from the queue.
    pub fn Clear(&mut self) {
        for slot in &mut self.items {
            *slot = None;
        }
        self.start = 0;
        self.end = self.items.len().wrapping_sub(1);
        self.Count = 0;
    }

    /// Return how many items the queue holds.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.Count
    }

    /// Return whether the queue holds nothing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.Count == 0
    }

    /// Return how many items the queue can hold.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.items.len()
    }

    /// Return whether adding another item would drop one.
    #[must_use]
    pub fn Full(&self) -> bool {
        self.Count == self.items.len()
    }

    /// Add an item, dropping the oldest if the queue is full.
    pub fn Enqueue(&mut self, item: T) {
        let capacity = self.items.len();
        if capacity == 0 {
            return;
        }

        self.end = (self.end.wrapping_add(1)) % capacity;

        if self.Count == capacity {
            self.start = (self.start + 1) % capacity;
        } else {
            self.Count += 1;
        }

        self.items[self.end] = Some(item);
    }

    /// Remove and return the oldest item, or nothing when the queue is empty.
    pub fn Dequeue(&mut self) -> Option<T> {
        if self.Count == 0 {
            return None;
        }

        let result = self.items[self.start].take();
        self.start = (self.start + 1) % self.items.len();
        self.Count -= 1;
        result
    }

    /// Return an item by its place in the queue, oldest first.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&T> {
        if index >= self.Count {
            return None;
        }
        self.items[(self.start + index) % self.items.len()].as_ref()
    }

    /// Return the items in order, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        (0..self.Count).filter_map(|index| self.get(index))
    }
}

impl<T> std::ops::Index<usize> for LimitedCapacityQueue<T> {
    type Output = T;

    fn index(&self, index: usize) -> &T {
        self.get(index).expect("index out of range")
    }
}
