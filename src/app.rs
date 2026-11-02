//! Application state, input handling, and mode switching.

use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::GenericImageView;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::Protocol;
use uuid::Uuid;

use crate::config::VaultPaths;
use crate::convert::{
    batch_convert, default_dest_name, export_edited, image_format_from_record, parse_format,
    unique_output_path, validate_quality, ConvertOptions,
};
use crate::editor::ops::EditOp;
use crate::editor::EditDocument;
use crate::library::models::Collection;
use crate::library::{
    delete_library_file, rename_library_file, ImageFilter, ImageLibrary, ImageRecord,
};
use crate::render::{RenderService, RenderSlot};
use crate::worker::ThumbnailWorker;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Library = 0,
    Viewer = 1,
    Convert = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerTool {
    Navigate,
    Crop,
    Erase,
}

#[derive(Debug, Clone, Copy)]
pub struct SelectionRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Default for SelectionRect {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 32,
            height: 32,
        }
    }
}

pub struct AppState {
    pub mode: AppMode,
    pub library: ImageLibrary,
    pub images: Vec<ImageRecord>,
    pub collections: Vec<Collection>,
    pub filter: ImageFilter,
    pub library_selection: usize,
    pub convert_selected: HashSet<Uuid>,
    pub convert_format: String,
    pub convert_quality: u8,
    pub convert_output_dir: PathBuf,
    pub status_message: String,
    pub should_quit: bool,
    pub input_buffer: String,
    pub input_mode: InputMode,
    pub render: RenderService,
    pub thumb_worker: ThumbnailWorker,
    pub editor: Option<EditDocument>,
    pub viewer_protocol: Option<Arc<Protocol>>,
    pub library_protocol: Option<Arc<Protocol>>,
    pub viewer_render_path: Option<PathBuf>,
    pub viewer_tag: u64,
    pub library_tag: u64,
    pub viewer_zoom: f32,
    pub preview_cells: Option<(u16, u16)>,
    pub library_cells: Option<(u16, u16)>,
    pub list_hit: Option<(u16, u16)>,
    pub list_scroll: usize,
    pub import_queue: VecDeque<PathBuf>,
    pub import_stats: (usize, usize, usize),
    pub viewer_tool: ViewerTool,
    pub selection_rect: SelectionRect,
    pub preview_edits: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Search,
    ImportPath,
    Rename,
    SetOutputDir,
    CollectionName,
}

impl AppState {
    pub fn new(library: ImageLibrary, picker: Picker) -> Self {
        let render = RenderService::new(picker);
        let convert_output_dir = directories::UserDirs::new()
            .map(|u| u.home_dir().join("Downloads/image-vault-export"))
            .unwrap_or_else(|| PathBuf::from("."));
        let mut app = Self {
            mode: AppMode::Library,
            library,
            images: Vec::new(),
            collections: Vec::new(),
            filter: ImageFilter::default(),
            library_selection: 0,
            convert_selected: HashSet::new(),
            convert_format: "png".into(),
            convert_quality: 90,
            convert_output_dir,
            status_message: String::new(),
            should_quit: false,
            input_buffer: String::new(),
            input_mode: InputMode::Normal,
            render,
            thumb_worker: ThumbnailWorker::default(),
            editor: None,
            viewer_protocol: None,
            library_protocol: None,
            viewer_render_path: None,
            viewer_tag: 1,
            library_tag: 1,
            viewer_zoom: 1.0,
            preview_cells: None,
            library_cells: None,
            list_hit: None,
            list_scroll: 0,
            import_queue: VecDeque::new(),
            import_stats: (0, 0, 0),
            viewer_tool: ViewerTool::Navigate,
            selection_rect: SelectionRect::default(),
            preview_edits: false,
        };
        app.reload_catalog();
        app
    }

    pub fn reload_catalog(&mut self) {
        self.images = self.library.store.list_images().unwrap_or_default();
        self.collections = self.library.store.list_collections().unwrap_or_default();
        if self.library_selection >= self.filtered_images().len() {
            self.library_selection = self.filtered_images().len().saturating_sub(1);
        }
    }

    pub fn filtered_images(&self) -> Vec<&ImageRecord> {
        let collection_ids: Option<HashSet<Uuid>> = self.filter.collection_id.map(|cid| {
            self.library
                .store
                .images_in_collection(cid)
                .unwrap_or_default()
                .into_iter()
                .collect()
        });
        self.images
            .iter()
            .filter(|img| self.filter.matches(img))
            .filter(|img| {
                collection_ids
                    .as_ref()
                    .is_none_or(|set| set.contains(&img.id))
            })
            .collect()
    }

    pub fn selected_record(&self) -> Option<ImageRecord> {
        self.filtered_images()
            .get(self.library_selection)
            .map(|r| (*r).clone())
    }

    pub fn selected_id(&self) -> Option<Uuid> {
        self.selected_record().map(|r| r.id)
    }

    pub fn ensure_viewer_loaded(&mut self, path: &Path) {
        if self.editor.is_none() {
            match EditDocument::open(path) {
                Ok(doc) => {
                    self.editor = Some(doc);
                    self.invalidate_viewer();
                }
                Err(e) => self.status_message = format!("Open failed: {e}"),
            }
        }
    }

    fn clear_viewer_frame(&mut self) {
        self.viewer_protocol = None;
        self.preview_cells = None;
    }

    pub fn invalidate_viewer(&mut self) {
        self.clear_viewer_frame();
        self.viewer_tag = self.viewer_tag.wrapping_add(1);
        if let Some(ed) = self.editor.as_ref() {
            let tmp =
                std::env::temp_dir().join(format!("image-vault-preview-{}.png", self.viewer_tag));
            if ed.display_image().save(&tmp).is_ok() {
                self.viewer_render_path = Some(tmp);
            }
        }
    }

    pub fn viewer_image_path(&self) -> Option<PathBuf> {
        if let Some(p) = &self.viewer_render_path {
            return Some(p.clone());
        }
        self.selected_record()
            .map(|r| self.library.absolute_path(&r.relative_path))
    }

    pub fn handle_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
        if key.kind != KeyEventKind::Press {
            return;
        }
        if self.input_mode != InputMode::Normal {
            self.handle_input_key(key);
            return;
        }
        match key.code {
            KeyCode::Char('q') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
            }
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Tab => self.cycle_mode(1),
            KeyCode::BackTab => self.cycle_mode(-1),
            KeyCode::Char('1') => self.mode = AppMode::Library,
            KeyCode::Char('2') => self.mode = AppMode::Viewer,
            KeyCode::Char('3') => self.mode = AppMode::Convert,
            _ => match self.mode {
                AppMode::Library => self.library_key(key),
                AppMode::Viewer => self.viewer_key(key),
                AppMode::Convert => self.convert_key(key),
            },
        }
    }

    fn cycle_mode(&mut self, delta: i8) {
        let next = (self.mode as i8 + delta).rem_euclid(3) as u8;
        self.mode = match next {
            0 => AppMode::Library,
            1 => AppMode::Viewer,
            _ => AppMode::Convert,
        };
    }

    fn library_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::{KeyCode, KeyModifiers};
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.library_selection = self.library_selection.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let max = self.filtered_images().len().saturating_sub(1);
                if self.library_selection < max {
                    self.library_selection += 1;
                }
            }
            KeyCode::Char('/') => {
                self.input_mode = InputMode::Search;
                self.input_buffer = self.filter.query.clone();
            }
            KeyCode::Char('f') => {
                self.filter.favorites_only = !self.filter.favorites_only;
                self.library_selection = 0;
            }
            KeyCode::Char('i') => {
                self.input_mode = InputMode::ImportPath;
                self.input_buffer.clear();
            }
            KeyCode::Char('x') => {
                if let Some(id) = self.selected_id() {
                    if self.convert_selected.contains(&id) {
                        self.convert_selected.remove(&id);
                    } else {
                        self.convert_selected.insert(id);
                    }
                }
            }
            KeyCode::Char('o') | KeyCode::Enter => {
                self.open_viewer();
            }
            KeyCode::Char('e') => self.export_original(),
            KeyCode::Char('F') if key.modifiers.contains(KeyModifiers::SHIFT) => {
                if let Some(id) = self.selected_id() {
                    let record = self.selected_record().unwrap();
                    let fav = !record.favorite;
                    let _ = self.library.store.set_favorite(id, fav);
                    self.reload_catalog();
                }
            }
            KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.input_mode = InputMode::Rename;
                self.input_buffer.clear();
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.input_mode = InputMode::CollectionName;
                self.input_buffer.clear();
            }
            KeyCode::Delete => self.delete_selected(),
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.delete_selected();
            }
            _ => {}
        }
    }

    fn viewer_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Char('o') => self.mode = AppMode::Library,
            KeyCode::Left => self.move_selection(-1),
            KeyCode::Right if self.viewer_tool == ViewerTool::Navigate => self.move_selection(1),
            KeyCode::Char('z') => {
                self.viewer_zoom = (self.viewer_zoom + 0.1).min(3.0);
                self.clear_viewer_frame();
            }
            KeyCode::Char('x') => {
                self.viewer_zoom = (self.viewer_zoom - 0.1).max(0.25);
                self.clear_viewer_frame();
            }
            KeyCode::Char('0') => {
                self.viewer_zoom = 1.0;
                self.clear_viewer_frame();
            }
            KeyCode::Char('a') => self.apply_resize_from_zoom(),
            KeyCode::Char('r') => self.apply_edit(EditOp::Rotate90),
            KeyCode::Char('H') => self.apply_edit(EditOp::FlipHorizontal),
            KeyCode::Char('V') => self.apply_edit(EditOp::FlipVertical),
            KeyCode::Char('u') => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.undo();
                    self.invalidate_viewer();
                }
            }
            KeyCode::Char('y') => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.redo();
                    self.invalidate_viewer();
                }
            }
            KeyCode::Char('c') => self.viewer_tool = ViewerTool::Crop,
            KeyCode::Char('e') => self.viewer_tool = ViewerTool::Erase,
            KeyCode::Char('n') => self.move_selection(1),
            KeyCode::Char('p') => self.move_selection(-1),
            KeyCode::Char('s') => self.save_edited(),
            KeyCode::Enter => self.apply_tool_region(),
            KeyCode::Char('j') => self.adjust_region(0, 1, key.modifiers),
            KeyCode::Char('k') => self.adjust_region(0, -1, key.modifiers),
            KeyCode::Char('l') if self.viewer_tool != ViewerTool::Navigate => {
                self.adjust_region(1, 0, key.modifiers)
            }
            KeyCode::Char('h') if self.viewer_tool != ViewerTool::Navigate => {
                self.adjust_region(-1, 0, key.modifiers)
            }
            KeyCode::Char('P') => {
                self.preview_edits = !self.preview_edits;
                if self.preview_edits {
                    self.apply_zoom_preview();
                } else if let Some(ed) = self.editor.as_mut() {
                    ed.clear_preview();
                }
                self.invalidate_viewer();
            }
            _ => {}
        }
    }

    fn convert_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Char('o') => self.mode = AppMode::Library,
            KeyCode::Char('f') => self.cycle_format(),
            KeyCode::Char(']') => {
                self.convert_quality = validate_quality(self.convert_quality.saturating_add(5));
            }
            KeyCode::Char('[') => {
                self.convert_quality = validate_quality(self.convert_quality.saturating_sub(5));
            }
            KeyCode::Char('d') => {
                self.input_mode = InputMode::SetOutputDir;
                self.input_buffer = self.convert_output_dir.display().to_string();
            }
            KeyCode::Enter => self.run_batch_convert(),
            _ => {}
        }
    }

    fn handle_input_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::{KeyCode, KeyEventKind};
        if key.kind != KeyEventKind::Press {
            return;
        }
        match key.code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
                self.input_buffer.clear();
            }
            KeyCode::Enter => self.submit_input(),
            KeyCode::Backspace => {
                self.input_buffer.pop();
            }
            KeyCode::Char(c) => {
                self.input_buffer.push(c);
            }
            _ => {}
        }
    }

    fn submit_input(&mut self) {
        match self.input_mode {
            InputMode::Search => {
                self.filter.query = self.input_buffer.trim().to_string();
                self.library_selection = 0;
            }
            InputMode::ImportPath => {
                self.enqueue_import(PathBuf::from(self.input_buffer.trim()));
            }
            InputMode::Rename => {
                if let Some(record) = self.selected_record() {
                    let new_name = self.input_buffer.trim();
                    if !new_name.is_empty() {
                        match rename_library_file(
                            &self.library.paths,
                            &record.relative_path,
                            new_name,
                        ) {
                            Ok((_, rel)) => {
                                let _ = self
                                    .library
                                    .store
                                    .rename_file_metadata(record.id, &rel, new_name);
                                self.reload_catalog();
                            }
                            Err(e) => self.status_message = e.to_string(),
                        }
                    }
                }
            }
            InputMode::SetOutputDir => {
                self.convert_output_dir = PathBuf::from(self.input_buffer.trim());
            }
            InputMode::CollectionName => {
                let name = self.input_buffer.trim().to_string();
                if !name.is_empty() {
                    self.add_to_named_collection(&name);
                }
            }
            InputMode::Normal => {}
        }
        self.input_mode = InputMode::Normal;
        self.input_buffer.clear();
    }

    fn delete_selected(&mut self) {
        let Some(record) = self.selected_record() else {
            return;
        };
        let rel = record.relative_path.clone();
        let id = record.id;
        let _ = delete_library_file(&self.library.paths, &rel);
        let _ = self.library.store.delete_image(id);
        self.reload_catalog();
        self.status_message = "Deleted image".into();
    }

    fn move_selection(&mut self, delta: i32) {
        let len = self.filtered_images().len();
        if len == 0 {
            return;
        }
        let next = (self.library_selection as i32 + delta).clamp(0, len as i32 - 1) as usize;
        self.library_selection = next;
        self.editor = None;
        self.viewer_render_path = None;
        self.invalidate_viewer();
    }

    fn apply_edit(&mut self, op: EditOp) {
        if let Some(ed) = self.editor.as_mut() {
            match ed.apply(op) {
                Ok(()) => {
                    self.invalidate_viewer();
                    self.status_message = "Edit applied".into();
                }
                Err(e) => self.status_message = e.to_string(),
            }
        }
    }

    fn adjust_region(&mut self, dx: i32, dy: i32, mods: crossterm::event::KeyModifiers) {
        let r = &mut self.selection_rect;
        if mods.contains(crossterm::event::KeyModifiers::SHIFT) {
            if dx > 0 {
                r.x = r.x.saturating_add(1);
            } else if dx < 0 {
                r.x = r.x.saturating_sub(1);
            }
            if dy > 0 {
                r.y = r.y.saturating_add(1);
            } else if dy < 0 {
                r.y = r.y.saturating_sub(1);
            }
            return;
        }
        if dx > 0 {
            r.width = r.width.saturating_add(8);
        } else if dx < 0 {
            r.width = r.width.saturating_sub(8).max(1);
        }
        if dy > 0 {
            r.height = r.height.saturating_add(8);
        } else if dy < 0 {
            r.height = r.height.saturating_sub(8).max(1);
        }
    }

    fn apply_tool_region(&mut self) {
        let op = match self.viewer_tool {
            ViewerTool::Navigate => return,
            ViewerTool::Crop => EditOp::Crop {
                x: self.selection_rect.x,
                y: self.selection_rect.y,
                width: self.selection_rect.width.max(1),
                height: self.selection_rect.height.max(1),
            },
            ViewerTool::Erase => EditOp::EraseRect {
                x: self.selection_rect.x,
                y: self.selection_rect.y,
                width: self.selection_rect.width.max(1),
                height: self.selection_rect.height.max(1),
            },
        };
        self.apply_edit(op);
        self.viewer_tool = ViewerTool::Navigate;
    }

    fn apply_zoom_preview(&mut self) {
        let Some(ed) = self.editor.as_mut() else {
            return;
        };
        let (w, h) = ed.current().dimensions();
        let nw = ((w as f32) * self.viewer_zoom).max(1.0) as u32;
        let nh = ((h as f32) * self.viewer_zoom).max(1.0) as u32;
        let _ = ed.set_preview(&EditOp::Resize {
            width: nw,
            height: nh,
        });
    }

    fn save_edited(&mut self) {
        let Some(record) = self.selected_record() else {
            return;
        };
        let Some(ed) = self.editor.as_ref() else {
            return;
        };
        let format = image_format_from_record(&record.format);
        let name = default_dest_name(&record.original_filename, format);
        let dest = unique_output_path(&self.convert_output_dir.join(name));
        let _ = std::fs::create_dir_all(&self.convert_output_dir);
        let tmp = std::env::temp_dir().join(format!("image-vault-edit-{}.png", record.id));
        let saved = if self.preview_edits {
            ed.save_visible(&tmp, format)
        } else {
            ed.save(&tmp, format)
        };
        if saved.is_ok() {
            let options = ConvertOptions {
                format,
                jpeg_quality: self.convert_quality,
            };
            match export_edited(&tmp, &dest, &options) {
                Ok(()) => self.status_message = format!("Saved to {}", dest.display()),
                Err(e) => self.status_message = e.to_string(),
            }
            let _ = std::fs::remove_file(tmp);
        }
    }

    fn cycle_format(&mut self) {
        let names = crate::convert::supported_format_names();
        if let Some(i) = names
            .iter()
            .position(|n| *n == self.convert_format.as_str())
        {
            self.convert_format = names[(i + 1) % names.len()].to_string();
        } else {
            self.convert_format = names[0].to_string();
        }
    }

    fn run_batch_convert(&mut self) {
        let Some(fmt) = parse_format(&self.convert_format) else {
            self.status_message = "Unknown format".into();
            return;
        };
        let _ = std::fs::create_dir_all(&self.convert_output_dir);
        let ids: Vec<Uuid> = if self.convert_selected.is_empty() {
            self.filtered_images().iter().map(|r| r.id).collect()
        } else {
            self.convert_selected.iter().copied().collect()
        };
        let options = ConvertOptions {
            format: fmt,
            jpeg_quality: self.convert_quality,
        };
        let report = batch_convert(&self.library, &ids, &self.convert_output_dir, &options);
        self.status_message = format!(
            "Converted {} files ({} errors)",
            report.converted.len(),
            report.errors.len()
        );
    }

    fn add_to_named_collection(&mut self, name: &str) {
        let existing = self.collections.iter().find(|c| c.name == name).cloned();
        let collection = if let Some(c) = existing {
            c
        } else {
            match self.library.store.create_collection(name) {
                Ok(c) => c,
                Err(e) => {
                    self.status_message = e.to_string();
                    return;
                }
            }
        };
        if let Some(id) = self.selected_id() {
            let _ = self.library.store.add_to_collection(collection.id, id);
        }
        self.reload_catalog();
        self.status_message = format!("Added to collection {}", collection.name);
    }

    fn open_viewer(&mut self) {
        self.mode = AppMode::Viewer;
        self.editor = None;
        self.viewer_render_path = None;
        self.viewer_protocol = None;
        self.viewer_zoom = 1.0;
        self.viewer_tag = self.viewer_tag.wrapping_add(1);
    }

    fn export_original(&mut self) {
        let Some(record) = self.selected_record() else {
            return;
        };
        let _ = std::fs::create_dir_all(&self.convert_output_dir);
        let dest = unique_output_path(&self.convert_output_dir.join(&record.original_filename));
        match self.library.export_copy(record.id, &dest) {
            Ok(()) => {
                self.status_message = format!("Exported original to {}", dest.display());
            }
            Err(e) => self.status_message = e.to_string(),
        }
    }

    fn apply_resize_from_zoom(&mut self) {
        let zoom = self.viewer_zoom;
        let Some((w, h)) = self.editor.as_ref().map(|ed| ed.current().dimensions()) else {
            return;
        };
        self.apply_edit(EditOp::Resize {
            width: ((w as f32) * zoom).max(1.0) as u32,
            height: ((h as f32) * zoom).max(1.0) as u32,
        });
    }

    pub fn enqueue_import(&mut self, path: PathBuf) {
        if path.is_dir() {
            for entry in walkdir::WalkDir::new(&path)
                .into_iter()
                .filter_map(Result::ok)
            {
                if entry.path().is_file() {
                    self.import_queue.push_back(entry.path().to_path_buf());
                }
            }
        } else {
            self.import_queue.push_back(path);
        }
        self.status_message = format!("Import queued ({})", self.import_queue.len());
    }

    fn pump_import(&mut self) {
        let Some(path) = self.import_queue.pop_front() else {
            return;
        };
        match self.library.import_file(&path) {
            Ok(Some(_)) => self.import_stats.0 += 1,
            Ok(None) => self.import_stats.1 += 1,
            Err(crate::error::VaultError::Message(msg)) if msg.starts_with("duplicate:") => {
                self.import_stats.1 += 1;
            }
            Err(_) => self.import_stats.2 += 1,
        }
        self.reload_catalog();
        self.status_message = format!(
            "Import {} ok, {} skipped, {} failed, {} left",
            self.import_stats.0,
            self.import_stats.1,
            self.import_stats.2,
            self.import_queue.len()
        );
    }

    pub fn request_preview(&mut self, path: PathBuf, width: u16, height: u16, slot: RenderSlot) {
        let ready = match slot {
            RenderSlot::Viewer => {
                self.viewer_protocol.is_some() && self.preview_cells == Some((width, height))
            }
            RenderSlot::Library => {
                self.library_protocol.is_some() && self.library_cells == Some((width, height))
            }
        };
        if ready {
            return;
        }
        let tag = match slot {
            RenderSlot::Viewer => {
                self.preview_cells = Some((width, height));
                self.viewer_tag
            }
            RenderSlot::Library => {
                self.library_cells = Some((width, height));
                self.library_tag
            }
        };
        self.render.request(crate::render::RenderRequest {
            path,
            width,
            height,
            tag,
            slot,
        });
    }

    pub fn scaled_cells(&self, area_w: u16, area_h: u16) -> (u16, u16) {
        let w = ((area_w as f32) * self.viewer_zoom).round().max(1.0) as u16;
        let h = ((area_h as f32) * self.viewer_zoom).round().max(1.0) as u16;
        (w.min(area_w.max(1)), h.min(area_h.max(1)))
    }

    pub fn handle_mouse(&mut self, mouse: crossterm::event::MouseEvent) {
        use crossterm::event::{MouseButton, MouseEventKind};
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) if mouse.row <= 2 => {
                self.mode = match mouse.column {
                    0..=24 => AppMode::Library,
                    25..=49 => AppMode::Viewer,
                    _ => AppMode::Convert,
                };
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if self.mode == AppMode::Library {
                    if let Some((origin, _)) = self.list_hit {
                        if mouse.row > origin {
                            let index =
                                self.list_scroll + (mouse.row - origin).saturating_sub(1) as usize;
                            let len = self.filtered_images().len();
                            if index < len {
                                self.library_selection = index;
                                self.library_protocol = None;
                                self.library_cells = None;
                                self.library_tag = self.library_tag.wrapping_add(1);
                            }
                        }
                    }
                }
            }
            MouseEventKind::ScrollUp => {
                self.library_selection = self.library_selection.saturating_sub(1);
            }
            MouseEventKind::ScrollDown => {
                let max = self.filtered_images().len().saturating_sub(1);
                if self.library_selection < max {
                    self.library_selection += 1;
                }
            }
            _ => {}
        }
    }

    pub fn poll_background(&mut self) {
        self.pump_import();
        while let Ok(res) = self.render.results.try_recv() {
            match res {
                Ok(snap) if snap.slot == RenderSlot::Viewer && snap.tag == self.viewer_tag => {
                    self.viewer_protocol = Some(snap.protocol);
                }
                Ok(snap) if snap.slot == RenderSlot::Library && snap.tag == self.library_tag => {
                    self.library_protocol = Some(snap.protocol);
                }
                Ok(_) => {}
                Err(e) => self.status_message = e.to_string(),
            }
        }
    }
}

pub fn open_library(custom_root: Option<PathBuf>) -> anyhow::Result<(ImageLibrary, VaultPaths)> {
    let paths = match custom_root {
        Some(root) => VaultPaths::under(root),
        None => VaultPaths::default_locations()?,
    };
    let library = ImageLibrary::open(paths.clone())?;
    Ok((library, paths))
}
