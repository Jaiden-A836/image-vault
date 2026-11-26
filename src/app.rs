//! Application state, commands, and input handling.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::{DynamicImage, GenericImageView};
use ratatui::layout::Rect;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::Protocol;
use uuid::Uuid;

use crate::config::VaultPaths;
use crate::convert::{
    batch_convert, default_dest_name, export_edited, image_format_from_record, parse_format,
    supported_format_names, unique_output_path, validate_quality, ConvertOptions,
};
use crate::editor::ops::EditOp;
use crate::editor::EditDocument;
use crate::library::import::is_image_path;
use crate::library::models::Collection;
use crate::library::{
    delete_library_file, rename_library_file, ImageFilter, ImageLibrary, ImageRecord,
};
use crate::render::{Overlay, PixelRect, RenderRequest, RenderService, RenderSlot, Source, View};
use crate::ui::hit::{Hit, HitMap};

/// Highest zoom, as a multiple of fit-to-window.
pub const MAX_ZOOM: f32 = 16.0;

/// Two presses on the same item this close together open it.
const DOUBLE_CLICK: Duration = Duration::from_millis(450);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Library = 0,
    Viewer = 1,
    Convert = 2,
}

impl AppMode {
    pub const ALL: [AppMode; 3] = [AppMode::Library, AppMode::Viewer, AppMode::Convert];

    pub fn title(self) -> &'static str {
        match self {
            AppMode::Library => "Library",
            AppMode::Viewer => "Viewer",
            AppMode::Convert => "Convert",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewerTool {
    Navigate,
    Crop,
    Erase,
}

/// How the library lists its images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryLayout {
    Grid,
    List,
}

/// Everything a button, menu entry, or shortcut can do.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Quit,
    SetMode(AppMode),
    // Library
    Import,
    Search,
    ClearSearch,
    ToggleFavoritesFilter,
    ToggleLayout,
    ToggleFavorite,
    ToggleSelect,
    SelectAll,
    ClearSelection,
    ExportOriginal,
    Rename,
    AddToCollection,
    Delete,
    OpenViewer,
    // Viewer
    PreviousImage,
    NextImage,
    Rotate,
    FlipHorizontal,
    FlipVertical,
    ToolNavigate,
    ToolCrop,
    ToolErase,
    ApplyRegion,
    Undo,
    Redo,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Resize,
    SaveCopy,
    // Convert
    NextFormat,
    QualityDown,
    QualityUp,
    SetOutputDir,
    RunConvert,
    // Dialogs
    ConfirmYes,
    ConfirmNo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Search,
    ImportPath,
    Rename,
    SetOutputDir,
    CollectionName,
    Resize,
}

impl InputMode {
    pub fn label(self) -> &'static str {
        match self {
            InputMode::Normal => "",
            InputMode::Search => "Search",
            InputMode::ImportPath => "Import path or folder",
            InputMode::Rename => "Rename to",
            InputMode::SetOutputDir => "Output folder",
            InputMode::CollectionName => "Add to collection",
            InputMode::Resize => "Resize (50%, 800, or 800x600)",
        }
    }
}

/// A question that needs a yes before anything is lost.
#[derive(Debug, Clone, PartialEq)]
pub enum Confirm {
    Delete { ids: Vec<Uuid>, label: String },
}

/// A pointer drag in progress.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drag {
    /// Pan a zoomed picture. Holds the last pointer cell.
    Pan { column: u16, row: u16 },
    /// Mark a region. Holds the corner where the press started, in picture pixels.
    Region { anchor: (u32, u32) },
    /// Set the JPEG quality.
    Quality,
}

pub struct AppState {
    pub mode: AppMode,
    pub library: ImageLibrary,
    pub images: Vec<ImageRecord>,
    /// Indexes into `images` that pass the filter, in display order.
    pub visible: Vec<usize>,
    pub collections: Vec<Collection>,
    pub filter: ImageFilter,
    pub layout: LibraryLayout,
    pub library_selection: usize,
    pub selected: HashSet<Uuid>,
    pub convert_format: String,
    pub convert_quality: u8,
    pub convert_output_dir: PathBuf,
    pub status_message: String,
    pub should_quit: bool,
    pub input_buffer: String,
    pub input_mode: InputMode,
    pub confirm: Option<Confirm>,
    pub render: RenderService,
    pub hits: HitMap,
    pub protocol_label: &'static str,
    // Library
    pub grid_columns: usize,
    pub grid_rows: usize,
    pub scroll_row: usize,
    pub list_scroll: usize,
    pub list_rows: usize,
    last_click: Option<(Instant, usize)>,
    // Viewer
    pub editor: Option<EditDocument>,
    pub viewer_image: Option<Arc<DynamicImage>>,
    pub viewer_rev: u64,
    pub viewer_zoom: f32,
    pub viewer_center: (f32, f32),
    pub viewer_tool: ViewerTool,
    pub region: Option<PixelRect>,
    /// Where the picture was last drawn, and which part of it that was, for pointer mapping.
    pub viewer_fit: Rect,
    pub viewer_visible: Option<PixelRect>,
    pub drag: Option<Drag>,
    /// The last picture drawn in the viewer and the part of the document it shows.
    pub viewer_last: Option<(Arc<Protocol>, Option<PixelRect>)>,
    pub preview_last: Option<Arc<Protocol>>,
    // Background work
    pending: HashSet<(String, u16, u16)>,
    viewer_jobs: usize,
    failed: HashSet<(String, u16, u16)>,
    pub import_queue: VecDeque<PathBuf>,
    pub import_stats: (usize, usize, usize),
    pub last_report: Option<String>,
    /// Entries of the output-folder listing shown by the convert screen.
    pub thumb_failures: HashMap<String, String>,
}

impl AppState {
    pub fn new(library: ImageLibrary, picker: Picker) -> Self {
        let protocol_label = crate::graphics::label(picker.protocol_type());
        let render = RenderService::new(picker);
        let convert_output_dir = directories::UserDirs::new()
            .map(|u| u.home_dir().join("Downloads/image-vault-export"))
            .unwrap_or_else(|| PathBuf::from("."));
        let mut app = Self {
            mode: AppMode::Library,
            library,
            images: Vec::new(),
            visible: Vec::new(),
            collections: Vec::new(),
            filter: ImageFilter::default(),
            layout: LibraryLayout::Grid,
            library_selection: 0,
            selected: HashSet::new(),
            convert_format: "png".into(),
            convert_quality: 90,
            convert_output_dir,
            status_message: String::new(),
            should_quit: false,
            input_buffer: String::new(),
            input_mode: InputMode::Normal,
            confirm: None,
            render,
            hits: HitMap::default(),
            protocol_label,
            grid_columns: 1,
            grid_rows: 1,
            scroll_row: 0,
            list_scroll: 0,
            list_rows: 1,
            last_click: None,
            editor: None,
            viewer_image: None,
            viewer_rev: 1,
            viewer_zoom: 1.0,
            viewer_center: (0.5, 0.5),
            viewer_tool: ViewerTool::Navigate,
            region: None,
            viewer_fit: Rect::default(),
            viewer_visible: None,
            drag: None,
            viewer_last: None,
            preview_last: None,
            pending: HashSet::new(),
            viewer_jobs: 0,
            failed: HashSet::new(),
            import_queue: VecDeque::new(),
            import_stats: (0, 0, 0),
            last_report: None,
            thumb_failures: HashMap::new(),
        };
        app.reload_catalog();
        app
    }

    // ---- catalog ------------------------------------------------------------------------

    pub fn reload_catalog(&mut self) {
        self.images = self.library.store.list_images().unwrap_or_default();
        self.collections = self.library.store.list_collections().unwrap_or_default();
        let known: HashSet<Uuid> = self.images.iter().map(|image| image.id).collect();
        self.selected.retain(|id| known.contains(id));
        self.refresh_visible();
    }

    /// Recompute which images pass the filter. Call after the images or the filter change.
    pub fn refresh_visible(&mut self) {
        let in_collection: Option<HashSet<Uuid>> = self.filter.collection_id.map(|id| {
            self.library
                .store
                .images_in_collection(id)
                .unwrap_or_default()
                .into_iter()
                .collect()
        });
        self.visible = self
            .images
            .iter()
            .enumerate()
            .filter(|(_, image)| self.filter.matches(image))
            .filter(|(_, image)| {
                in_collection
                    .as_ref()
                    .is_none_or(|set| set.contains(&image.id))
            })
            .map(|(index, _)| index)
            .collect();
        if self.library_selection >= self.visible.len() {
            self.library_selection = self.visible.len().saturating_sub(1);
        }
    }

    pub fn filtered_images(&self) -> Vec<&ImageRecord> {
        self.visible
            .iter()
            .map(|&index| &self.images[index])
            .collect()
    }

    pub fn visible_len(&self) -> usize {
        self.visible.len()
    }

    pub fn record_at(&self, index: usize) -> Option<&ImageRecord> {
        self.visible.get(index).map(|&i| &self.images[i])
    }

    pub fn selected_record(&self) -> Option<ImageRecord> {
        self.record_at(self.library_selection).cloned()
    }

    pub fn selected_id(&self) -> Option<Uuid> {
        self.record_at(self.library_selection).map(|r| r.id)
    }

    pub fn image_path(&self, record: &ImageRecord) -> PathBuf {
        self.library.absolute_path(&record.relative_path)
    }

    /// The images a library command acts on: the checked ones, or else the highlighted one.
    pub fn targets(&self) -> Vec<ImageRecord> {
        if self.selected.is_empty() {
            return self.selected_record().into_iter().collect();
        }
        self.images
            .iter()
            .filter(|image| self.selected.contains(&image.id))
            .cloned()
            .collect()
    }

    pub fn set_filter_collection(&mut self, id: Option<Uuid>) {
        self.filter.collection_id = if self.filter.collection_id == id {
            None
        } else {
            id
        };
        self.library_selection = 0;
        self.scroll_row = 0;
        self.list_scroll = 0;
        self.refresh_visible();
    }

    fn select_index(&mut self, index: usize) {
        let len = self.visible_len();
        if len == 0 {
            return;
        }
        self.library_selection = index.min(len - 1);
        self.keep_selection_visible();
    }

    /// Scroll the grid or list so the highlighted image shows.
    pub fn keep_selection_visible(&mut self) {
        let columns = self.grid_columns.max(1);
        let row = self.library_selection / columns;
        if row < self.scroll_row {
            self.scroll_row = row;
        } else if row >= self.scroll_row + self.grid_rows.max(1) {
            self.scroll_row = row + 1 - self.grid_rows.max(1);
        }
        let rows = self.list_rows.max(1);
        if self.library_selection < self.list_scroll {
            self.list_scroll = self.library_selection;
        } else if self.library_selection >= self.list_scroll + rows {
            self.list_scroll = self.library_selection + 1 - rows;
        }
    }

    // ---- pictures -----------------------------------------------------------------------

    /// A prepared picture if it is ready. Otherwise asks a worker for it, once.
    pub fn picture(
        &mut self,
        key: String,
        source: impl FnOnce() -> Source,
        view: View,
        cells: (u16, u16),
        slot: RenderSlot,
    ) -> Option<Arc<Protocol>> {
        if cells.0 == 0 || cells.1 == 0 {
            return None;
        }
        if let Some(found) = self.render.cache.peek(slot, &key, cells) {
            return Some(found);
        }
        let marker = (key.clone(), cells.0, cells.1);
        if self.failed.contains(&marker) || self.pending.contains(&marker) {
            return None;
        }
        // While dragging, keys change every frame. One viewer job at a time keeps the workers
        // on the latest picture instead of a queue of stale ones.
        if slot == RenderSlot::Viewer && self.viewer_jobs > 0 {
            return None;
        }
        if slot == RenderSlot::Viewer {
            self.viewer_jobs += 1;
        }
        self.pending.insert(marker);
        self.render.request(RenderRequest {
            key,
            source: source(),
            view,
            cells,
            tag: self.viewer_rev,
            slot,
        });
        None
    }

    pub fn poll_background(&mut self) {
        self.pump_import();
        while let Ok(outcome) = self.render.results.try_recv() {
            match outcome {
                Ok(snapshot) => {
                    if snapshot.slot == RenderSlot::Viewer {
                        self.viewer_jobs = self.viewer_jobs.saturating_sub(1);
                    }
                    self.pending
                        .remove(&(snapshot.key, snapshot.cells.0, snapshot.cells.1));
                }
                Err(failure) => {
                    if failure.slot == RenderSlot::Viewer {
                        self.viewer_jobs = self.viewer_jobs.saturating_sub(1);
                    }
                    let marker = (failure.key.clone(), failure.cells.0, failure.cells.1);
                    self.pending.remove(&marker);
                    self.failed.insert(marker);
                    self.thumb_failures
                        .insert(failure.key, failure.message.clone());
                    if failure.slot != RenderSlot::Thumb {
                        self.status_message = failure.message;
                    }
                }
            }
        }
    }

    // ---- viewer -------------------------------------------------------------------------

    pub fn document_size(&self) -> Option<(u32, u32)> {
        self.editor.as_ref().map(|ed| ed.current().dimensions())
    }

    /// The part of the picture the zoom and pan show. `None` while the whole picture fits.
    pub fn visible_source(&self) -> Option<PixelRect> {
        let (width, height) = self.document_size()?;
        visible_rect(width, height, self.viewer_zoom, self.viewer_center)
    }

    /// Load the highlighted image into the editor if it is not loaded yet.
    pub fn ensure_viewer_loaded(&mut self) {
        if self.editor.is_some() {
            return;
        }
        let Some(record) = self.selected_record() else {
            return;
        };
        let path = self.image_path(&record);
        match EditDocument::open(&path) {
            Ok(document) => {
                self.editor = Some(document);
                self.refresh_document();
            }
            Err(err) => self.status_message = format!("Open failed: {err}"),
        }
    }

    /// The edited picture changed: new revision, reset the view.
    fn refresh_document(&mut self) {
        self.viewer_rev = self.viewer_rev.wrapping_add(1);
        self.viewer_image = self
            .editor
            .as_ref()
            .map(|ed| Arc::new(ed.display_image().clone()));
        self.viewer_last = None;
        self.region = None;
        self.drag = None;
        self.viewer_zoom = 1.0;
        self.viewer_center = (0.5, 0.5);
    }

    fn close_document(&mut self) {
        self.editor = None;
        self.viewer_image = None;
        self.viewer_last = None;
        self.viewer_rev = self.viewer_rev.wrapping_add(1);
        self.region = None;
        self.drag = None;
        self.viewer_tool = ViewerTool::Navigate;
        self.viewer_zoom = 1.0;
        self.viewer_center = (0.5, 0.5);
    }

    fn move_selection(&mut self, delta: i32) {
        let len = self.visible_len();
        if len == 0 {
            return;
        }
        let next = (self.library_selection as i32 + delta).clamp(0, len as i32 - 1) as usize;
        if next != self.library_selection {
            self.library_selection = next;
            self.keep_selection_visible();
            self.close_document();
        }
    }

    pub fn set_zoom(&mut self, zoom: f32, focus: Option<(f32, f32)>) {
        let Some((width, height)) = self.document_size() else {
            return;
        };
        let zoom = zoom.clamp(1.0, MAX_ZOOM);
        if (zoom - self.viewer_zoom).abs() < f32::EPSILON {
            return;
        }
        let before = self.visible_source().unwrap_or(PixelRect {
            x: 0,
            y: 0,
            width,
            height,
        });
        // Keep the picture point under the pointer where it is.
        let (relative_x, relative_y) = focus.unwrap_or((0.5, 0.5));
        let point_x = before.x as f32 + relative_x * before.width as f32;
        let point_y = before.y as f32 + relative_y * before.height as f32;
        self.viewer_zoom = zoom;
        let new_width = width as f32 / zoom;
        let new_height = height as f32 / zoom;
        let left = point_x - relative_x * new_width;
        let top = point_y - relative_y * new_height;
        self.viewer_center = (
            ((left + new_width / 2.0) / width as f32).clamp(0.0, 1.0),
            ((top + new_height / 2.0) / height as f32).clamp(0.0, 1.0),
        );
    }

    pub fn pan_pixels(&mut self, dx: f32, dy: f32) {
        let Some((width, height)) = self.document_size() else {
            return;
        };
        self.viewer_center = (
            (self.viewer_center.0 + dx / width as f32).clamp(0.0, 1.0),
            (self.viewer_center.1 + dy / height as f32).clamp(0.0, 1.0),
        );
    }

    /// The picture pixel under a screen cell, if the cell is on the drawn picture.
    pub fn pixel_at(&self, column: u16, row: u16) -> Option<(u32, u32)> {
        let fit = self.viewer_fit;
        if fit.is_empty() {
            return None;
        }
        let (width, height) = self.document_size()?;
        let visible = self.viewer_visible.unwrap_or(PixelRect {
            x: 0,
            y: 0,
            width,
            height,
        });
        let relative_x = (column as f32 + 0.5 - fit.x as f32) / fit.width as f32;
        let relative_y = (row as f32 + 0.5 - fit.y as f32) / fit.height as f32;
        let x = visible.x as f32 + relative_x.clamp(0.0, 1.0) * visible.width as f32;
        let y = visible.y as f32 + relative_y.clamp(0.0, 1.0) * visible.height as f32;
        Some((
            (x as u32).min(width.saturating_sub(1)),
            (y as u32).min(height.saturating_sub(1)),
        ))
    }

    fn default_region(&self) -> Option<PixelRect> {
        let (width, height) = self.document_size()?;
        let visible = self.visible_source().unwrap_or(PixelRect {
            x: 0,
            y: 0,
            width,
            height,
        });
        Some(PixelRect {
            x: visible.x + visible.width / 4,
            y: visible.y + visible.height / 4,
            width: (visible.width / 2).max(1),
            height: (visible.height / 2).max(1),
        })
    }

    pub fn overlay(&self) -> Option<Overlay> {
        if self.viewer_tool == ViewerTool::Navigate {
            return None;
        }
        self.region.map(|rect| Overlay {
            rect,
            erase: self.viewer_tool == ViewerTool::Erase,
        })
    }

    fn set_tool(&mut self, tool: ViewerTool) {
        self.viewer_tool = tool;
        self.region = match tool {
            ViewerTool::Navigate => None,
            _ => self.region.or_else(|| self.default_region()),
        };
    }

    fn apply_edit(&mut self, op: EditOp) {
        let result = match self.editor.as_mut() {
            Some(editor) => editor.apply(op),
            None => return,
        };
        match result {
            Ok(()) => {
                self.refresh_document();
                self.status_message = "Edit applied. Undo with u.".into();
            }
            Err(err) => self.status_message = err.to_string(),
        }
    }

    fn apply_region(&mut self) {
        let Some(region) = self.region else {
            return;
        };
        let op = match self.viewer_tool {
            ViewerTool::Navigate => return,
            ViewerTool::Crop => EditOp::Crop {
                x: region.x,
                y: region.y,
                width: region.width.max(1),
                height: region.height.max(1),
            },
            ViewerTool::Erase => EditOp::EraseRect {
                x: region.x,
                y: region.y,
                width: region.width.max(1),
                height: region.height.max(1),
            },
        };
        self.viewer_tool = ViewerTool::Navigate;
        self.apply_edit(op);
    }

    fn adjust_region(&mut self, dx: i32, dy: i32, shift: bool) {
        let Some((limit_w, limit_h)) = self.document_size() else {
            return;
        };
        let Some(region) = self.region.as_mut() else {
            return;
        };
        let step = (limit_w.max(limit_h) / 64).max(1) as i32;
        if shift {
            region.x = (region.x as i32 + dx * step).clamp(0, limit_w as i32 - 1) as u32;
            region.y = (region.y as i32 + dy * step).clamp(0, limit_h as i32 - 1) as u32;
        } else {
            region.width = (region.width as i32 + dx * step).max(1) as u32;
            region.height = (region.height as i32 + dy * step).max(1) as u32;
        }
        region.width = region.width.min(limit_w - region.x.min(limit_w - 1));
        region.height = region.height.min(limit_h - region.y.min(limit_h - 1));
    }

    fn undo(&mut self) {
        if let Some(editor) = self.editor.as_mut() {
            editor.undo();
            self.refresh_document();
        }
    }

    fn redo(&mut self) {
        if let Some(editor) = self.editor.as_mut() {
            editor.redo();
            self.refresh_document();
        }
    }

    fn save_edited(&mut self) {
        let Some(record) = self.selected_record() else {
            return;
        };
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let format = image_format_from_record(&record.format);
        let name = default_dest_name(&record.original_filename, format);
        let dest = unique_output_path(&self.convert_output_dir.join(name));
        if let Err(err) = std::fs::create_dir_all(&self.convert_output_dir) {
            self.status_message = err.to_string();
            return;
        }
        let temp = std::env::temp_dir().join(format!("image-vault-edit-{}.png", record.id));
        if let Err(err) = editor.save(&temp, image::ImageFormat::Png) {
            self.status_message = err.to_string();
            return;
        }
        let options = ConvertOptions {
            format,
            jpeg_quality: self.convert_quality,
        };
        self.status_message = match export_edited(&temp, &dest, &options) {
            Ok(()) => format!("Saved a copy to {}", dest.display()),
            Err(err) => err.to_string(),
        };
        let _ = std::fs::remove_file(temp);
    }

    // ---- commands -----------------------------------------------------------------------

    pub fn run(&mut self, command: Command) {
        match command {
            Command::Quit => self.should_quit = true,
            Command::SetMode(mode) => self.set_mode(mode),
            Command::Import => self.start_input(InputMode::ImportPath, ""),
            Command::Search => {
                let text = self.filter.query.clone();
                self.start_input(InputMode::Search, &text);
            }
            Command::ClearSearch => {
                self.filter.query.clear();
                self.refresh_visible();
            }
            Command::ToggleFavoritesFilter => {
                self.filter.favorites_only = !self.filter.favorites_only;
                self.library_selection = 0;
                self.scroll_row = 0;
                self.refresh_visible();
            }
            Command::ToggleLayout => {
                self.layout = match self.layout {
                    LibraryLayout::Grid => LibraryLayout::List,
                    LibraryLayout::List => LibraryLayout::Grid,
                };
                self.keep_selection_visible();
            }
            Command::ToggleFavorite => self.toggle_favorite(),
            Command::ToggleSelect => {
                if let Some(id) = self.selected_id() {
                    self.toggle_selected(id);
                }
            }
            Command::SelectAll => {
                self.selected = self.filtered_images().iter().map(|r| r.id).collect();
                self.status_message = format!("{} selected", self.selected.len());
            }
            Command::ClearSelection => self.selected.clear(),
            Command::ExportOriginal => self.export_originals(),
            Command::Rename => {
                if self.selected_record().is_some() {
                    self.start_input(InputMode::Rename, "");
                }
            }
            Command::AddToCollection => {
                if self.selected_record().is_some() {
                    self.start_input(InputMode::CollectionName, "");
                }
            }
            Command::Delete => self.ask_delete(),
            Command::OpenViewer => self.open_viewer(),
            Command::PreviousImage => self.move_selection(-1),
            Command::NextImage => self.move_selection(1),
            Command::Rotate => self.apply_edit(EditOp::Rotate90),
            Command::FlipHorizontal => self.apply_edit(EditOp::FlipHorizontal),
            Command::FlipVertical => self.apply_edit(EditOp::FlipVertical),
            Command::ToolNavigate => self.set_tool(ViewerTool::Navigate),
            Command::ToolCrop => {
                let tool = if self.viewer_tool == ViewerTool::Crop {
                    ViewerTool::Navigate
                } else {
                    ViewerTool::Crop
                };
                self.set_tool(tool);
            }
            Command::ToolErase => {
                let tool = if self.viewer_tool == ViewerTool::Erase {
                    ViewerTool::Navigate
                } else {
                    ViewerTool::Erase
                };
                self.set_tool(tool);
            }
            Command::ApplyRegion => self.apply_region(),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::ZoomIn => self.set_zoom(self.viewer_zoom * 1.5, None),
            Command::ZoomOut => self.set_zoom(self.viewer_zoom / 1.5, None),
            Command::ZoomFit => {
                self.viewer_zoom = 1.0;
                self.viewer_center = (0.5, 0.5);
            }
            Command::Resize => {
                if self.editor.is_some() {
                    self.start_input(InputMode::Resize, "");
                }
            }
            Command::SaveCopy => self.save_edited(),
            Command::NextFormat => self.cycle_format(),
            Command::QualityDown => {
                self.convert_quality = validate_quality(self.convert_quality.saturating_sub(5));
            }
            Command::QualityUp => {
                self.convert_quality = validate_quality(self.convert_quality.saturating_add(5));
            }
            Command::SetOutputDir => {
                let text = self.convert_output_dir.display().to_string();
                self.start_input(InputMode::SetOutputDir, &text);
            }
            Command::RunConvert => self.run_batch_convert(),
            Command::ConfirmYes => self.confirm_yes(),
            Command::ConfirmNo => self.confirm = None,
        }
    }

    fn set_mode(&mut self, mode: AppMode) {
        if self.mode != mode {
            self.status_message.clear();
        }
        self.mode = mode;
        if mode == AppMode::Viewer {
            self.ensure_viewer_loaded();
        }
    }

    fn open_viewer(&mut self) {
        if self.selected_record().is_none() {
            return;
        }
        self.close_document();
        self.set_mode(AppMode::Viewer);
    }

    fn start_input(&mut self, mode: InputMode, text: &str) {
        self.input_mode = mode;
        self.input_buffer = text.to_string();
    }

    fn toggle_selected(&mut self, id: Uuid) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        }
    }

    fn toggle_favorite(&mut self) {
        let targets = self.targets();
        if targets.is_empty() {
            return;
        }
        let make = !targets.iter().all(|record| record.favorite);
        for record in &targets {
            let _ = self.library.store.set_favorite(record.id, make);
        }
        self.reload_catalog();
        self.status_message = if make {
            format!("Marked {} as favorite", targets.len())
        } else {
            format!("Removed {} from favorites", targets.len())
        };
    }

    fn ask_delete(&mut self) {
        let targets = self.targets();
        if targets.is_empty() {
            return;
        }
        let label = if targets.len() == 1 {
            format!("\"{}\"", targets[0].original_filename)
        } else {
            format!("{} images", targets.len())
        };
        self.confirm = Some(Confirm::Delete {
            ids: targets.iter().map(|record| record.id).collect(),
            label,
        });
    }

    fn confirm_yes(&mut self) {
        let Some(Confirm::Delete { ids, .. }) = self.confirm.take() else {
            return;
        };
        let mut removed = 0;
        for id in ids {
            let Some(record) = self.images.iter().find(|image| image.id == id).cloned() else {
                continue;
            };
            let _ = delete_library_file(&self.library.paths, &record.relative_path);
            if self.library.store.delete_image(id).is_ok() {
                removed += 1;
            }
            self.selected.remove(&id);
        }
        self.close_document();
        self.reload_catalog();
        self.status_message = format!("Deleted {removed} image(s) from the library");
    }

    fn export_originals(&mut self) {
        let targets = self.targets();
        if targets.is_empty() {
            return;
        }
        if let Err(err) = std::fs::create_dir_all(&self.convert_output_dir) {
            self.status_message = err.to_string();
            return;
        }
        let mut done = 0;
        let mut last = None;
        for record in &targets {
            let dest = unique_output_path(&self.convert_output_dir.join(&record.original_filename));
            match self.library.export_copy(record.id, &dest) {
                Ok(()) => {
                    done += 1;
                    last = Some(dest);
                }
                Err(err) => {
                    self.status_message = err.to_string();
                    return;
                }
            }
        }
        self.status_message = match (done, last) {
            (1, Some(dest)) => format!("Exported the original to {}", dest.display()),
            _ => format!(
                "Exported {done} originals to {}",
                self.convert_output_dir.display()
            ),
        };
    }

    fn cycle_format(&mut self) {
        let names = supported_format_names();
        let next = names
            .iter()
            .position(|name| *name == self.convert_format.as_str())
            .map_or(0, |index| (index + 1) % names.len());
        self.convert_format = names[next].to_string();
    }

    /// The images the convert screen will write: the checked ones, or else all shown.
    pub fn convert_targets(&self) -> Vec<ImageRecord> {
        if self.selected.is_empty() {
            self.filtered_images().into_iter().cloned().collect()
        } else {
            self.images
                .iter()
                .filter(|image| self.selected.contains(&image.id))
                .cloned()
                .collect()
        }
    }

    fn run_batch_convert(&mut self) {
        let Some(format) = parse_format(&self.convert_format) else {
            self.status_message = "Unknown format".into();
            return;
        };
        if let Err(err) = std::fs::create_dir_all(&self.convert_output_dir) {
            self.status_message = err.to_string();
            return;
        }
        let ids: Vec<Uuid> = self.convert_targets().iter().map(|r| r.id).collect();
        if ids.is_empty() {
            self.status_message = "Nothing to convert".into();
            return;
        }
        let options = ConvertOptions {
            format,
            jpeg_quality: self.convert_quality,
        };
        let report = batch_convert(&self.library, &ids, &self.convert_output_dir, &options);
        let summary = format!(
            "Converted {} file(s) to {} ({} errors)",
            report.converted.len(),
            self.convert_format,
            report.errors.len()
        );
        self.status_message = summary.clone();
        self.last_report = Some(summary);
    }

    fn add_to_named_collection(&mut self, name: &str) {
        let existing = self.collections.iter().find(|c| c.name == name).cloned();
        let collection = match existing {
            Some(collection) => collection,
            None => match self.library.store.create_collection(name) {
                Ok(collection) => collection,
                Err(err) => {
                    self.status_message = err.to_string();
                    return;
                }
            },
        };
        let targets = self.targets();
        for record in &targets {
            let _ = self
                .library
                .store
                .add_to_collection(collection.id, record.id);
        }
        self.reload_catalog();
        self.status_message = format!(
            "Added {} image(s) to collection {}",
            targets.len(),
            collection.name
        );
    }

    // ---- import -------------------------------------------------------------------------

    pub fn enqueue_import(&mut self, path: PathBuf) {
        if path.is_dir() {
            for entry in walkdir::WalkDir::new(&path)
                .into_iter()
                .filter_map(Result::ok)
            {
                if entry.path().is_file() && is_image_path(entry.path()) {
                    self.import_queue.push_back(entry.path().to_path_buf());
                }
            }
        } else if path.exists() {
            self.import_queue.push_back(path);
        } else {
            self.status_message = format!("No such file or folder: {}", path.display());
            return;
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
        if self.import_queue.is_empty() {
            self.import_stats = (0, 0, 0);
        }
    }

    // ---- keyboard -----------------------------------------------------------------------

    pub fn handle_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::{KeyCode, KeyEventKind, KeyModifiers};
        if key.kind != KeyEventKind::Press {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }
        if self.confirm.is_some() {
            match key.code {
                KeyCode::Char('y') | KeyCode::Enter => self.run(Command::ConfirmYes),
                KeyCode::Char('n') | KeyCode::Esc | KeyCode::Char('q') => {
                    self.run(Command::ConfirmNo)
                }
                _ => {}
            }
            return;
        }
        if self.input_mode != InputMode::Normal {
            self.handle_input_key(key);
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Tab => self.cycle_mode(1),
            KeyCode::BackTab => self.cycle_mode(-1),
            KeyCode::Char('1') => self.run(Command::SetMode(AppMode::Library)),
            KeyCode::Char('2') => self.run(Command::SetMode(AppMode::Viewer)),
            KeyCode::Char('3') => self.run(Command::SetMode(AppMode::Convert)),
            _ => match self.mode {
                AppMode::Library => self.library_key(key),
                AppMode::Viewer => self.viewer_key(key),
                AppMode::Convert => self.convert_key(key),
            },
        }
    }

    fn cycle_mode(&mut self, delta: i8) {
        let next = (self.mode as i8 + delta).rem_euclid(3) as usize;
        self.run(Command::SetMode(AppMode::ALL[next]));
    }

    fn library_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::{KeyCode, KeyModifiers};
        let columns = self.grid_columns.max(1);
        let page = self.grid_rows.max(1) * columns;
        let grid = self.layout == LibraryLayout::Grid;
        match key.code {
            KeyCode::Left | KeyCode::Char('h') if grid => {
                self.select_index(self.library_selection.saturating_sub(1))
            }
            KeyCode::Right | KeyCode::Char('l') if grid => {
                self.select_index(self.library_selection + 1)
            }
            KeyCode::Up | KeyCode::Char('k') => {
                let step = if grid { columns } else { 1 };
                self.select_index(self.library_selection.saturating_sub(step));
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let step = if grid { columns } else { 1 };
                self.select_index(self.library_selection + step);
            }
            KeyCode::PageUp => self.select_index(self.library_selection.saturating_sub(page)),
            KeyCode::PageDown => self.select_index(self.library_selection + page),
            KeyCode::Home => self.select_index(0),
            KeyCode::End => self.select_index(usize::MAX),
            KeyCode::Char('/') => self.run(Command::Search),
            KeyCode::Char('f') => self.run(Command::ToggleFavoritesFilter),
            KeyCode::Char('i') => self.run(Command::Import),
            KeyCode::Char('x') | KeyCode::Char(' ') => self.run(Command::ToggleSelect),
            KeyCode::Char('a') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.run(Command::SelectAll)
            }
            KeyCode::Char('A') => self.run(Command::SelectAll),
            KeyCode::Esc => {
                if !self.selected.is_empty() {
                    self.run(Command::ClearSelection);
                } else if !self.filter.query.is_empty() {
                    self.run(Command::ClearSearch);
                } else if self.filter.collection_id.is_some() {
                    self.filter.collection_id = None;
                    self.refresh_visible();
                }
            }
            KeyCode::Char('v') => self.run(Command::ToggleLayout),
            KeyCode::Char('o') | KeyCode::Enter => self.run(Command::OpenViewer),
            KeyCode::Char('e') => self.run(Command::ExportOriginal),
            KeyCode::Char('F') => self.run(Command::ToggleFavorite),
            KeyCode::Char('N') | KeyCode::F(2) => self.run(Command::Rename),
            KeyCode::Char('C') => self.run(Command::AddToCollection),
            KeyCode::Delete | KeyCode::Backspace => self.run(Command::Delete),
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.run(Command::Delete)
            }
            _ => {}
        }
    }

    fn viewer_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::{KeyCode, KeyModifiers};
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let editing = self.viewer_tool != ViewerTool::Navigate;
        match key.code {
            KeyCode::Char('o') => self.run(Command::SetMode(AppMode::Library)),
            KeyCode::Esc => {
                if editing {
                    self.run(Command::ToolNavigate);
                } else {
                    self.run(Command::SetMode(AppMode::Library));
                }
            }
            KeyCode::Left if !editing && self.viewer_zoom <= 1.0 => {
                self.run(Command::PreviousImage)
            }
            KeyCode::Right if !editing && self.viewer_zoom <= 1.0 => self.run(Command::NextImage),
            KeyCode::Left if !editing => self.pan_by_fraction(-0.1, 0.0),
            KeyCode::Right if !editing => self.pan_by_fraction(0.1, 0.0),
            KeyCode::Up if !editing => self.pan_by_fraction(0.0, -0.1),
            KeyCode::Down if !editing => self.pan_by_fraction(0.0, 0.1),
            KeyCode::Char('n') => self.run(Command::NextImage),
            KeyCode::Char('p') => self.run(Command::PreviousImage),
            KeyCode::Char('z') | KeyCode::Char('+') | KeyCode::Char('=') => {
                self.run(Command::ZoomIn)
            }
            KeyCode::Char('x') | KeyCode::Char('-') => self.run(Command::ZoomOut),
            KeyCode::Char('0') | KeyCode::Char('f') => self.run(Command::ZoomFit),
            KeyCode::Char('a') => self.run(Command::Resize),
            KeyCode::Char('h') | KeyCode::Char('H') if editing => self.adjust_region(-1, 0, shift),
            KeyCode::Char('l') | KeyCode::Char('L') if editing => self.adjust_region(1, 0, shift),
            KeyCode::Char('j') | KeyCode::Char('J') if editing => self.adjust_region(0, 1, shift),
            KeyCode::Char('k') | KeyCode::Char('K') if editing => self.adjust_region(0, -1, shift),
            KeyCode::Char('r') => self.run(Command::Rotate),
            KeyCode::Char('H') => self.run(Command::FlipHorizontal),
            KeyCode::Char('V') => self.run(Command::FlipVertical),
            KeyCode::Char('u') => self.run(Command::Undo),
            KeyCode::Char('y') => self.run(Command::Redo),
            KeyCode::Char('c') => self.run(Command::ToolCrop),
            KeyCode::Char('e') => self.run(Command::ToolErase),
            KeyCode::Char('s') => self.run(Command::SaveCopy),
            KeyCode::Enter => self.run(Command::ApplyRegion),
            _ => {}
        }
    }

    fn pan_by_fraction(&mut self, dx: f32, dy: f32) {
        let Some(visible) = self.visible_source() else {
            return;
        };
        self.pan_pixels(dx * visible.width as f32, dy * visible.height as f32);
    }

    fn convert_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Char('o') | KeyCode::Esc => self.run(Command::SetMode(AppMode::Library)),
            KeyCode::Char('f') => self.run(Command::NextFormat),
            KeyCode::Char(']') | KeyCode::Right => self.run(Command::QualityUp),
            KeyCode::Char('[') | KeyCode::Left => self.run(Command::QualityDown),
            KeyCode::Char('d') => self.run(Command::SetOutputDir),
            KeyCode::Enter => self.run(Command::RunConvert),
            _ => {}
        }
    }

    fn handle_input_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::{KeyCode, KeyModifiers};
        match key.code {
            KeyCode::Esc => {
                self.input_mode = InputMode::Normal;
                self.input_buffer.clear();
            }
            KeyCode::Enter => self.submit_input(),
            KeyCode::Backspace => {
                self.input_buffer.pop();
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input_buffer.clear();
            }
            KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                let trimmed = self.input_buffer.trim_end().len();
                let cut = self.input_buffer[..trimmed]
                    .rfind(|c: char| c.is_whitespace() || c == '/')
                    .map_or(0, |i| i + 1);
                self.input_buffer.truncate(cut);
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input_buffer.push(c);
                if self.input_mode == InputMode::Search {
                    // Search as you type.
                    self.filter.query = self.input_buffer.trim().to_string();
                    self.library_selection = 0;
                    self.scroll_row = 0;
                    self.refresh_visible();
                }
            }
            _ => {}
        }
        if self.input_mode == InputMode::Search && key.code == KeyCode::Backspace {
            self.filter.query = self.input_buffer.trim().to_string();
            self.refresh_visible();
        }
    }

    pub fn handle_paste(&mut self, text: &str) {
        if self.input_mode != InputMode::Normal {
            self.input_buffer
                .push_str(text.trim_end_matches(['\n', '\r']));
            return;
        }
        let mut count = 0;
        for path in dropped_paths(text) {
            self.enqueue_import(path);
            count += 1;
        }
        if count == 0 {
            self.status_message = "Paste or drop image files or folders to import them".into();
        }
    }

    fn submit_input(&mut self) {
        let text = self.input_buffer.trim().to_string();
        match self.input_mode {
            InputMode::Search => {
                self.filter.query = text;
                self.library_selection = 0;
                self.scroll_row = 0;
                self.refresh_visible();
            }
            InputMode::ImportPath => {
                if !text.is_empty() {
                    for path in dropped_paths(&text) {
                        self.enqueue_import(path);
                    }
                }
            }
            InputMode::Rename => self.rename_selected(&text),
            InputMode::SetOutputDir => {
                if !text.is_empty() {
                    self.convert_output_dir = PathBuf::from(expand_home(&text));
                }
            }
            InputMode::CollectionName => {
                if !text.is_empty() {
                    self.add_to_named_collection(&text);
                }
            }
            InputMode::Resize => {
                if let Some(size) = self.document_size() {
                    match parse_resize(&text, size) {
                        Some((width, height)) => self.apply_edit(EditOp::Resize { width, height }),
                        None => self.status_message = "Use 50%, 800, or 800x600".into(),
                    }
                }
            }
            InputMode::Normal => {}
        }
        self.input_mode = InputMode::Normal;
        self.input_buffer.clear();
    }

    fn rename_selected(&mut self, new_name: &str) {
        let Some(record) = self.selected_record() else {
            return;
        };
        if new_name.is_empty() {
            return;
        }
        match rename_library_file(&self.library.paths, &record.relative_path, new_name) {
            Ok((_, relative)) => {
                let _ = self
                    .library
                    .store
                    .rename_file_metadata(record.id, &relative, new_name);
                self.close_document();
                self.reload_catalog();
                self.status_message = format!("Renamed to {new_name}");
            }
            Err(err) => self.status_message = err.to_string(),
        }
    }

    // ---- mouse --------------------------------------------------------------------------

    pub fn handle_mouse(&mut self, mouse: crossterm::event::MouseEvent) {
        use crossterm::event::{MouseButton, MouseEventKind};
        let (column, row) = (mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => self.press(column, row),
            MouseEventKind::Drag(MouseButton::Left) => self.drag_to(column, row),
            MouseEventKind::Up(MouseButton::Left) => self.release(),
            MouseEventKind::ScrollUp => self.wheel(column, row, -1),
            MouseEventKind::ScrollDown => self.wheel(column, row, 1),
            _ => {}
        }
    }

    fn hit_at(&self, column: u16, row: u16) -> Option<Hit> {
        self.hits.at(column, row).map(|(_, hit)| hit.clone())
    }

    fn press(&mut self, column: u16, row: u16) {
        // Clicking away from a prompt closes it.
        if self.input_mode != InputMode::Normal {
            self.input_mode = InputMode::Normal;
            self.input_buffer.clear();
        }
        let Some(hit) = self.hit_at(column, row) else {
            return;
        };
        // A dialog takes every press.
        if self.confirm.is_some() {
            if let Hit::Command(command @ (Command::ConfirmYes | Command::ConfirmNo)) = hit {
                self.run(command);
            }
            return;
        }
        match hit {
            Hit::Tab(mode) => self.run(Command::SetMode(mode)),
            Hit::Command(command) => self.run(command),
            Hit::Item(index) => {
                let again = self
                    .last_click
                    .is_some_and(|(at, last)| last == index && at.elapsed() < DOUBLE_CLICK);
                self.select_index(index);
                self.last_click = Some((Instant::now(), index));
                if again {
                    self.last_click = None;
                    self.run(Command::OpenViewer);
                }
            }
            Hit::Check(index) => {
                self.select_index(index);
                if let Some(id) = self.record_at(index).map(|r| r.id) {
                    self.toggle_selected(id);
                }
            }
            Hit::Collection(id) => self.set_filter_collection(id),
            Hit::Canvas => self.press_canvas(column, row),
            Hit::Quality => {
                self.drag = Some(Drag::Quality);
                self.set_quality_from(column);
            }
            Hit::Format(name) => self.convert_format = name,
            Hit::Library | Hit::Pick(_) => {}
        }
    }

    fn press_canvas(&mut self, column: u16, row: u16) {
        match self.viewer_tool {
            ViewerTool::Navigate => {
                if self.viewer_zoom > 1.0 {
                    self.drag = Some(Drag::Pan { column, row });
                }
            }
            ViewerTool::Crop | ViewerTool::Erase => {
                if let Some(anchor) = self.pixel_at(column, row) {
                    self.drag = Some(Drag::Region { anchor });
                    self.region = Some(PixelRect {
                        x: anchor.0,
                        y: anchor.1,
                        width: 1,
                        height: 1,
                    });
                }
            }
        }
    }

    fn drag_to(&mut self, column: u16, row: u16) {
        match self.drag {
            Some(Drag::Pan {
                column: last_column,
                row: last_row,
            }) => {
                let fit = self.viewer_fit;
                if let (Some(visible), false) = (self.visible_source(), fit.is_empty()) {
                    let per_column = visible.width as f32 / fit.width as f32;
                    let per_row = visible.height as f32 / fit.height as f32;
                    self.pan_pixels(
                        (last_column as f32 - column as f32) * per_column,
                        (last_row as f32 - row as f32) * per_row,
                    );
                }
                self.drag = Some(Drag::Pan { column, row });
            }
            Some(Drag::Region { anchor }) => {
                if let Some(point) = self.pixel_at(column, row) {
                    self.region = Some(PixelRect {
                        x: anchor.0.min(point.0),
                        y: anchor.1.min(point.1),
                        width: anchor.0.abs_diff(point.0) + 1,
                        height: anchor.1.abs_diff(point.1) + 1,
                    });
                }
            }
            Some(Drag::Quality) => self.set_quality_from(column),
            None => {}
        }
    }

    fn release(&mut self) {
        self.drag = None;
    }

    fn set_quality_from(&mut self, column: u16) {
        let Some(track) = self.hits.rect_of(&Hit::Quality) else {
            return;
        };
        let span = track.width.saturating_sub(1).max(1) as f32;
        let ratio = (column.saturating_sub(track.x)) as f32 / span;
        let quality = (1.0 + ratio.clamp(0.0, 1.0) * 99.0).round() as u8;
        self.convert_quality = validate_quality(quality);
    }

    fn wheel(&mut self, column: u16, row: u16, direction: i32) {
        if self.confirm.is_some() || self.input_mode != InputMode::Normal {
            return;
        }
        match self.mode {
            AppMode::Library => {
                if self.layout == LibraryLayout::Grid {
                    let columns = self.grid_columns.max(1);
                    let rows = self.visible_len().div_ceil(columns);
                    let max = rows.saturating_sub(self.grid_rows.max(1));
                    self.scroll_row =
                        (self.scroll_row as i32 + direction).clamp(0, max as i32) as usize;
                } else {
                    let max = self.visible_len().saturating_sub(self.list_rows.max(1));
                    self.list_scroll =
                        (self.list_scroll as i32 + direction * 3).clamp(0, max as i32) as usize;
                }
            }
            AppMode::Viewer => {
                if self.hit_at(column, row) == Some(Hit::Canvas) {
                    let fit = self.viewer_fit;
                    let focus = if fit.is_empty() {
                        None
                    } else {
                        Some((
                            ((column as f32 + 0.5 - fit.x as f32) / fit.width as f32)
                                .clamp(0.0, 1.0),
                            ((row as f32 + 0.5 - fit.y as f32) / fit.height as f32).clamp(0.0, 1.0),
                        ))
                    };
                    let factor = if direction < 0 { 1.25 } else { 0.8 };
                    self.set_zoom(self.viewer_zoom * factor, focus);
                } else if direction < 0 {
                    self.run(Command::PreviousImage);
                } else {
                    self.run(Command::NextImage);
                }
            }
            AppMode::Convert => {}
        }
    }
}

/// The region of a `width`×`height` picture shown at `zoom` (1.0 is the whole picture),
/// centered on a point given as fractions of the picture. `None` while everything fits.
pub fn visible_rect(width: u32, height: u32, zoom: f32, center: (f32, f32)) -> Option<PixelRect> {
    if zoom <= 1.001 || width == 0 || height == 0 {
        return None;
    }
    let shown_width = (width as f32 / zoom).max(1.0);
    let shown_height = (height as f32 / zoom).max(1.0);
    let x = (center.0 * width as f32 - shown_width / 2.0).clamp(0.0, width as f32 - shown_width);
    let y =
        (center.1 * height as f32 - shown_height / 2.0).clamp(0.0, height as f32 - shown_height);
    Some(PixelRect {
        x: x.round() as u32,
        y: y.round() as u32,
        width: shown_width.round().max(1.0) as u32,
        height: shown_height.round().max(1.0) as u32,
    })
}

/// New size for a resize request: `50%`, `800` (width, keeping the shape), or `800x600`.
pub fn parse_resize(text: &str, current: (u32, u32)) -> Option<(u32, u32)> {
    let text = text.trim().to_ascii_lowercase().replace('×', "x");
    if let Some(percent) = text.strip_suffix('%') {
        let percent: f64 = percent.trim().parse().ok()?;
        if percent <= 0.0 || percent > 1000.0 {
            return None;
        }
        let scale = percent / 100.0;
        return Some((
            ((current.0 as f64 * scale).round() as u32).max(1),
            ((current.1 as f64 * scale).round() as u32).max(1),
        ));
    }
    if let Some((width, height)) = text.split_once('x') {
        let width: u32 = width.trim().parse().ok()?;
        let height: u32 = height.trim().parse().ok()?;
        return (width > 0 && height > 0 && width <= 20_000 && height <= 20_000)
            .then_some((width, height));
    }
    let width: u32 = text.parse().ok()?;
    if width == 0 || width > 20_000 || current.0 == 0 {
        return None;
    }
    let height = ((current.1 as f64 * width as f64 / current.0 as f64).round() as u32).max(1);
    Some((width, height))
}

/// Paths in pasted or dropped text. Terminals paste a dropped file as its path, quoted or with
/// backslash escapes, sometimes as a `file://` URL, several per paste on separate lines.
pub fn dropped_paths(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let line = line
                .trim_matches(|c| c == '\'' || c == '"')
                .strip_prefix("file://")
                .unwrap_or_else(|| line.trim_matches(|c| c == '\'' || c == '"'));
            let mut cleaned = String::new();
            let mut escaped = false;
            for c in line.chars() {
                if escaped {
                    cleaned.push(c);
                    escaped = false;
                } else if c == '\\' && !cfg!(windows) {
                    escaped = true;
                } else {
                    cleaned.push(c);
                }
            }
            PathBuf::from(expand_home(&cleaned))
        })
        .collect()
}

fn expand_home(text: &str) -> String {
    if let Some(rest) = text.strip_prefix("~/") {
        if let Some(dirs) = directories::UserDirs::new() {
            return dirs.home_dir().join(rest).display().to_string();
        }
    }
    text.to_string()
}

pub fn open_library(custom_root: Option<PathBuf>) -> anyhow::Result<(ImageLibrary, VaultPaths)> {
    let paths = match custom_root {
        Some(root) => VaultPaths::under(root),
        None => VaultPaths::default_locations()?,
    };
    let library = ImageLibrary::open(paths.clone())?;
    Ok((library, paths))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_visible_rect_while_the_picture_fits() {
        assert_eq!(visible_rect(1000, 800, 1.0, (0.5, 0.5)), None);
    }

    #[test]
    fn zoom_shows_a_centered_part_and_stays_inside() {
        let rect = visible_rect(1000, 800, 2.0, (0.5, 0.5)).unwrap();
        assert_eq!(
            (rect.x, rect.y, rect.width, rect.height),
            (250, 200, 500, 400)
        );
        let corner = visible_rect(1000, 800, 4.0, (0.0, 1.0)).unwrap();
        assert_eq!((corner.x, corner.y), (0, 600));
    }

    #[test]
    fn parses_resize_requests() {
        assert_eq!(parse_resize("50%", (1000, 600)), Some((500, 300)));
        assert_eq!(parse_resize("800", (1600, 1200)), Some((800, 600)));
        assert_eq!(parse_resize("640x480", (1600, 1200)), Some((640, 480)));
        assert_eq!(parse_resize("640×480", (1600, 1200)), Some((640, 480)));
        assert_eq!(parse_resize("0", (10, 10)), None);
        assert_eq!(parse_resize("abc", (10, 10)), None);
        assert_eq!(parse_resize("-5%", (10, 10)), None);
    }

    #[test]
    fn reads_dropped_paths() {
        let paths = dropped_paths("'/tmp/my pic.png'\n/tmp/a\\ b.jpg\nfile:///tmp/c.gif\n\n");
        assert_eq!(
            paths,
            vec![
                PathBuf::from("/tmp/my pic.png"),
                PathBuf::from("/tmp/a b.jpg"),
                PathBuf::from("/tmp/c.gif"),
            ]
        );
    }
}
