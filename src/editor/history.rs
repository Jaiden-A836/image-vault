//! Undo/redo stack for edited images.

use image::DynamicImage;

pub struct EditHistory {
    stack: Vec<DynamicImage>,
    index: usize,
    max_depth: usize,
}

impl EditHistory {
    pub fn new(initial: DynamicImage) -> Self {
        Self {
            stack: vec![initial],
            index: 0,
            max_depth: 32,
        }
    }

    pub fn current(&self) -> &DynamicImage {
        &self.stack[self.index]
    }

    pub fn push(&mut self, image: DynamicImage) {
        if self.index + 1 < self.stack.len() {
            self.stack.truncate(self.index + 1);
        }
        self.stack.push(image);
        if self.stack.len() > self.max_depth {
            let drain = self.stack.len() - self.max_depth;
            self.stack.drain(0..drain);
            self.index = self.index.saturating_sub(drain);
        }
        self.index = self.stack.len() - 1;
    }

    pub fn undo(&mut self) {
        if self.can_undo() {
            self.index -= 1;
        }
    }

    pub fn redo(&mut self) {
        if self.can_redo() {
            self.index += 1;
        }
    }

    pub fn can_undo(&self) -> bool {
        self.index > 0
    }

    pub fn can_redo(&self) -> bool {
        self.index + 1 < self.stack.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;

    fn pixel() -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255])))
    }

    #[test]
    fn undo_redo() {
        let mut h = EditHistory::new(pixel());
        h.push(pixel());
        h.push(pixel());
        assert!(h.can_undo());
        h.undo();
        assert!(h.can_redo());
    }
}
