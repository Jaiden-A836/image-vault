//! Background thumbnail decoding.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crossbeam_channel::{Receiver, Sender};
use image::DynamicImage;

#[derive(Clone)]
pub struct ThumbJob {
    pub path: PathBuf,
    pub max_dim: u32,
    pub tag: u64,
}

pub struct ThumbResult {
    pub tag: u64,
    pub image: DynamicImage,
}

enum Msg {
    Job(ThumbJob),
    Stop,
}

pub struct ThumbnailWorker {
    tx: Sender<Msg>,
    pub results: Receiver<anyhow::Result<ThumbResult>>,
}

impl Default for ThumbnailWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl ThumbnailWorker {
    pub fn new() -> Self {
        let (job_tx, job_rx) = crossbeam_channel::unbounded();
        let (res_tx, res_rx) = crossbeam_channel::unbounded();
        std::thread::spawn(move || {
            while let Ok(msg) = job_rx.recv() {
                match msg {
                    Msg::Stop => break,
                    Msg::Job(job) => {
                        let res = (|| {
                            let img = image::open(&job.path)?;
                            let thumb = if img.width().max(img.height()) <= job.max_dim {
                                img
                            } else {
                                img.thumbnail(job.max_dim, job.max_dim)
                            };
                            Ok(ThumbResult {
                                tag: job.tag,
                                image: thumb,
                            })
                        })();
                        let _ = res_tx.send(res);
                    }
                }
            }
        });
        Self {
            tx: job_tx,
            results: res_rx,
        }
    }

    pub fn submit(&self, job: ThumbJob) {
        let _ = self.tx.send(Msg::Job(job));
    }
}

impl Drop for ThumbnailWorker {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
    }
}

pub type SharedThumb = Arc<Mutex<Option<DynamicImage>>>;
