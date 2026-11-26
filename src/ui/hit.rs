//! Clickable regions, rebuilt every frame while drawing.

use ratatui::layout::{Position, Rect};
use uuid::Uuid;

use crate::app::{AppMode, Command};

/// What a mouse press on a region does.
#[derive(Clone, Debug, PartialEq)]
pub enum Hit {
    Tab(AppMode),
    Command(Command),
    /// A thumbnail cell or list row, by index into the visible images.
    Item(usize),
    /// The selection box of a list row or thumbnail.
    Check(usize),
    /// A collection chip. `None` is "All".
    Collection(Option<Uuid>),
    /// The picture area of the viewer.
    Canvas,
    /// The JPEG quality track.
    Quality,
    /// One output format chip.
    Format(String),
    /// Anywhere on the library list or grid, for the wheel.
    Library,
    /// A line in the file picker.
    Pick(usize),
}

#[derive(Default)]
pub struct HitMap {
    items: Vec<(Rect, Hit)>,
}

impl HitMap {
    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn push(&mut self, rect: Rect, hit: Hit) {
        if !rect.is_empty() {
            self.items.push((rect, hit));
        }
    }

    /// The topmost region under the pointer: the one added last.
    pub fn at(&self, column: u16, row: u16) -> Option<&(Rect, Hit)> {
        let pos = Position::new(column, row);
        self.items.iter().rev().find(|(rect, _)| rect.contains(pos))
    }

    /// The first region added for `hit`.
    pub fn rect_of(&self, hit: &Hit) -> Option<Rect> {
        self.items
            .iter()
            .find(|(_, candidate)| candidate == hit)
            .map(|(rect, _)| *rect)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_region_added_wins() {
        let mut hits = HitMap::default();
        hits.push(Rect::new(0, 0, 10, 10), Hit::Library);
        hits.push(Rect::new(2, 2, 3, 3), Hit::Canvas);
        assert_eq!(hits.at(3, 3).map(|(_, hit)| hit), Some(&Hit::Canvas));
        assert_eq!(hits.at(8, 8).map(|(_, hit)| hit), Some(&Hit::Library));
        assert!(hits.at(20, 20).is_none());
    }

    #[test]
    fn empty_rectangles_are_not_clickable() {
        let mut hits = HitMap::default();
        hits.push(Rect::new(1, 1, 0, 4), Hit::Library);
        assert!(hits.is_empty());
    }
}
