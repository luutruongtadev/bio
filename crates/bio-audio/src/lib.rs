//! bio-audio — thu âm hệ thống qua WASAPI *process loopback*, loại trừ chính
//! tiến trình của ứng dụng (để không nghe lại tiếng của chính mình).
//!
//! Kỹ thuật tham khảo từ Cicada (viết lại bằng Rust):
//!   - Thiết bị ảo "VAD\Process_Loopback".
//!   - ActivateAudioInterfaceAsync với AUDIOCLIENT_ACTIVATION_PARAMS,
//!     ProcessLoopbackMode = EXCLUDE_TARGET_PROCESS_TREE.
//!   - Cờ luồng: LOOPBACK | EVENTCALLBACK | AUTOCONVERTPCM | SRC_DEFAULT_QUALITY.
//!   - Yêu cầu Windows build >= 19041.
//!
//! Luồng ra: PCM 16 kHz, mono, i16 — khớp đầu vào ASR.

use crossbeam_channel::Receiver;

/// Mẫu âm thanh phát ra cho tầng trên: 16 kHz, mono, i16.
pub type Pcm = Vec<i16>;

/// Nguồn âm thanh. Bắt đầu thu, nhận mẫu qua channel, dừng khi drop.
pub trait AudioSource {
    /// Channel nhận các khối PCM 16 kHz mono.
    fn samples(&self) -> Receiver<Pcm>;
    /// Dừng thu.
    fn stop(&mut self);
}

/// Lỗi thu âm, có thông điệp tiếng Việt cho người dùng.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("Windows quá cũ: cần bản 10 (build 19041) trở lên để thu âm hệ thống.")]
    WindowsTooOld,
    #[error("Không mở được thiết bị thu âm hệ thống: {0}")]
    Activation(String),
    #[error("Lỗi thu âm: {0}")]
    Other(String),
}

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::ProcessLoopbackSource;

#[cfg(not(windows))]
mod stub;
#[cfg(not(windows))]
pub use stub::ProcessLoopbackSource;
