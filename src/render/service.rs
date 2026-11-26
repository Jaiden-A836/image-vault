//! Background preparation of terminal images using ratatui-image.

use std::sync::Arc;

use crossbeam_channel::{Receiver, Sender};
use ratatui_image::picker::Picker;
use ratatui_image::protocol::Protocol;

use crate::error::VaultResult;
use crate::render::cache::{ProtocolCache, RenderSlot, Source, View};

#[derive(Clone)]
pub struct RenderRequest {
    /// Identifies the picture and how it is shown. Equal keys with equal cells share an entry.
    pub key: String,
    pub source: Source,
    pub view: View,
    pub cells: (u16, u16),
    pub tag: u64,
    pub slot: RenderSlot,
}

pub struct RenderSnapshot {
    pub key: String,
    pub tag: u64,
    pub slot: RenderSlot,
    pub cells: (u16, u16),
    pub protocol: Arc<Protocol>,
}

pub struct RenderFailure {
    pub key: String,
    pub cells: (u16, u16),
    pub slot: RenderSlot,
    pub message: String,
}

type Outcome = Result<RenderSnapshot, RenderFailure>;

/// Worker threads that decode and fit pictures.
const WORKERS: usize = 2;

pub struct RenderService {
    tx: Sender<RenderRequest>,
    pub results: Receiver<Outcome>,
    pub cache: Arc<ProtocolCache>,
    pub picker: Picker,
}

impl RenderService {
    pub fn new(picker: Picker) -> Self {
        let (job_tx, job_rx) = crossbeam_channel::unbounded::<RenderRequest>();
        let (res_tx, res_rx) = crossbeam_channel::unbounded::<Outcome>();
        let cache = Arc::new(ProtocolCache::default());
        for _ in 0..WORKERS {
            let job_rx = job_rx.clone();
            let res_tx = res_tx.clone();
            let cache = Arc::clone(&cache);
            let picker = picker.clone();
            std::thread::spawn(move || {
                while let Ok(request) = job_rx.recv() {
                    let outcome = run(&cache, &picker, request);
                    if res_tx.send(outcome).is_err() {
                        break;
                    }
                }
            });
        }
        Self {
            tx: job_tx,
            results: res_rx,
            cache,
            picker,
        }
    }

    pub fn request(&self, request: RenderRequest) {
        let _ = self.tx.send(request);
    }
}

fn run(cache: &ProtocolCache, picker: &Picker, request: RenderRequest) -> Outcome {
    let result: VaultResult<Arc<Protocol>> = cache.get_or_insert(
        picker,
        request.slot,
        &request.key,
        &request.source,
        &request.view,
        request.cells,
    );
    match result {
        Ok(protocol) => Ok(RenderSnapshot {
            key: request.key,
            tag: request.tag,
            slot: request.slot,
            cells: request.cells,
            protocol,
        }),
        Err(err) => Err(RenderFailure {
            key: request.key,
            cells: request.cells,
            slot: request.slot,
            message: err.to_string(),
        }),
    }
}
