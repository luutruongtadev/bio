//! Bản thay thế ngoài Windows: chỉ để `cargo check`/test trên Linux CI.
//! Không thu được gì.

use crate::{AudioError, AudioSource, Pcm};
use crossbeam_channel::{Receiver, Sender};

pub struct ProcessLoopbackSource {
    _tx: Sender<Pcm>,
    rx: Receiver<Pcm>,
}

impl ProcessLoopbackSource {
    /// Trên nền không phải Windows luôn báo lỗi để tầng trên xử lý thống nhất.
    pub fn new() -> Result<Self, AudioError> {
        Err(AudioError::Other(
            "Thu âm hệ thống chỉ hỗ trợ trên Windows.".into(),
        ))
    }
}

impl AudioSource for ProcessLoopbackSource {
    fn samples(&self) -> Receiver<Pcm> {
        self.rx.clone()
    }
    fn stop(&mut self) {}
}
