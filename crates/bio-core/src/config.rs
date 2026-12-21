//! Cấu hình người dùng, lưu dưới dạng JSON trong thư mục dữ liệu ứng dụng.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Vị trí cửa sổ phụ đề trên màn hình.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CaptionAnchor {
    Top,
    #[default]
    Bottom,
}

/// Hiện gì trong cửa sổ phụ đề.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DisplayMode {
    /// Chỉ hiện tiếng Việt.
    #[default]
    VietnameseOnly,
    /// Hiện cả câu tiếng Anh (trên) và tiếng Việt (dưới).
    Bilingual,
}

/// Chế độ nhận dạng + dịch: offline (mặc định) hay dùng API trực tuyến của Viettel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    /// Chạy hoàn toàn trên máy. Âm thanh và văn bản không rời khỏi máy.
    #[default]
    Offline,
    /// Gọi API trực tuyến (ví dụ Viettel). Chỉ bật khi người dùng tự chọn.
    OnlineViettel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptionStyle {
    /// Cỡ chữ (pt).
    pub font_size: u32,
    /// Vị trí neo (trên/dưới).
    pub anchor: CaptionAnchor,
    /// Độ mờ nền: 0.0 trong suốt hoàn toàn … 1.0 đục hoàn toàn.
    pub opacity: f32,
    pub display: DisplayMode,
}

impl Default for CaptionStyle {
    fn default() -> Self {
        Self {
            font_size: 28,
            anchor: CaptionAnchor::Bottom,
            opacity: 0.75,
            display: DisplayMode::VietnameseOnly,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub engine: Engine,
    /// Id model ASR đã chọn, khớp với models/manifest.json.
    pub asr_model_id: String,
    /// Id model dịch đã chọn.
    pub mt_model_id: String,
    pub caption: CaptionStyle,
    /// Có lưu bản ghi song ngữ ra đĩa không.
    pub save_transcript: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            engine: Engine::Offline,
            asr_model_id: String::new(),
            mt_model_id: String::new(),
            caption: CaptionStyle::default(),
            // Mặc định lưu bản ghi song ngữ trên máy (không gửi đi đâu).
            save_transcript: true,
        }
    }
}

impl Config {
    /// Thư mục chứa bản ghi đã lưu: %APPDATA%\Bio\recordings.
    pub fn recordings_dir() -> PathBuf {
        Self::data_dir().join("recordings")
    }

    /// Thư mục dữ liệu: %APPDATA%\Bio trên Windows.
    pub fn data_dir() -> PathBuf {
        directories::ProjectDirs::from("vn", "Bio", "Bio")
            .map(|d| d.data_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("config.json")
    }

    /// Đọc cấu hình, hoặc trả về mặc định nếu chưa có / lỗi.
    pub fn load() -> Self {
        let path = Self::config_path();
        match std::fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
                log::warn!("config hỏng ({e}), dùng mặc định");
                Config::default()
            }),
            Err(_) => Config::default(),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_dinh_la_offline_tieng_viet() {
        let c = Config::default();
        assert_eq!(c.engine, Engine::Offline);
        assert_eq!(c.caption.display, DisplayMode::VietnameseOnly);
        assert_eq!(c.caption.anchor, CaptionAnchor::Bottom);
        assert!(c.save_transcript);
    }

    #[test]
    fn json_thieu_truong_van_doc_duoc() {
        // Cấu hình cũ thiếu trường mới không được làm hỏng việc nạp.
        let c: Config = serde_json::from_str(r#"{"engine":"offline"}"#).unwrap();
        assert!(c.save_transcript);
        assert_eq!(c.caption.font_size, 28);
    }

    #[test]
    fn roundtrip_json() {
        let c = Config {
            asr_model_id: "whisper-small-en-q5".into(),
            mt_model_id: "opus-mt-en-vi-ct2-int8".into(),
            ..Default::default()
        };
        let s = serde_json::to_string(&c).unwrap();
        let back: Config = serde_json::from_str(&s).unwrap();
        assert_eq!(back.asr_model_id, c.asr_model_id);
        assert_eq!(back.mt_model_id, c.mt_model_id);
    }
}
