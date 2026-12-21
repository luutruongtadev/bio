//! Bản thay thế ngoài Windows cho CI/Linux.

use crate::{CaptionError, CaptionText, CaptionWindow};
use bio_core::config::CaptionStyle;

pub struct WinCaptionWindow;

impl WinCaptionWindow {
    pub fn new(_style: &CaptionStyle) -> Result<Self, CaptionError> {
        Err(CaptionError::Create(
            "Cửa sổ phụ đề chỉ hỗ trợ trên Windows.".into(),
        ))
    }
}

impl CaptionWindow for WinCaptionWindow {
    fn set_text(&self, _text: CaptionText) {}
    fn apply_style(&self, _style: &CaptionStyle) {}
    fn show(&self) {}
    fn hide(&self) {}
}
