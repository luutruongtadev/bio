//! Danh mục model: URL tải, SHA-256 để kiểm, kích thước, giấy phép.
//!
//! Model KHÔNG nằm trong repo. Khi chạy lần đầu, ứng dụng tải file theo manifest
//! rồi kiểm SHA-256 trước khi dùng. Đây là kết nối mạng DUY NHẤT ở chế độ offline.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelFile {
    /// Tên file lưu trong thư mục models/.
    pub file: String,
    pub url: String,
    /// SHA-256 dạng hex thường.
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelKind {
    Asr,
    Mt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelEntry {
    pub id: String,
    pub kind: ModelKind,
    pub display_name: String,
    pub license: String,
    pub files: Vec<ModelFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Manifest {
    pub models: Vec<ModelEntry>,
}

impl Manifest {
    pub fn get(&self, id: &str) -> Option<&ModelEntry> {
        self.models.iter().find(|m| m.id == id)
    }
}

/// Kiểm SHA-256 của một file đã tải.
pub fn verify_sha256(path: &Path, expected_hex: &str) -> anyhow::Result<bool> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    let got = hex::encode(hasher.finalize());
    Ok(got.eq_ignore_ascii_case(expected_hex))
}

/// Đường dẫn file model trong thư mục dữ liệu.
pub fn model_path(models_dir: &Path, f: &ModelFile) -> PathBuf {
    models_dir.join(&f.file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn sha256_dung_va_sai() {
        let mut tmp = std::env::temp_dir();
        tmp.push(format!("bio-test-{}.bin", std::process::id()));
        {
            let mut f = std::fs::File::create(&tmp).unwrap();
            f.write_all(b"hello").unwrap();
        }
        // sha256("hello")
        let good = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(verify_sha256(&tmp, good).unwrap());
        assert!(!verify_sha256(&tmp, &"0".repeat(64)).unwrap());
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn manifest_parse() {
        let json = r#"{"models":[{"id":"m1","kind":"asr","display_name":"Whisper small.en",
            "license":"MIT","files":[{"file":"a.bin","url":"https://x/a","sha256":"ab","bytes":10}]}]}"#;
        let m: Manifest = serde_json::from_str(json).unwrap();
        assert_eq!(m.models.len(), 1);
        assert_eq!(m.get("m1").unwrap().kind, ModelKind::Asr);
    }
}
