//! Bio — phụ đề tiếng Việt cho cuộc họp online, chỉ người ngồi trước màn hình thấy.
//!
//! Lưu ý: hiện đang dùng backend giả (NullRecognizer / EchoTranslator) cho đến khi
//! chốt cặp model (xem docs/MODELS.md). Khung chạy, tray và cửa sổ phụ đề đã sẵn sàng.

// Trên Windows, ẩn cửa sổ console khi chạy bản phát hành.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// pipeline/state được tầng tray (Windows) sử dụng. Trên Linux (CI) chúng chỉ
// được dùng qua test, nên cho phép dead_code để không vướng `-D warnings`.
mod logfile;
#[cfg_attr(not(windows), allow(dead_code))]
mod pipeline;
#[cfg_attr(not(windows), allow(dead_code))]
mod state;
#[cfg(windows)]
mod tray;

use bio_core::config::Config;

fn main() {
    // Bản phát hành không có console: log ra file để chẩn đoán khi không mở được.
    let log_path = logfile::init().ok();
    install_panic_hook();

    let config = Config::load();
    log::info!(
        "Bio {} khởi động. Engine={:?}",
        env!("CARGO_PKG_VERSION"),
        config.engine
    );

    #[cfg(windows)]
    {
        if let Err(e) = tray::run(config) {
            log::error!("Bio dừng do lỗi: {e:#}");
            let hint = log_path
                .map(|p| format!("\n\nChi tiết lỗi đã ghi vào:\n{}", p.display()))
                .unwrap_or_default();
            tray::error_box(&format!("Bio không khởi động được:\n{e:#}{hint}"));
            std::process::exit(1);
        }
    }

    #[cfg(not(windows))]
    {
        let _ = log_path;
        eprintln!("Bio chỉ chạy trên Windows 10/11. Khung đã biên dịch (chế độ CI/Linux).");
        eprintln!(
            "Cấu hình nạp OK: model ASR='{}', model dịch='{}'.",
            config.asr_model_id, config.mt_model_id
        );
    }
}

/// Khi crash: ghi log và (trên Windows) hiện hộp thoại, thay vì thoát im lặng.
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("{info}");
        log::error!("PANIC: {msg}");
        log::logger().flush();
        #[cfg(windows)]
        tray::error_box(&format!(
            "Bio gặp lỗi và phải đóng:\n{msg}\n\nChi tiết: {}",
            logfile::log_path().display()
        ));
        #[cfg(not(windows))]
        eprintln!("PANIC: {msg}");
    }));
}
