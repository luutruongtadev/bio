//! bio-mt — dịch tiếng Anh sang tiếng Việt.
//!
//! Một chiều: EN → VI. Không phát hiện ngôn ngữ, không chiều ngược lại.

use anyhow::Result;

/// Bộ dịch EN → VI.
pub trait Translator: Send {
    /// Dịch một câu tiếng Anh sang tiếng Việt.
    fn translate(&mut self, english: &str) -> Result<String>;
}

/// Backend "vọng lại": trả nguyên văn tiếng Anh. Dùng để chạy khung/khi chưa có model.
#[derive(Default)]
pub struct EchoTranslator;

impl Translator for EchoTranslator {
    fn translate(&mut self, english: &str) -> Result<String> {
        Ok(english.to_string())
    }
}

#[cfg(feature = "ort")]
pub mod ort_backend {
    //! Chỗ dành cho tích hợp dịch offline qua ONNX Runtime (crate `ort`)
    //! hoặc CTranslate2. Hoàn thiện sau khi chốt cặp model (xem docs/MODELS.md).
    //!
    //! Ý tưởng: nạp encoder/decoder (ví dụ MarianMT opus-mt-en-vi hoặc envit5)
    //! đã chuyển sang ONNX/CT2 int8, tokenize bằng sentencepiece, chạy trên CPU.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_tra_nguyen_van() {
        let mut t = EchoTranslator;
        assert_eq!(t.translate("hello").unwrap(), "hello");
    }
}
