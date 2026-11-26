//! Terminal image rendering abstraction.

pub mod cache;
pub mod service;

pub use cache::{Overlay, PixelRect, RenderSlot, Source, View};
pub use service::{RenderFailure, RenderRequest, RenderService, RenderSnapshot};
