//! Background rendering preparation using ratatui-image.

use std::path::PathBuf;
use std::sync::Arc;

use crossbeam_channel::{Receiver, Sender};
use ratatui_image::picker::Picker;
use ratatui_image::protocol::Protocol;

use crate::error::VaultResult;
use crate::render::cache::ProtocolCache;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderSlot {
    Library,
    Viewer,
}

#[derive(Clone)]
pub struct RenderRequest {
    pub path: PathBuf,
    pub width: u16,
    pub height: u16,
    pub tag: u64,
    pub slot: RenderSlot,
}

pub struct RenderSnapshot {
    pub tag: u64,
    pub slot: RenderSlot,
    pub protocol: Arc<Protocol>,
}

enum WorkerMsg {
    Job(RenderRequest),
    Shutdown,
}

pub struct RenderService {
    tx: Sender<WorkerMsg>,
    pub results: Receiver<VaultResult<RenderSnapshot>>,
    pub cache: Arc<ProtocolCache>,
    pub picker: Picker,
}

impl RenderService {
    pub fn new(picker: Picker) -> Self {
        let (job_tx, job_rx) = crossbeam_channel::unbounded();
        let (res_tx, res_rx) = crossbeam_channel::unbounded();
        let cache = Arc::new(ProtocolCache::default());
        let cache_worker = Arc::clone(&cache);
        let picker_worker = picker.clone();
        std::thread::spawn(move || {
            while let Ok(msg) = job_rx.recv() {
                match msg {
                    WorkerMsg::Shutdown => break,
                    WorkerMsg::Job(req) => {
                        let result = cache_worker
                            .get_or_insert(&picker_worker, req.path, req.width, req.height)
                            .map(|protocol| RenderSnapshot {
                                tag: req.tag,
                                slot: req.slot,
                                protocol,
                            });
                        let _ = res_tx.send(result);
                    }
                }
            }
        });
        Self {
            tx: job_tx,
            results: res_rx,
            cache,
            picker,
        }
    }

    pub fn request(&self, req: RenderRequest) {
        let _ = self.tx.send(WorkerMsg::Job(req));
    }

    pub fn protocol_for(
        &self,
        path: PathBuf,
        width: u16,
        height: u16,
    ) -> VaultResult<Arc<Protocol>> {
        self.cache.get_or_insert(&self.picker, path, width, height)
    }
}

impl Drop for RenderService {
    fn drop(&mut self) {
        let _ = self.tx.send(WorkerMsg::Shutdown);
    }
}
