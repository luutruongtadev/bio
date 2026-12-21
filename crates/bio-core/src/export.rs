//! Xuất bản ghi song ngữ ra SRT và Markdown.

use crate::Segment;
use std::fmt::Write as _;

/// Định dạng mốc thời gian SRT: HH:MM:SS,mmm
fn srt_time(ms: u64) -> String {
    let h = ms / 3_600_000;
    let m = (ms % 3_600_000) / 60_000;
    let s = (ms % 60_000) / 1000;
    let milli = ms % 1000;
    format!("{h:02}:{m:02}:{s:02},{milli:03}")
}

/// Xuất SRT. `bilingual = true` thì mỗi mục có 2 dòng (Anh rồi Việt),
/// ngược lại chỉ có tiếng Việt.
pub fn to_srt(segments: &[Segment], bilingual: bool) -> String {
    let mut out = String::new();
    for (i, seg) in segments.iter().enumerate() {
        let _ = writeln!(out, "{}", i + 1);
        let _ = writeln!(
            out,
            "{} --> {}",
            srt_time(seg.start_ms),
            srt_time(seg.end_ms)
        );
        if bilingual && !seg.en.is_empty() {
            let _ = writeln!(out, "{}", seg.en.trim());
        }
        let _ = writeln!(out, "{}", seg.vi.trim());
        out.push('\n');
    }
    out
}

/// Xuất Markdown dạng bảng song ngữ.
pub fn to_markdown(segments: &[Segment], title: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# {title}\n");
    let _ = writeln!(out, "| Thời điểm | Tiếng Anh | Tiếng Việt |");
    let _ = writeln!(out, "|---|---|---|");
    for seg in segments {
        let t = srt_time(seg.start_ms);
        let en = seg.en.trim().replace('|', "\\|");
        let vi = seg.vi.trim().replace('|', "\\|");
        let _ = writeln!(out, "| {t} | {en} | {vi} |");
    }
    out
}

/// Tên phiên dạng `hop-YYYYMMDD-HHMMSS` (giờ UTC) từ số giây Unix.
pub fn session_name(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    // Thuật toán civil_from_days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "hop-{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Lưu một phiên nghe ra hai file trong `dir`: `<ten>.srt` (song ngữ) và `<ten>.md`.
/// Trả về đường dẫn hai file. Không làm gì nếu không có đoạn nào.
pub fn save_session(
    dir: &std::path::Path,
    name: &str,
    segments: &[Segment],
) -> std::io::Result<Option<(std::path::PathBuf, std::path::PathBuf)>> {
    if segments.is_empty() {
        return Ok(None);
    }
    std::fs::create_dir_all(dir)?;
    let srt = dir.join(format!("{name}.srt"));
    let md = dir.join(format!("{name}.md"));
    std::fs::write(&srt, to_srt(segments, true))?;
    std::fs::write(
        &md,
        to_markdown(segments, &format!("Bản ghi cuộc họp — {name}")),
    )?;
    Ok(Some((srt, md)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Segment> {
        vec![
            Segment {
                start_ms: 0,
                end_ms: 1500,
                en: "Hello everyone.".into(),
                vi: "Chào mọi người.".into(),
            },
            Segment {
                start_ms: 1500,
                end_ms: 3200,
                en: "Let's start.".into(),
                vi: "Bắt đầu nào.".into(),
            },
        ]
    }

    #[test]
    fn srt_chi_tieng_viet() {
        let s = to_srt(&sample(), false);
        assert!(s.contains("00:00:00,000 --> 00:00:01,500"));
        assert!(s.contains("Chào mọi người."));
        assert!(!s.contains("Hello everyone."));
    }

    #[test]
    fn srt_song_ngu() {
        let s = to_srt(&sample(), true);
        assert!(s.contains("Hello everyone."));
        assert!(s.contains("Chào mọi người."));
    }

    #[test]
    fn markdown_co_bang() {
        let m = to_markdown(&sample(), "Cuộc họp thử");
        assert!(m.contains("# Cuộc họp thử"));
        assert!(m.contains("| Tiếng Anh | Tiếng Việt |"));
        assert!(m.contains("Bắt đầu nào."));
    }

    #[test]
    fn markdown_escape_pipe() {
        let segs = vec![Segment {
            start_ms: 0,
            end_ms: 100,
            en: "a|b".into(),
            vi: "c|d".into(),
        }];
        let m = to_markdown(&segs, "t");
        assert!(m.contains("a\\|b"));
        assert!(m.contains("c\\|d"));
    }

    #[test]
    fn luu_phien_ra_srt_va_md() {
        let dir = std::env::temp_dir().join(format!("bio-save-{}", std::process::id()));
        let (srt, md) = save_session(&dir, "hop-thu", &sample()).unwrap().unwrap();
        assert!(std::fs::read_to_string(&srt)
            .unwrap()
            .contains("Hello everyone."));
        assert!(std::fs::read_to_string(&md)
            .unwrap()
            .contains("Chào mọi người."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn phien_rong_khong_tao_file() {
        let dir = std::env::temp_dir().join(format!("bio-empty-{}", std::process::id()));
        assert!(save_session(&dir, "x", &[]).unwrap().is_none());
        assert!(!dir.exists());
    }

    #[test]
    fn ten_phien_theo_ngay_gio() {
        assert_eq!(session_name(0), "hop-19700101-000000");
        // 2026-12-21 19:18:11 UTC
        assert_eq!(session_name(1_797_880_691), "hop-20261221-191811");
        // Ngày nhuận 2024-02-29 12:00:00 UTC
        assert_eq!(session_name(1_709_208_000), "hop-20240229-120000");
    }
}
