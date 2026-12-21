//! Bộ đệm bản ghi: giữ các đoạn đã chốt + đoạn đang hiện (partial).

use crate::Segment;

#[derive(Debug, Default)]
pub struct Transcript {
    finalized: Vec<Segment>,
}

impl Transcript {
    pub fn new() -> Self {
        Self::default()
    }

    /// Thêm một đoạn đã chốt.
    pub fn push(&mut self, seg: Segment) {
        self.finalized.push(seg);
    }

    pub fn segments(&self) -> &[Segment] {
        &self.finalized
    }

    pub fn is_empty(&self) -> bool {
        self.finalized.is_empty()
    }

    pub fn len(&self) -> usize {
        self.finalized.len()
    }

    pub fn clear(&mut self) {
        self.finalized.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_va_doc() {
        let mut t = Transcript::new();
        assert!(t.is_empty());
        t.push(Segment {
            start_ms: 0,
            end_ms: 10,
            en: "a".into(),
            vi: "b".into(),
        });
        assert_eq!(t.len(), 1);
        assert_eq!(t.segments()[0].vi, "b");
    }
}
