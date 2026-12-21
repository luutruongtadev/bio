//! bio-caption — cửa sổ phụ đề luôn-trên-cùng, KHÔNG xuất hiện trong chụp màn
//! hình / chia sẻ màn hình, và KHÔNG chiếm focus.
//!
//! An toàn riêng tư (bắt buộc):
//!   1. Gọi SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE) NGAY khi tạo,
//!      TRƯỚC lần hiện đầu tiên.
//!   2. Nếu gọi thất bại (Windows quá cũ, driver lỗi) thì HUỶ cửa sổ và báo lỗi,
//!      TUYỆT ĐỐI không hiện phụ đề. Không có tuỳ chọn cho người khác thấy.
//!   3. Ex-style: WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
//!      nuốt WM_MOUSEACTIVATE để không bao giờ giật focus khỏi app họp.

use bio_core::config::CaptionStyle;

#[derive(Debug, thiserror::Error)]
pub enum CaptionError {
    #[error(
        "Không ẩn được cửa sổ phụ đề khỏi chia sẻ màn hình (SetWindowDisplayAffinity thất bại). \
             Vì an toàn, phụ đề sẽ không hiện. Hãy cập nhật Windows/driver đồ hoạ rồi thử lại."
    )]
    AffinityFailed,
    #[error("Lỗi tạo cửa sổ phụ đề: {0}")]
    Create(String),
}

/// Nội dung phụ đề cần hiển thị.
#[derive(Debug, Clone, Default)]
pub struct CaptionText {
    pub english: String,
    pub vietnamese: String,
}

/// Giao diện cửa sổ phụ đề mà tầng app dùng.
pub trait CaptionWindow {
    /// Cập nhật nội dung hiển thị.
    fn set_text(&self, text: CaptionText);
    /// Áp dụng kiểu (cỡ chữ, vị trí, độ mờ, chế độ hiển thị).
    fn apply_style(&self, style: &CaptionStyle);
    /// Hiện cửa sổ (chỉ gọi khi affinity đã thành công).
    fn show(&self);
    /// Ẩn cửa sổ.
    fn hide(&self);
}

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::WinCaptionWindow;

#[cfg(not(windows))]
mod stub;
#[cfg(not(windows))]
pub use stub::WinCaptionWindow;
