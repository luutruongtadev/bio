//! Bio — phụ đề tiếng Việt cho cuộc họp online, chỉ người ngồi trước màn hình thấy.
//!
//! Lưu ý: hiện đang dùng backend giả (NullRecognizer / EchoTranslator) cho đến khi
//! chốt cặp model (xem docs/MODELS.md). Khung chạy, tray và cửa sổ phụ đề đã sẵn sàng.

// Trên Windows, ẩn cửa sổ console khi chạy bản phát hành.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// pipeline/state được tầng tray (Windows) sử dụng. Trên Linux (CI) chúng chỉ
// được dùng qua test, nên cho phép dead_code để không vướng `-D warnings`.
#[cfg_attr(not(windows), allow(dead_code))]
mod pipeline;
#[cfg_attr(not(windows), allow(dead_code))]
mod state;
#[cfg(windows)]
mod tray;

use bio_core::config::Config;

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let config = Config::load();
    log::info!("Bio khởi động. Engine={:?}", config.engine);

    #[cfg(windows)]
    {
        tray::run(config)
    }

    #[cfg(not(windows))]
    {
        eprintln!("Bio chỉ chạy trên Windows 10/11. Khung đã biên dịch (chế độ CI/Linux).");
        eprintln!(
            "Cấu hình nạp OK: model ASR='{}', model dịch='{}'.",
            config.asr_model_id, config.mt_model_id
        );
        Ok(())
    }
}
