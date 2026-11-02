//! Cached protocol instances for viewer thumbnails.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ratatui::layout::Rect;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::Protocol;
use ratatui_image::Resize;

use crate::error::{VaultError, VaultResult};

#[derive(Default)]
pub struct ProtocolCache {
    inner: Mutex<HashMap<(PathBuf, u16, u16), Arc<Protocol>>>,
}

impl ProtocolCache {
    pub fn get_or_insert(
        &self,
        picker: &Picker,
        path: PathBuf,
        cell_width: u16,
        cell_height: u16,
    ) -> VaultResult<Arc<Protocol>> {
        let key = (path.clone(), cell_width, cell_height);
        {
            let guard = self
                .inner
                .lock()
                .map_err(|_| VaultError::Message("cache lock poisoned".into()))?;
            if let Some(p) = guard.get(&key) {
                return Ok(Arc::clone(p));
            }
        }
        let img = image::open(&path)?;
        let area = Rect::new(0, 0, cell_width, cell_height);
        let protocol = picker
            .new_protocol(img, area, Resize::Fit(None))
            .map_err(|e| VaultError::Message(e.to_string()))?;
        let arc = Arc::new(protocol);
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VaultError::Message("cache lock poisoned".into()))?;
        guard.insert(key, Arc::clone(&arc));
        Ok(arc)
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.clear();
        }
    }
}
