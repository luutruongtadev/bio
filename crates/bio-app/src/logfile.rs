//! Ghi log ra file `%APPDATA%\Bio\bio.log`.
//!
//! Bản phát hành không có cửa sổ console, nên log ra stderr sẽ mất hết. Ghi ra
//! file để khi app không mở được / crash, người dùng gửi file này là biết lỗi.
//! Log chỉ nằm trên máy, không gửi đi đâu.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Giới hạn kích thước: quá 1 MB thì ghi đè lại từ đầu.
const MAX_BYTES: u64 = 1024 * 1024;

struct FileLogger {
    file: Mutex<File>,
}

impl log::Log for FileLogger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        if let Ok(mut f) = self.file.lock() {
            let _ = writeln!(f, "[{}] {} {}", unix_now(), r.level(), r.args());
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.file.lock() {
            let _ = f.flush();
        }
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Mở (hoặc tạo) file log, cắt bớt nếu quá lớn.
pub fn open_log(path: &Path) -> std::io::Result<File> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let too_big = std::fs::metadata(path)
        .map(|m| m.len() > MAX_BYTES)
        .unwrap_or(false);
    OpenOptions::new()
        .create(true)
        .append(!too_big)
        .write(true)
        .truncate(too_big)
        .open(path)
}

pub fn log_path() -> PathBuf {
    bio_core::config::Config::data_dir().join("bio.log")
}

/// Cài logger ghi file. Trả về đường dẫn log, hoặc lỗi nếu không mở được file
/// (khi đó app vẫn chạy, chỉ là không có log).
pub fn init() -> std::io::Result<PathBuf> {
    let path = log_path();
    let file = open_log(&path)?;
    let logger = Box::new(FileLogger {
        file: Mutex::new(file),
    });
    if log::set_logger(Box::leak(logger)).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_qua_lon_bi_cat() {
        let p = std::env::temp_dir().join(format!("bio-log-{}.log", std::process::id()));
        std::fs::write(&p, vec![b'x'; (MAX_BYTES + 10) as usize]).unwrap();
        let mut f = open_log(&p).unwrap();
        writeln!(f, "moi").unwrap();
        drop(f);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "moi\n");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn file_nho_duoc_noi_them() {
        let p = std::env::temp_dir().join(format!("bio-log2-{}.log", std::process::id()));
        std::fs::write(&p, "cu\n").unwrap();
        let mut f = open_log(&p).unwrap();
        writeln!(f, "moi").unwrap();
        drop(f);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "cu\nmoi\n");
        let _ = std::fs::remove_file(&p);
    }
}
