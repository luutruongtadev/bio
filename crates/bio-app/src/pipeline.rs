//! Đường ống xử lý: PCM → ASR (tiếng Anh) → dịch (tiếng Việt) → phụ đề + bản ghi.
//!
//! Tầng này KHÔNG phụ thuộc model hay giao diện cụ thể: nó nhận các trait
//! `SpeechRecognizer`, `Translator`, `CaptionWindow`. Nhờ vậy đổi model = đổi
//! backend, và test được bằng backend giả.

use bio_asr::{AsrEvent, SpeechRecognizer};
use bio_caption::{CaptionText, CaptionWindow};
use bio_core::config::DisplayMode;
use bio_core::transcript::Transcript;
use bio_core::Segment;
use bio_mt::Translator;
use parking_lot::Mutex;
use std::sync::Arc;

/// Xử lý một sự kiện ASR: dịch nếu cần, cập nhật phụ đề, chốt vào bản ghi.
pub fn handle_asr_event(
    event: AsrEvent,
    translator: &mut dyn Translator,
    caption: &dyn CaptionWindow,
    transcript: &Arc<Mutex<Transcript>>,
    display: DisplayMode,
) {
    match event {
        AsrEvent::Partial(en) => {
            // Partial: dịch nhanh để phụ đề bám sát lời nói.
            let vi = translator.translate(&en).unwrap_or_default();
            caption.set_text(make_caption(&en, &vi, display));
        }
        AsrEvent::Final {
            start_ms,
            end_ms,
            text,
        } => {
            let vi = translator.translate(&text).unwrap_or_default();
            caption.set_text(make_caption(&text, &vi, display));
            transcript.lock().push(Segment {
                start_ms,
                end_ms,
                en: text,
                vi,
            });
        }
    }
}

fn make_caption(en: &str, vi: &str, display: DisplayMode) -> CaptionText {
    match display {
        DisplayMode::Bilingual => CaptionText {
            english: en.to_string(),
            vietnamese: vi.to_string(),
        },
        DisplayMode::VietnameseOnly => CaptionText {
            english: String::new(),
            vietnamese: vi.to_string(),
        },
    }
}

/// Nạp một khối PCM vào ASR và xử lý các sự kiện sinh ra.
pub fn pump_pcm(
    pcm: &[i16],
    asr: &mut dyn SpeechRecognizer,
    translator: &mut dyn Translator,
    caption: &dyn CaptionWindow,
    transcript: &Arc<Mutex<Transcript>>,
    display: DisplayMode,
) -> anyhow::Result<()> {
    for ev in asr.feed(pcm)? {
        handle_asr_event(ev, translator, caption, transcript, display);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bio_asr::AsrEvent;
    use bio_caption::CaptionWindow;
    use parking_lot::Mutex as PMutex;

    // Backend giả để test đường ống không cần Windows/model.
    struct FakeAsr(Vec<AsrEvent>);
    impl SpeechRecognizer for FakeAsr {
        fn feed(&mut self, _pcm: &[i16]) -> anyhow::Result<Vec<AsrEvent>> {
            Ok(std::mem::take(&mut self.0))
        }
        fn finish(&mut self) -> anyhow::Result<Vec<AsrEvent>> {
            Ok(vec![])
        }
    }

    struct UpperVi; // "dịch" giả: viết hoa, để kiểm luồng.
    impl Translator for UpperVi {
        fn translate(&mut self, en: &str) -> anyhow::Result<String> {
            Ok(en.to_uppercase())
        }
    }

    #[derive(Default)]
    struct SpyCaption(PMutex<CaptionText>);
    impl CaptionWindow for SpyCaption {
        fn set_text(&self, t: CaptionText) {
            *self.0.lock() = t;
        }
        fn apply_style(&self, _s: &bio_core::config::CaptionStyle) {}
        fn show(&self) {}
        fn hide(&self) {}
    }

    #[test]
    fn final_duoc_dich_va_chot_vao_ban_ghi() {
        let mut asr = FakeAsr(vec![AsrEvent::Final {
            start_ms: 0,
            end_ms: 1000,
            text: "hello".into(),
        }]);
        let mut tr = UpperVi;
        let cap = SpyCaption::default();
        let t = Arc::new(Mutex::new(Transcript::new()));

        pump_pcm(
            &[0; 160],
            &mut asr,
            &mut tr,
            &cap,
            &t,
            DisplayMode::VietnameseOnly,
        )
        .unwrap();

        assert_eq!(t.lock().len(), 1);
        assert_eq!(t.lock().segments()[0].vi, "HELLO");
        assert_eq!(cap.0.lock().vietnamese, "HELLO");
        // Chế độ chỉ tiếng Việt: không kèm tiếng Anh trong phụ đề.
        assert!(cap.0.lock().english.is_empty());
    }

    #[test]
    fn song_ngu_hien_ca_tieng_anh() {
        let mut asr = FakeAsr(vec![AsrEvent::Partial("hi there".into())]);
        let mut tr = UpperVi;
        let cap = SpyCaption::default();
        let t = Arc::new(Mutex::new(Transcript::new()));
        pump_pcm(
            &[0; 160],
            &mut asr,
            &mut tr,
            &cap,
            &t,
            DisplayMode::Bilingual,
        )
        .unwrap();
        assert_eq!(cap.0.lock().english, "hi there");
        assert_eq!(cap.0.lock().vietnamese, "HI THERE");
        // Partial không chốt vào bản ghi.
        assert_eq!(t.lock().len(), 0);
    }
}
