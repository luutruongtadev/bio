//! bio-asr — nhận dạng tiếng Anh từ luồng PCM.
//!
//! Lớp trừu tượng để thân ứng dụng không phụ thuộc model cụ thể.
//! Backend thật (whisper.cpp qua whisper-rs, hoặc API Viettel) sẽ cài đặt
//! trait này. Nhờ vậy, đổi model chỉ là đổi backend.

use anyhow::Result;

/// Kết quả nhận dạng một lát cắt.
#[derive(Debug, Clone, PartialEq)]
pub enum AsrEvent {
    /// Văn bản tạm thời (đang nói), có thể bị thay thế.
    Partial(String),
    /// Văn bản đã chốt cho khoảng [start_ms, end_ms].
    Final {
        start_ms: u64,
        end_ms: u64,
        text: String,
    },
}

/// Bộ nhận dạng tiếng Anh. Nhận PCM 16 kHz mono i16.
pub trait SpeechRecognizer: Send {
    /// Nạp thêm mẫu âm thanh (16 kHz, mono, i16). Trả về các sự kiện sẵn có.
    fn feed(&mut self, pcm_16k_mono: &[i16]) -> Result<Vec<AsrEvent>>;

    /// Báo hết luồng (người dùng dừng). Trả về phần chốt còn lại.
    fn finish(&mut self) -> Result<Vec<AsrEvent>>;
}

/// Backend rỗng: không nhận dạng gì. Dùng để chạy khung khi chưa có model.
#[derive(Default)]
pub struct NullRecognizer;

impl SpeechRecognizer for NullRecognizer {
    fn feed(&mut self, _pcm: &[i16]) -> Result<Vec<AsrEvent>> {
        Ok(vec![])
    }
    fn finish(&mut self) -> Result<Vec<AsrEvent>> {
        Ok(vec![])
    }
}

#[cfg(feature = "whisper")]
pub mod whisper_backend {
    //! Chỗ dành cho tích hợp whisper-rs (whisper.cpp).
    //! Sẽ hoàn thiện sau khi chốt model ASR (xem docs/MODELS.md).
    //!
    //! Ý tưởng: gom PCM theo cửa sổ ~1 giây, chạy whisper với model .en
    //! lượng tử hoá, phát Partial trong khi nói và Final khi phát hiện hết câu.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_khong_sinh_su_kien() {
        let mut r = NullRecognizer;
        assert!(r.feed(&[0i16; 160]).unwrap().is_empty());
        assert!(r.finish().unwrap().is_empty());
    }
}
