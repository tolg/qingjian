//! 固定音节的受限整句查询。纠正用的单字独立取词，不受整句束宽和零词频剪枝影响。

use std::collections::HashSet;
use std::time::Instant;

use super::choice::Choice;
use super::{PerCharFrame, Session};
use crate::engine::Learner;
use crate::{Candidate, CandidateKind, Engine, Query, sentence};

/// 首页给改字留位置，整句备选优先展示活动字不同的路径。
const SENTENCES: usize = 4;

impl Engine {
    pub(in crate::engine) fn query_per_char(&self, s: &Session) -> Query {
        let start = Instant::now();
        let n = s.locks.len();
        let mut q = Query {
            text: self.composition.text().to_owned(),
            cursor: self.composition.cursor(),
            held: self.held_text(),
            segmentations: vec![s.segmentation.clone()],
            correction: s.correction.clone(),
            decoded_keys: self.shuangpin.is_some() || self.zhuyin,
            shuangpin_raw_preedit: self.shuangpin.is_some() && self.shuangpin_raw_preedit,
            shuangpin_raw_window: self.shuangpin.is_some() && self.shuangpin_raw_window,
            ..Query::default()
        };
        let mut seen = HashSet::new();
        let items = &mut q.candidates.items;
        let mut paths = Vec::new();
        let prefixes: Vec<_> = (0..n)
            .map(|i| {
                s.codes
                    .get(i)
                    .filter(|c| !c.is_empty() && s.locks[i].is_none())
                    .map(String::as_str)
            })
            .collect();
        let patterns = s.segmentation.patterns();
        let expanded = self.fuzzy.expand(&patterns);
        let positions = expanded.positions();
        let matches = |word: &str, syllables: &[String]| {
            syllables.len() == n
                && word.chars().count() == n
                && word.chars().enumerate().all(|(i, ch)| {
                    sentence::is_han(ch)
                        && s.locks[i].as_ref().is_none_or(|(lock, _)| ch == *lock)
                        && prefixes[i].is_none_or(|p| {
                            self.matching_code(ch.encode_utf8(&mut [0; 4]), p).is_some()
                        })
                        && (positions[i].iter().any(|p| p.accepts(&syllables[i]))
                            || s.readings
                                .iter()
                                .any(|r| r.patterns()[i].accepts(&syllables[i])))
                })
        };
        // 未输入任何条件时保留原来的整句顺序。跳过空位后只有符合锁字的原候选能留下。
        if !s.corrected() {
            for c in &s.initial {
                if matches(&c.text, &c.syllables)
                    && !self.is_blocked(&c.text)
                    && seen.insert(c.text.clone())
                {
                    items.push(c.clone());
                    if n > 1 && items.len() >= SENTENCES {
                        break;
                    }
                }
            }
        }
        if n > 1 && items.len() < SENTENCES {
            paths =
                self.constrained_paths(&patterns, &prefixes, &s.locks, &s.tones, &s.readings, 12);
            let lead = paths.first().and_then(|p| p.text.chars().nth(s.active));
            if let Some(alt) = paths
                .iter()
                .position(|p| p.text.chars().nth(s.active) != lead)
            {
                paths[1..=alt].rotate_right(1);
            }
            for path in &paths {
                if !matches(&path.text, &path.syllables)
                    || self.is_blocked(&path.text)
                    || !seen.insert(path.text.clone())
                {
                    continue;
                }
                let kind = if path.word_count() == 1 {
                    CandidateKind::Chinese
                } else {
                    CandidateKind::Sentence
                };
                items.push(Self::per_char_candidate(
                    &path.text,
                    path.syllables.clone(),
                    kind,
                ));
                if items.len() == SENTENCES {
                    break;
                }
            }
        }
        let whole = items.len();
        let position = |i: usize| {
            let mut pos = positions[i].clone();
            for r in &s.readings {
                let alt = r.patterns()[i];
                if !pos.contains(&alt) {
                    pos.push(alt);
                }
            }
            pos
        };
        let prefix = &s.codes[s.active];
        let mut singles = self.lookup_exact_all(&[position(s.active)]);
        singles.retain(|m| {
            m.text.chars().count() == 1
                && m.text.chars().all(sentence::is_han)
                && !self.is_blocked(m.text)
                && (prefix.is_empty() || self.matching_code(m.text, prefix).is_some())
        });
        singles
            .sort_by_cached_key(|m| std::cmp::Reverse((self.learner.weight(m.text), m.frequency)));
        for hit in singles {
            if seen.insert(hit.text.to_owned()) {
                items.push(Self::per_char_candidate(
                    hit.text,
                    hit.syllables().map(str::to_owned).collect(),
                    CandidateKind::Chinese,
                ));
            }
        }
        // 只在整句失败时定位冲突。移动光标后也要指出原先输错的那一格。
        let error = (items.is_empty() || (n > 1 && whole == 0)).then(|| {
            prefixes
                .iter()
                .enumerate()
                .find_map(|(i, prefix)| {
                    let code = (*prefix)?;
                    let found = if i == s.active {
                        !items.is_empty()
                    } else {
                        self.lookup_exact_all(&[position(i)]).iter().any(|m| {
                            m.text.chars().count() == 1
                                && !self.is_blocked(m.text)
                                && self.matching_code(m.text, code).is_some()
                        })
                    };
                    (!found).then_some(i)
                })
                .unwrap_or(s.active)
        });
        let choices = items
            .iter_mut()
            .enumerate()
            .map(|(i, c)| {
                // 原候选和新路径共用同一规则。单音节的单字可以直接上屏，也能按码筛选。
                let replace = n > 1 && i >= whole;
                c.aux_code = if self.aux_show && (replace || n == 1) {
                    self.matching_code(&c.text, prefix)
                        .map(|code| code.into_owned())
                } else {
                    None
                };
                Choice {
                    display: c.text.clone(),
                    original: c.text.clone(),
                    kind: c.kind,
                    syllables: c.syllables.clone(),
                    words: paths
                        .iter()
                        .find(|p| p.text == c.text && p.syllables == c.syllables)
                        .map(|p| p.words.clone())
                        .unwrap_or_default(),
                    replace,
                }
            })
            .collect::<Vec<_>>();
        q.per_char = Some(PerCharFrame {
            active: s.active,
            pointed: s.pointed,
            codes: s.codes.clone(),
            locks: s
                .locks
                .iter()
                .map(|l| l.as_ref().map(|(ch, _)| *ch))
                .collect(),
            key_ends: s.key_ends.clone(),
            fallback: if error.is_some() {
                self.per_char_fallback(s)
            } else {
                Vec::new()
            },
            error,
            at_end: s.at_end,
            revision: s.revision.clone(),
            choices: choices.into(),
        });
        q.timings.lookup = start.elapsed();
        q
    }

    fn per_char_candidate(text: &str, syllables: Vec<String>, kind: CandidateKind) -> Candidate {
        Candidate {
            text: text.to_owned(),
            syllables,
            kind,
            aux_code: None,
            reading: None,
            translation: None,
            comment: None,
            misreading: Vec::new(),
        }
    }

    pub(in crate::engine) fn remember_per_char(&self, q: &mut Query) {
        if let (Some(s), Some(f)) = (&self.per_char, &mut q.per_char) {
            for (choice, item) in std::sync::Arc::make_mut(&mut f.choices)
                .iter_mut()
                .zip(&q.candidates.items)
            {
                choice.display.clone_from(&item.text);
            }
            *s.last.borrow_mut() = Some(f.clone());
        }
    }
}
