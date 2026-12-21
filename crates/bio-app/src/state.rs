//! Máy trạng thái nghe/dừng và vòng lặp xử lý âm thanh trên luồng nền.

use crate::pipeline::pump_pcm;
use bio_asr::{NullRecognizer, SpeechRecognizer};
use bio_audio::{AudioSource, ProcessLoopbackSource};
use bio_caption::CaptionWindow;
use bio_core::config::Config;
use bio_core::transcript::Transcript;
use bio_mt::{EchoTranslator, Translator};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

/// Trạng thái phiên nghe hiện tại.
pub struct Session {
    running: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    pub transcript: Arc<Mutex<Transcript>>,
    /// Giữ một tham chiếu để ẩn phụ đề khi dừng, và để lần drop cuối cùng
    /// (DestroyWindow) xảy ra trên luồng UI đã tạo cửa sổ — không phải luồng xử lý.
    caption: Arc<dyn CaptionWindow + Send + Sync>,
}

impl Session {
    /// Bắt đầu nghe. `caption` phải đã tạo thành công (affinity OK) trước khi gọi.
    pub fn start(
        config: Config,
        caption: Arc<dyn CaptionWindow + Send + Sync>,
    ) -> anyhow::Result<Self> {
        let source = ProcessLoopbackSource::new()?;
        let rx = source.samples();
        let running = Arc::new(AtomicBool::new(true));
        let transcript = Arc::new(Mutex::new(Transcript::new()));

        let run2 = running.clone();
        let t2 = transcript.clone();
        let display = config.caption.display;

        // Hiện phụ đề trước khi chuyển quyền sở hữu caption vào luồng xử lý.
        caption.show();
        let cap_worker = caption.clone();

        let handle = std::thread::Builder::new()
            .name("bio-pipeline".into())
            .spawn(move || {
                // Giữ nguồn âm thanh sống trong luồng này.
                let _source = source;
                // TODO(model): thay NullRecognizer/EchoTranslator bằng backend thật
                // sau khi chốt cặp model (xem docs/MODELS.md).
                let mut asr: Box<dyn SpeechRecognizer> = Box::new(NullRecognizer);
                let mut mt: Box<dyn Translator> = Box::new(EchoTranslator);

                while run2.load(Ordering::SeqCst) {
                    match rx.recv_timeout(std::time::Duration::from_millis(250)) {
                        Ok(pcm) => {
                            if let Err(e) = pump_pcm(
                                &pcm,
                                asr.as_mut(),
                                mt.as_mut(),
                                cap_worker.as_ref(),
                                &t2,
                                display,
                            ) {
                                log::warn!("lỗi xử lý: {e}");
                            }
                        }
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                        Err(_) => break,
                    }
                }
                let _ = asr.finish();
                log::info!("đã dừng nghe");
            })?;

        Ok(Self {
            running,
            handle: Some(handle),
            transcript,
            caption,
        })
    }

    /// Dừng nghe và ẩn phụ đề.
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.caption.hide();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}
