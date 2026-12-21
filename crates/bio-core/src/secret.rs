//! Lưu khoá API (chế độ trực tuyến) an toàn bằng Windows DPAPI.
//!
//! DPAPI (CryptProtectData/CryptUnprotectData) mã hoá theo tài khoản người dùng
//! hiện tại, không cần ta tự quản khoá. File mã hoá đặt trong thư mục dữ liệu.
//! Ở chế độ offline mặc định, module này KHÔNG được gọi.

use std::path::PathBuf;

fn secret_path() -> PathBuf {
    crate::config::Config::data_dir().join("viettel_api.key")
}

#[cfg(windows)]
mod imp {
    use super::secret_path;
    use anyhow::{anyhow, Result};
    use windows::Win32::Foundation::HLOCAL;
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
    };
    use windows::Win32::System::Memory::LocalFree;

    unsafe fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        }
    }

    pub fn store(plaintext: &str) -> Result<()> {
        unsafe {
            let mut input = blob(plaintext.as_bytes());
            let mut out = CRYPT_INTEGER_BLOB::default();
            CryptProtectData(&mut input, None, None, None, None, 0, &mut out)
                .map_err(|e| anyhow!("CryptProtectData lỗi: {e}"))?;
            let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(HLOCAL(out.pbData as *mut _));
            let path = secret_path();
            if let Some(p) = path.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(path, bytes)?;
            Ok(())
        }
    }

    pub fn load() -> Result<Option<String>> {
        let path = secret_path();
        let Ok(bytes) = std::fs::read(&path) else {
            return Ok(None);
        };
        unsafe {
            let mut input = blob(&bytes);
            let mut out = CRYPT_INTEGER_BLOB::default();
            CryptUnprotectData(&mut input, None, None, None, None, 0, &mut out)
                .map_err(|e| anyhow!("CryptUnprotectData lỗi: {e}"))?;
            let plain = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(HLOCAL(out.pbData as *mut _));
            Ok(Some(String::from_utf8(plain)?))
        }
    }

    pub fn clear() -> Result<()> {
        let path = secret_path();
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    //! Bản thay thế cho CI/Linux: KHÔNG an toàn, chỉ để biên dịch và test logic.
    use super::secret_path;
    use anyhow::Result;

    pub fn store(plaintext: &str) -> Result<()> {
        let path = secret_path();
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        // Chỉ dùng cho test; không phải DPAPI.
        std::fs::write(path, plaintext.as_bytes())?;
        Ok(())
    }

    pub fn load() -> Result<Option<String>> {
        match std::fs::read_to_string(secret_path()) {
            Ok(s) => Ok(Some(s)),
            Err(_) => Ok(None),
        }
    }

    pub fn clear() -> Result<()> {
        let path = secret_path();
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }
}

/// Lưu khoá API (mã hoá bằng DPAPI trên Windows).
pub fn store(plaintext: &str) -> anyhow::Result<()> {
    imp::store(plaintext)
}

/// Đọc khoá API đã lưu, `None` nếu chưa có.
pub fn load() -> anyhow::Result<Option<String>> {
    imp::load()
}

/// Xoá khoá đã lưu.
pub fn clear() -> anyhow::Result<()> {
    imp::clear()
}
