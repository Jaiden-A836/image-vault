//! Terminal image rendering abstraction.

pub mod cache;
pub mod service;

pub use service::{RenderRequest, RenderService, RenderSlot, RenderSnapshot};
