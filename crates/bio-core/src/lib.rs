//! bio-core — kiểu dữ liệu dùng chung, cấu hình, xuất bản ghi, lưu khoá an toàn.
//!
//! Crate này KHÔNG phụ thuộc giao diện và hầu hết không phụ thuộc Windows
//! (trừ module `secret` dùng DPAPI). Nhờ vậy test chạy được trên mọi nền tảng.

pub mod config;
pub mod export;
pub mod model_manifest;
pub mod secret;
pub mod transcript;

/// Một đoạn phụ đề song ngữ đã hoàn chỉnh (đã "chốt", không còn sửa).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Segment {
    /// Mốc bắt đầu tính bằng mili-giây kể từ lúc bắt đầu nghe.
    pub start_ms: u64,
    /// Mốc kết thúc tính bằng mili-giây.
    pub end_ms: u64,
    /// Câu tiếng Anh nhận dạng được.
    pub en: String,
    /// Bản dịch tiếng Việt.
    pub vi: String,
}

impl Segment {
    pub fn duration_ms(&self) -> u64 {
        self.end_ms.saturating_sub(self.start_ms)
    }
}
