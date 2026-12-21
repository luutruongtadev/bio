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
}
