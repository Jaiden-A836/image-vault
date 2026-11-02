//! In-memory image editing with undo/redo.

pub mod history;
pub mod ops;

use std::path::Path;

use image::DynamicImage;

use crate::editor::history::EditHistory;
use crate::editor::ops::{apply_op, EditOp};
use crate::error::VaultResult;

pub struct EditDocument {
    pub history: EditHistory,
    pub preview: Option<DynamicImage>,
}

impl EditDocument {
    pub fn open(path: &Path) -> VaultResult<Self> {
        let img = image::open(path)?;
        Ok(Self {
            history: EditHistory::new(img),
            preview: None,
        })
    }

    pub fn current(&self) -> &DynamicImage {
        self.history.current()
    }

    pub fn apply(&mut self, op: EditOp) -> VaultResult<()> {
        let next = apply_op(self.history.current(), &op)?;
        self.history.push(next);
        self.preview = None;
        Ok(())
    }

    pub fn undo(&mut self) {
        self.history.undo();
        self.preview = None;
    }

    pub fn redo(&mut self) {
        self.history.redo();
        self.preview = None;
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn set_preview(&mut self, op: &EditOp) -> VaultResult<()> {
        self.preview = Some(apply_op(self.history.current(), op)?);
        Ok(())
    }

    pub fn clear_preview(&mut self) {
        self.preview = None;
    }

    pub fn display_image(&self) -> &DynamicImage {
        self.preview
            .as_ref()
            .unwrap_or_else(|| self.history.current())
    }

    pub fn save(&self, path: &Path, format: image::ImageFormat) -> VaultResult<()> {
        self.history.current().save_with_format(path, format)?;
        Ok(())
    }

    pub fn save_visible(&self, path: &Path, format: image::ImageFormat) -> VaultResult<()> {
        self.display_image().save_with_format(path, format)?;
        Ok(())
    }
}
