//! 从用户正在看的切分取按键区间。双拼和混拼走解码器的映射，保留同边界的多韵读法。

use std::sync::Arc;

use super::Session;
use crate::engine::decoded::EngineDecoded;
use crate::{CandidateKind, Engine, Query, Segmentation, sentence};

impl Engine {
    pub(super) fn per_char_session(&self, q: &Query) -> Option<Session> {
        let keys = self.composition.text();
        if q.text != keys
            || !q.tail.is_empty()
            || !q.rest.is_empty()
            || q.per_char.is_some()
            || q.cursor != keys.len()
        {
            return None;
        }
        let segmentation = q.segmentations.get(q.spelled)?.clone();
        let n = segmentation.syllables.len();
        if n == 0 {
            return None;
        }
        let lead = q.candidates.items.first();
        if lead.is_some_and(|c| {
            matches!(c.kind, CandidateKind::English | CandidateKind::Code)
                || (c.kind == CandidateKind::Sentence && !c.text.chars().all(sentence::is_han))
        }) {
            return None;
        }
        let mut initial = Vec::new();
        for candidate in &q.candidates.items {
            if matches!(
                candidate.kind,
                CandidateKind::Chinese | CandidateKind::Sentence
            ) && candidate.syllables.len() == n
                && candidate.text.chars().count() == n
                && candidate.text.chars().all(sentence::is_han)
                && !candidate.is_misreading()
            {
                let mut c = candidate.clone();
                if let Some(original) = self.traditional.restore(&c.text) {
                    c.text = original;
                }
                initial.push(c);
            }
        }
        // 残缺音节必须有整段读音作证，不能把英文尾串截掉再按拼音筛。
        if segmentation.syllables.iter().any(|s| !s.complete)
            && !initial.iter().any(|c| {
                segmentation
                    .patterns()
                    .iter()
                    .zip(&c.syllables)
                    .all(|(p, s)| p.accepts(s))
            })
        {
            return None;
        }
        let corrected = q.correction.as_ref().map_or(keys, |c| c.corrected.as_str());
        let mut readings = Vec::new();
        let mut tones = Vec::new();
        let mut key_ends = if q.decoded_keys {
            let variants = self.decode_readings(corrected);
            let decoded = variants.iter().find(|d| {
                d.tail().is_empty() && d.segmentation().as_ref() == Some(&segmentation)
            })?;
            let ends = decoded_ends(decoded, &segmentation);
            tones = decoded.tones();
            for d in &variants {
                if d.tail().is_empty()
                    && let Some(alt) = d.segmentation()
                    && alt != segmentation
                    && decoded_ends(d, &alt) == ends
                {
                    readings.push(alt);
                }
            }
            ends
        } else {
            let mut pos = 0;
            let mut ends = Vec::with_capacity(n);
            for s in &segmentation.syllables {
                pos += s.text.len();
                while corrected.as_bytes().get(pos) == Some(&b'\'') {
                    pos += 1;
                }
                ends.push(pos);
            }
            ends
        };
        if let Some(c) = &q.correction {
            for end in &mut key_ends {
                *end = c.edit.to_original(*end);
            }
        }
        if key_ends.last() != Some(&keys.len())
            || key_ends[0] == 0
            || key_ends.windows(2).any(|p| p[0] >= p[1])
        {
            return None;
        }
        Some(Session {
            segmentation,
            readings,
            key_ends,
            tones,
            correction: q.correction.clone(),
            preview: initial.first().map(|c| c.text.clone()),
            initial,
            codes: vec![String::new()],
            locks: vec![None; n],
            manual: vec![false; n],
            active: 0,
            pointed: false,
            at_end: false,
            revision: Arc::new(()),
            last: Default::default(),
        })
    }
}

fn decoded_ends(decoded: &EngineDecoded, seg: &Segmentation) -> Vec<usize> {
    let mut letters = 0;
    seg.syllables
        .iter()
        .enumerate()
        .map(|(i, s)| {
            letters += s.text.len();
            decoded.keys_for(letters + i)
        })
        .collect()
}
