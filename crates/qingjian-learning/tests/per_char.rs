//! 在独立的真实学习器里验证逐字补形只产生一次可撤回的整段学习。

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use qingjian_core::{AuxCodeMode, Engine, ShuangpinScheme};
use qingjian_dictionary::{AuxCodeTable, Dictionary};
use qingjian_learning::FrequencyLearner;

const KEYS: &str = "uiuiuiuiui;nh;pzh;pn;pzp;szhp";
const PHRASE: &str = "施氏食狮史";
const READING: &str = "shishishishishi";

fn engine(learner: FrequencyLearner) -> Engine {
    let dict = Dictionary::parse(
        "施\tshi\t70\n氏\tshi\t60\n是\tshi\t1000\n食\tshi\t100\n狮\tshi\t90\n史\tshi\t80\n",
    )
    .unwrap();
    let codes =
        AuxCodeTable::parse("施\tnhzpz\n氏\tpzhz\n食\tpnnzn\n狮\tpzpss\n史\tszhpn\n是\tr\n")
            .unwrap();
    let mut e = Engine::new(dict)
        .with_learner(Box::new(learner))
        .with_aux_codes(vec![Arc::new(codes)]);
    e.set_shuangpin(Some(ShuangpinScheme::Xiaohe));
    e.set_aux_mode(AuxCodeMode::TriggerPerChar);
    e.set_aux_enabled(true);
    e
}

fn feed(e: &mut Engine, input: &str) {
    for ch in input.chars() {
        if !e.handle_aux_key(ch, None, None) {
            e.push(ch);
        }
    }
}

fn accept(e: &mut Engine) -> String {
    let q = e.query().unwrap();
    e.commit_presented(Some(&q), &q.candidates.items[0])
}

#[test]
fn per_char_learns_once_and_reloads_under_both_layouts() {
    let dir = std::env::temp_dir().join(format!(
        "qingjian-per-char-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("frequency.tsv");
    let mut e = engine(FrequencyLearner::from_path(&path).unwrap());
    feed(&mut e, KEYS);
    assert_eq!(accept(&mut e), PHRASE);
    assert_eq!(e.learner().choice_weight(READING, PHRASE), 1);
    assert_eq!(e.learner().choice_weight(KEYS, PHRASE), 0);
    assert_eq!(e.learner().weight(PHRASE), 1);
    assert!(e.learner().has_user_word(PHRASE));
    e.finish_learning();
    drop(e);
    let mut e = engine(FrequencyLearner::from_path(&path).unwrap());
    for (scheme, keys) in [
        (Some(ShuangpinScheme::Xiaohe), "uiuiuiuiui"),
        (None, READING),
    ] {
        e.break_chain();
        e.set_shuangpin(scheme);
        e.set_input(keys);
        assert_eq!(e.query().unwrap().candidates.items[0].text, PHRASE);
    }
    drop(e);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn per_char_privacy_and_learning_switches() {
    for private in [true, false] {
        let mut e = engine(FrequencyLearner::default());
        e.set_learning(private);
        e.set_private(private);
        feed(&mut e, KEYS);
        assert_eq!(accept(&mut e), PHRASE);
        assert!(!e.learner().has_user_word(PHRASE));
        assert_eq!(e.learner().choice_weight(READING, PHRASE), 0);
    }
}

#[test]
fn per_char_retracts_the_phrase_after_retyping() {
    let mut e = engine(FrequencyLearner::default());
    feed(&mut e, KEYS);
    assert_eq!(accept(&mut e), PHRASE);
    for _ in PHRASE.chars() {
        e.note_backspace();
    }
    feed(&mut e, "uiuiuiuiui;nh;pzh;r;pzp;szhp");
    assert_eq!(accept(&mut e), "施氏是狮史");
    assert!(!e.learner().has_user_word(PHRASE));
    assert_eq!(e.learner().choice_weight(READING, PHRASE), 0);
    assert_eq!(e.learner().weight(PHRASE), 0);
}

#[test]
fn per_char_empty_skips_and_deleted_codes_do_not_teach() {
    for keys in ["uiuiui;;;", "uiuiui;n"] {
        let mut e = engine(FrequencyLearner::default());
        feed(&mut e, keys);
        if keys.ends_with('n') {
            e.backspace(false);
        }
        let result = accept(&mut e);
        assert!(!result.is_empty());
        assert!(!e.learner().has_user_word(&result));
    }
}

#[test]
fn per_char_respects_length_limit_and_held_prefix() {
    for n in [20, 21] {
        let mut e = engine(FrequencyLearner::default());
        feed(&mut e, &("ui".repeat(n) + &";nh".repeat(n)));
        let result = accept(&mut e);
        assert_eq!(result, "施".repeat(n));
        assert_eq!(e.learner().has_user_word(&result), n == 20);
    }
    let mut e = engine(FrequencyLearner::default());
    e.set_hold_selections(true);
    e.set_input("uiuiuiuiui");
    let q = e.query().unwrap();
    let first = q.candidates.items.iter().find(|c| c.text == "施").unwrap();
    assert!(e.commit(first).is_empty());
    feed(&mut e, ";pzh;pn;pzp;szhp");
    assert_eq!(accept(&mut e), PHRASE);
    assert_eq!(e.learner().choice_weight(READING, PHRASE), 1);
}

#[test]
fn per_char_editing_original_keys_after_a_selection_cancels_phrase_learning() {
    let mut e = engine(FrequencyLearner::default());
    e.set_hold_selections(true);
    e.set_input("uiuiuiuiui");
    let q = e.query().unwrap();
    let first = q.candidates.items.iter().find(|c| c.text == "施").unwrap();
    assert!(e.commit(first).is_empty());
    e.move_cursor_left();
    e.backspace(false);
    e.push('u');
    e.move_cursor_end();
    feed(&mut e, ";pzh;pn;pzp;szhp");
    assert_eq!(accept(&mut e), PHRASE);
    assert!(!e.learner().has_user_word(PHRASE));
}
