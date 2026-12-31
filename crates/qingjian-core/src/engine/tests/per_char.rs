//! 引导键逐字补形的按键序列。码表刻意有重码、缺码和仅出现在词里的字。

use std::sync::Arc;

use qingjian_dictionary::{AuxCodeTable, Dictionary};

use crate::{AuxCodeMode, Engine, shuangpin::Scheme};

const DICT: &str = "施氏是狮史\tshi shi shi shi shi\t50000\n石狮\tshi shi\t250\n石\tshi\t50\n狮\tshi\t100\n施\tshi\t70\n氏\tshi\t60\n是\tshi\t1000\n食\tshi\t100\n使\tshi\t130\n史\tshi\t80\n屎\tshi\t0\n";
const CODES: &str = "石\ty\n石狮\tyq\n狮\tq\n施\tnhzpz\n氏\tpzhz\n食\tpnnzn\n食\trl\n使\trl\n狮\tpzpss\n史\tszhpn\n屎\tum\n";

fn engine() -> Engine {
    let mut e = Engine::new(Dictionary::parse(DICT).unwrap())
        .with_aux_codes(vec![Arc::new(AuxCodeTable::parse(CODES).unwrap())]);
    e.set_shuangpin(Some(Scheme::Xiaohe));
    e.set_aux_enabled(true);
    e.set_aux_mode(AuxCodeMode::TriggerPerChar);
    e
}

fn feed(e: &mut Engine, keys: &str) {
    for key in keys.chars() {
        if !e.handle_aux_key(key, None, None) {
            e.push(key);
        }
    }
}

#[test]
fn each_prefix_stays_in_its_slot() {
    let mut e = engine();
    feed(&mut e, "uiui;yq");
    assert!(e.query().unwrap().candidates.items.is_empty());
    e.backspace(false);
    feed(&mut e, ";q");
    assert_eq!(e.query().unwrap().candidates.items[0].text, "石狮");
    e.clear();
    e.set_aux_mode(AuxCodeMode::Trigger);
    feed(&mut e, "uiui;y;q");
    assert_eq!(e.aux_code(), "yq");
    assert_eq!(e.query().unwrap().candidates.items[0].text, "石狮");
}

#[test]
fn full_and_mixed_strokes() {
    for codes in [";nh;pz;pn;pzp;szhp", ";nhzpz;pzhz;pnnzn;pzpss;szhpn"] {
        let mut e = engine();
        feed(&mut e, "uiuiuiuiui");
        feed(&mut e, codes);
        let q = e.query().unwrap();
        let target = q
            .candidates
            .items
            .iter()
            .find(|c| c.text == "施氏食狮史")
            .unwrap();
        if codes.contains("nhzpz") {
            assert_eq!(q.candidates.items[0].text, target.text);
        }
        assert_eq!(e.commit(target), "施氏食狮史");
        assert!(e.composition().is_empty());
        assert!(!e.in_aux());
    }
}

#[test]
fn skip_locks_the_displayed_character_and_local_choice_never_commits() {
    let mut e = engine();
    feed(&mut e, "uiuiuiuiui;;;rl");
    let q = e.query().unwrap();
    let state = q.per_char.as_ref().unwrap();
    assert_eq!(state.locks, [Some('施'), Some('氏'), None, None, None]);
    let food = q.candidates.items.iter().find(|c| c.text == "食").unwrap();
    assert!(e.commit(food).is_empty());
    assert_eq!(e.composition().text(), "uiuiuiuiui");
    let q = e.query().unwrap();
    assert_eq!(q.per_char.unwrap().active, 3);
    assert!(
        q.candidates
            .items
            .iter()
            .filter(|c| c.syllables.len() == 5)
            .all(|c| c.text.starts_with("施氏食"))
    );
    feed(&mut e, "q;s");
    assert_eq!(e.query().unwrap().candidates.items[0].text, "施氏食狮史");
}

#[test]
fn editing_an_earlier_empty_slot_never_shifts_the_tail() {
    let mut e = engine();
    feed(&mut e, "uiuiui;;;rl");
    e.move_cursor_left();
    feed(&mut e, "z");
    e.backspace(false);
    e.backspace(false);
    let state = e.query().unwrap().per_char.unwrap();
    assert_eq!(state.active, 0);
    assert_eq!(state.codes, ["", "", "rl"]);
    e.move_cursor_end();
    assert_eq!(e.aux_code(), "rl");
    for _ in 0..5 {
        e.backspace(false);
    }
    assert!(!e.in_aux());
    assert_eq!(e.composition().text(), "uiuiui");
}

#[test]
fn empty_result_can_still_lock_a_zero_frequency_character() {
    let mut e = engine();
    feed(&mut e, "uiuiuiuiuiuiuiui;;;;;;;;um;");
    let q = e.query().unwrap();
    assert_eq!(q.per_char.as_ref().unwrap().active, 7);
    let rare = q.candidates.items.iter().find(|c| c.text == "屎").unwrap();
    assert!(e.commit(rare).is_empty());
    let q = e.query().unwrap();
    assert_eq!(q.candidates.items[0].text.chars().count(), 8);
    assert!(q.candidates.items[0].text.ends_with('屎'));
    assert!(!e.composition().is_empty());
}

#[test]
fn explicit_boundaries_and_semicolon_final_take_priority() {
    let mut e = Engine::new(
        Dictionary::parse("先\txian\t9000\n西\txi\t20\n安\tan\t20\n行\txing\t100\n").unwrap(),
    )
    .with_aux_codes(vec![Arc::new(
        AuxCodeTable::parse("先\taa\n西\tx\n安\tb\n行\tch\n").unwrap(),
    )]);
    e.set_aux_mode(AuxCodeMode::TriggerPerChar);
    e.set_aux_enabled(true);
    for (input, ends) in [("xian;a", vec![4]), ("xi'an;x;b", vec![3, 5])] {
        e.clear();
        feed(&mut e, input);
        let q = e.query().unwrap();
        assert_eq!(q.per_char.as_ref().unwrap().key_ends, ends);
        assert!(q.per_char.unwrap().has_sentence());
    }
    e.clear();
    e.set_shuangpin(Some(Scheme::Microsoft));
    feed(&mut e, "x;;c");
    assert_eq!(e.composition().text(), "x;");
    let q = e.query().unwrap();
    assert_eq!(q.per_char.unwrap().codes, ["c"]);
    assert_eq!(e.commit(&q.candidates.items[0]), "行");
}

#[test]
fn single_key_codes_can_still_trigger_whole_word_filtering() {
    let mut e = engine();
    e.set_aux_codes(vec![Arc::new(
        AuxCodeTable::parse("石\ty\n狮\tq\n石狮\tyq\n").unwrap(),
    )]);
    feed(&mut e, "uiui");
    assert!(!e.handle_aux_key(';', None, None));
    assert!(!e.in_aux());
    assert_eq!(e.composition().text(), "uiui");
    e.set_aux_mode(AuxCodeMode::Trigger);
    assert!(e.handle_aux_key(';', None, None));
    assert!(e.push_aux_code('y'));
    assert!(e.push_aux_code('q'));
    assert_eq!(e.query().unwrap().candidates.items[0].text, "石狮");
}

#[test]
fn word_only_table_invalid_alignment_and_non_end_cursor_fall_back() {
    let mut e = engine();
    feed(&mut e, "uiui");
    e.move_cursor_left();
    assert!(!e.handle_aux_key(';', None, None));
    e.move_cursor_end();
    let mut stale = e.query().unwrap();
    stale.tail = "abc".into();
    assert!(!e.handle_aux_key(';', Some(&stale), None));
    e.set_aux_codes(vec![Arc::new(AuxCodeTable::parse("石狮\tyq\n").unwrap())]);
    assert!(!e.handle_aux_key(';', None, None));
    assert_eq!(e.composition().text(), "uiui");
}

#[test]
fn changing_filters_or_clearing_rejects_old_frames_and_preserves_keys() {
    let mut e = engine();
    feed(&mut e, "uiui;y;q");
    let q = e.query().unwrap();
    let old = &q.candidates.items[0];
    e.set_rescoring_context(Some("前文".into()));
    assert_eq!(e.commit_presented(Some(&q), old), "");
    let q = e.query().unwrap();
    e.set_blocked_words(vec![crate::BlockedWord::containing("狮").unwrap()]);
    assert_eq!(e.commit_presented(Some(&q), old), "");
    assert!(!e.query().unwrap().per_char.unwrap().has_sentence());
    e.set_aux_enabled(false);
    assert!(!e.in_aux());
    assert_eq!(e.commit_presented(Some(&q), old), "");
    assert_eq!(e.composition().text(), "uiui");
    e.set_aux_enabled(true);
    feed(&mut e, ";y");
    let next = e.query().unwrap();
    e.set_aux_mode(AuxCodeMode::Direct);
    assert_eq!(
        e.commit_presented(Some(&next), &next.candidates.items[0]),
        ""
    );
    assert!(!e.in_aux());
}

#[test]
fn long_prefix_is_reversible_and_the_error_follows_its_position() {
    let mut e = engine();
    e.set_aux_keep_empty(false);
    feed(&mut e, "uiui;y");
    feed(&mut e, &"z".repeat(512));
    assert!(e.query().unwrap().candidates.items.is_empty());
    feed(&mut e, ";q");
    let frame = e.query().unwrap().per_char.unwrap();
    assert_eq!((frame.active, frame.error), (1, Some(0)));
    e.move_cursor_home();
    for _ in 0..513 {
        e.backspace(false);
    }
    assert_eq!(e.query().unwrap().per_char.unwrap().codes, ["", "q"]);
    e.clear_aux();
    feed(&mut e, ";y");
    e.backspace(false);
    assert!(!e.in_aux());
    assert_eq!(e.composition().text(), "uiui");
}

#[test]
fn log_preserves_actual_trigger_empty_slots_and_single_commit() {
    use super::{InputLogEntry, MemoryLogger};
    use std::sync::Mutex;
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut e = engine().with_input_logger(Box::new(MemoryLogger(log.clone())));
    e.set_aux_code_key('/', ('-', '='));
    feed(&mut e, "uiuiuiuiui///rl");
    let q = e.query().unwrap();
    let food = q.candidates.items.iter().find(|c| c.text == "食").unwrap();
    assert_eq!(e.commit_presented(Some(&q), food), "");
    assert!(log.lock().unwrap().is_empty());
    let q = e.query().unwrap();
    assert!(
        !e.commit_presented(Some(&q), &q.candidates.items[0])
            .is_empty()
    );
    let log = log.lock().unwrap();
    let [InputLogEntry::Commit(commit)] = log.as_slice() else {
        panic!("expected one commit")
    };
    assert_eq!(commit.keys, "uiuiuiuiui///rl/");
    assert_eq!(commit.scope, "uiuiuiuiui");
    assert_eq!(commit.pinyin, "shi'shi'shi'shi'shi");
}

#[test]
fn eight_custom_codes_stay_independent_when_revisiting_repeated_characters() {
    let dict = Dictionary::parse("适\tshi\t80\n时\tshi\t90\n石\tshi\t70\n狮\tshi\t100\n试\tshi\t7\n施\tshi\t99\n屎\tshi\t0\n").unwrap();
    let codes =
        AuxCodeTable::parse("适\tiu\n时\trc\n石\tyk\n狮\tqu\n试\tyu\n施\tfy\n屎\tum\n").unwrap();
    let mut e = Engine::new(dict).with_aux_codes(vec![Arc::new(codes)]);
    e.set_shuangpin(Some(Scheme::Xiaohe));
    e.set_aux_enabled(true);
    e.set_aux_mode(AuxCodeMode::TriggerPerChar);
    feed(&mut e, "uiuiuiuiuiuiuiui;iu;rc;yk;qu;yu;yu;fy;um");
    let q = e.query().unwrap();
    let rare = q.candidates.items.iter().find(|c| c.text == "屎").unwrap();
    assert_eq!(e.commit(rare), "");
    e.move_cursor_left();
    e.move_cursor_left();
    e.backspace(false);
    feed(&mut e, "k");
    assert_eq!(
        e.query().unwrap().candidates.items[0].text,
        "适时石狮试石施屎"
    );
    e.backspace(false);
    feed(&mut e, "u");
    let q = e.query().unwrap();
    let f = q.per_char.as_ref().unwrap();
    assert_eq!(f.codes, ["iu", "rc", "yk", "qu", "yu", "yu", "fy", "um"]);
    assert_eq!(f.locks[7], Some('屎'));
    assert_eq!(
        e.commit_presented(Some(&q), &q.candidates.items[0]),
        "适时石狮试试施屎"
    );
}

#[test]
fn manual_choice_replaces_one_lock_and_rejects_the_previous_revision() {
    let mut e = engine();
    feed(&mut e, "uiui;rl");
    for (text, expected) in [("使", '使'), ("食", '食')] {
        let q = e.query().unwrap();
        let pick = q.candidates.items.iter().find(|c| c.text == text).unwrap();
        assert_eq!(e.commit_presented(Some(&q), pick), "");
        let locked = e.query().unwrap();
        assert_eq!(locked.per_char.unwrap().locks[0], Some(expected));
        assert!(locked.candidates.items[0].text.starts_with(expected));
        assert_eq!(e.commit_presented(Some(&q), pick), "");
        e.move_cursor_home();
    }
}

#[test]
fn traditional_output_keeps_simplified_locks() {
    let mut e = engine();
    e.set_traditional(crate::TraditionalVariant::Taiwan);
    feed(&mut e, "uiui;y;q");
    let q = e.query().unwrap();
    assert_eq!(q.candidates.items[0].text, "石獅");
    let lion = q.candidates.items.iter().find(|c| c.text == "獅").unwrap();
    assert_eq!(e.commit_presented(Some(&q), lion), "");
    let q = e.query().unwrap();
    assert_eq!(q.per_char.as_ref().unwrap().locks[1], Some('狮'));
    assert_eq!(e.commit_presented(Some(&q), &q.candidates.items[0]), "石獅");
}

#[test]
fn example_uses_real_codes_and_reports_missing_characters() {
    let e = engine();
    let keys = |target| crate::per_char_example("shi", target, e.shuangpin(), '/', e.aux_codes());
    assert_eq!(keys("施氏食狮史").unwrap(), "uiuiuiuiui/nh/pz/pn/pzp/szhp");
    assert_eq!(keys("食狮").unwrap(), "uiui/rl/q");
    assert_eq!(keys("是"), Err(crate::ExampleError::MissingCode('是')));
}

#[test]
fn aligned_abbreviations_corrections_and_fuzzy_readings_keep_the_original_keys() {
    let dict = Dictionary::parse("你好吗\tni hao ma\t5000\n你好\tni hao\t9000\n你\tni\t90000\n好\thao\t80000\n吗\tma\t70000\n状态\tzhuang tai\t50000\n").unwrap();
    let table = AuxCodeTable::parse("你\tni\n好\th\n吗\tm\n状\tz\n态\tt\n").unwrap();
    let mut e = Engine::new(dict).with_aux_codes(vec![Arc::new(table)]);
    e.set_aux_enabled(true);
    e.set_aux_mode(AuxCodeMode::TriggerPerChar);
    for (keys, word) in [
        ("nh;n;h", "你好"),
        ("nihooma;n;h;m", "你好吗"),
        ("zuangtai;z;t", "状态"),
    ] {
        if word == "状态" {
            e.set_fuzzy(crate::FuzzyRules::ALL);
        }
        feed(&mut e, keys);
        let query = e.query().unwrap();
        let f = query.per_char.as_ref().expect(keys);
        assert_eq!(f.locks.len(), word.chars().count());
        assert_eq!(query.candidates.items[0].text, word);
        assert_eq!(e.take_raw(), keys.split(';').next().unwrap());
        assert!(!e.in_aux());
    }
}

#[test]
fn explicit_highlight_pins_a_nonempty_slot_and_a_raw_preedit_keeps_its_caret() {
    let mut e = engine();
    e.set_shuangpin_raw_preedit(true);
    e.set_shuangpin_raw_window(true);
    feed(&mut e, "uiui;rl");
    let q = e.query().unwrap();
    let first = q.candidates.items[0].text.chars().next();
    let alt = q
        .candidates
        .items
        .iter()
        .find(|c| c.syllables.len() == 2 && c.text.chars().next() != first)
        .unwrap();
    assert!(e.handle_aux_key(';', Some(&q), Some(alt)));
    let q = e.query().unwrap();
    assert_eq!(
        q.per_char.as_ref().unwrap().locks[0],
        alt.text.chars().next()
    );
    assert!(q.marked_text().starts_with("uiui"));
    assert_eq!(q.marked_text().chars().nth(q.marked_cursor()), Some(']'));
    assert_eq!(q.window_segments(None).1, q.marked_cursor());
}

#[test]
fn contact_commit_is_neither_learned_nor_logged() {
    use super::{CountingLearner, MemoryLogger};
    use std::sync::Mutex;
    let log = Arc::new(Mutex::new(Vec::new()));
    let dict = Dictionary::parse("张\tzhang\t9000\n伟\twei\t5000\n").unwrap();
    let table = AuxCodeTable::parse("张\tzh\n伟\tw\n").unwrap();
    let mut e = Engine::new(dict)
        .with_aux_codes(vec![Arc::new(table)])
        .with_learner(Box::new(CountingLearner(Default::default())))
        .with_input_logger(Box::new(MemoryLogger(log.clone())));
    e.set_aux_enabled(true);
    e.set_aux_mode(AuxCodeMode::TriggerPerChar);
    e.set_contacts(&[crate::Contact {
        name: "张伟".into(),
        details: vec!["test@example.com".into()],
    }]);
    feed(&mut e, "zhangwei;z;w");
    let q = e.query().unwrap();
    assert_eq!(e.commit_presented(Some(&q), &q.candidates.items[0]), "张伟");
    assert!(log.lock().unwrap().is_empty());
    assert_eq!(e.learner().weight("张伟"), 0);
}

#[test]
fn a_miss_keeps_the_last_matching_sentence_visible_but_never_selectable() {
    let mut e = engine();
    e.set_shuangpin_raw_preedit(true);
    feed(&mut e, "uiuiuiui;nh;");
    let valid = e.query().unwrap();
    let lead = &valid.candidates.items[0];
    assert!(lead.text.starts_with('施'));
    let before = valid.marked_text();
    assert!(before.starts_with("uiuiuiui  2/4 施[nh] "));
    for code in ["z", "zz"] {
        feed(&mut e, "z");
        let q = e.query().unwrap();
        let expected = before.replace("[]", &format!("![{code}]"));
        assert_eq!(q.marked_text(), expected);
        assert_eq!(expected.chars().nth(q.marked_cursor()), Some(']'));
        let (parts, _) = q.window_segments(None);
        let window: String = parts.iter().map(|p| p.text.as_str()).collect();
        assert!(window.ends_with(expected.strip_prefix("uiuiuiui").unwrap()));
        assert_eq!(q.per_char.as_ref().unwrap().error, Some(1));
        assert!(q.candidates.items.is_empty());
        assert!(e.per_char_blocks_commit(None));
        assert!(e.commit_presented(Some(&valid), lead).is_empty());
        assert!(e.commit(lead).is_empty());
    }
    e.move_cursor_home();
    let q = e.query().unwrap();
    assert!(q.marked_text().contains("施[nh]"));
    assert_eq!(q.per_char.as_ref().unwrap().error, Some(1));
    assert!(!q.per_char.unwrap().has_sentence());
    e.move_cursor_end();
    e.backspace(false);
    e.backspace(false);
    let recovered = e.query().unwrap();
    assert_eq!(recovered.marked_text(), before);
    assert_eq!(e.commit_presented(Some(&recovered), lead), lead.text);
}

#[test]
fn a_miss_in_replay_keeps_the_filtered_sentence_in_the_output_script() {
    let mut e = engine();
    e.set_traditional(crate::TraditionalVariant::Taiwan);
    feed(&mut e, "uiui;q;z");
    let q = e.query().unwrap();
    assert!(q.marked_text().contains("2/2 獅[q] "));
    assert!(!q.per_char.unwrap().has_sentence());
}

#[test]
fn a_miss_without_any_aligned_sentence_uses_syllables_and_cannot_skip() {
    let mut e = engine();
    feed(&mut e, "uiui;z");
    let q = e.query().unwrap();
    assert!(!q.marked_text().contains('□'));
    e.set_blocked_words(
        DICT.lines()
            .map(|line| crate::BlockedWord::containing(line.split('\t').next().unwrap()).unwrap())
            .collect(),
    );
    let blocked = e.query().unwrap();
    assert!(blocked.marked_text().ends_with("1/2 shi![z] shi"));
    assert!(blocked.candidates.items.is_empty());
    e.backspace(false);
    let q = e.query().unwrap();
    assert!(e.handle_aux_key(';', Some(&q), None));
    assert_eq!(e.query().unwrap().per_char.unwrap().active, 0);
}

#[test]
fn point_at_an_unopened_character_then_edit_earlier_without_reordering_neighbors() {
    let mut e = engine();
    e.set_shuangpin_raw_preedit(true);
    feed(&mut e, "uiuiuiuiui;");
    let q = e.query().unwrap();
    assert!(q.marked_text().ends_with("施[] 氏 是 狮 史"));
    assert_eq!(
        q.per_char_targets(),
        [(16, 0), (20, 1), (22, 2), (24, 3), (26, 4)]
    );
    assert!(!e.focus_per_char(q.per_char.as_ref().unwrap(), 5));
    assert!(e.focus_per_char(q.per_char.as_ref().unwrap(), 2));
    assert!(!e.focus_per_char(q.per_char.as_ref().unwrap(), 3));
    let at_third = e.query().unwrap();
    assert!(at_third.marked_text().ends_with("3/5 施 氏 是[] 狮 史"));
    let food = at_third
        .candidates
        .items
        .iter()
        .find(|c| c.text == "食")
        .unwrap();
    assert_eq!(e.commit_presented(Some(&at_third), food), "");
    let replaced = e.query().unwrap();
    assert_eq!(replaced.candidates.items[0].text, "施氏食狮史");
    assert!(e.focus_per_char(replaced.per_char.as_ref().unwrap(), 0));
    feed(&mut e, "y");
    let q = e.query().unwrap();
    assert_eq!(q.candidates.items[0].text, "石氏食狮史");
    assert_eq!(
        e.commit_presented(Some(&q), &q.candidates.items[0]),
        "石氏食狮史"
    );
}

#[test]
fn point_on_a_miss_never_locks_preview_and_uses_inline_offsets() {
    let mut e = engine();
    feed(&mut e, "uiuiuiuiui;z");
    let q = e.query().unwrap();
    for (offset, pos) in q.per_char_targets() {
        assert_eq!(
            q.marked_text().chars().nth(offset),
            "施氏是狮史".chars().nth(pos)
        );
    }
    assert!(e.focus_per_char(q.per_char.as_ref().unwrap(), 4));
    let last = e.query().unwrap();
    let f = last.per_char.as_ref().unwrap();
    assert_eq!(f.active, 4);
    assert_eq!(f.error, Some(0));
    assert!(f.locks.iter().all(Option::is_none));
    assert!(e.per_char_blocks_commit(None));
    assert!(e.focus_per_char(last.per_char.as_ref().unwrap(), 0));
    e.backspace(false);
    assert!(e.query().unwrap().per_char.unwrap().has_sentence());
    e.clear();
    assert!(!e.focus_per_char(last.per_char.as_ref().unwrap(), 0));
}

#[test]
fn clicking_the_last_of_forty_characters_keeps_the_other_thirty_nine() {
    let mut e = engine();
    feed(&mut e, &format!("{};", "ui".repeat(40)));
    let initial = e.query().unwrap();
    let before = &initial.candidates.items[0].text;
    assert_eq!(initial.per_char_targets().len(), 40);
    assert!(e.focus_per_char(initial.per_char.as_ref().unwrap(), 39));
    let pointed = e.query().unwrap();
    assert_eq!(pointed.candidates.items[0].text, *before);
    assert_eq!(pointed.marked_text().matches('[').count(), 1);
    assert!(pointed.marked_text().contains("40/40"));
    feed(&mut e, "y");
    let q = e.query().unwrap();
    let expected = before.chars().take(39).collect::<String>() + "石";
    assert_eq!(q.candidates.items[0].text, expected);
    assert!(e.focus_per_char(q.per_char.as_ref().unwrap(), 9));
    feed(&mut e, "q");
    let second = e.query().unwrap();
    let mut chars = expected.chars().collect::<Vec<_>>();
    chars[9] = '狮';
    assert_eq!(
        second.candidates.items[0].text,
        chars.iter().collect::<String>()
    );
}

#[test]
fn code_hints_only_identify_usable_single_characters_after_trigger() {
    let mut e = engine();
    e.set_aux_show(true);
    feed(&mut e, "uiui");
    let before = e.query().unwrap();
    assert!(before.candidates.items.iter().any(|c| c.text == "石狮"));
    assert!(before.candidates.items.iter().all(|c| c.aux_code.is_none()));
    assert!(!e.shows_candidate_code());
    feed(&mut e, ";");
    for input in ["", "y", ";", "p"] {
        feed(&mut e, input);
        let q = e.query().unwrap();
        let frame = q.per_char.as_ref().unwrap();
        assert!(e.shows_candidate_code());
        assert!(q.candidates.items.iter().any(|c| c.text == "石狮"));
        for c in &q.candidates.items {
            if !frame.replaces(c) {
                assert_eq!(c.aux_code, None, "{}", c.text);
            }
        }
        let text = if frame.active == 0 { "石" } else { "狮" };
        let item = q.candidates.items.iter().find(|c| c.text == text).unwrap();
        let code = item.aux_code.as_deref().unwrap();
        assert!(code.starts_with(e.aux_code()));
        match input {
            "p" => assert_eq!(code, "pzpss"),
            ";" => assert!(matches!(code, "q" | "pzpss")),
            _ => assert_eq!(code, "y"),
        }
    }
    e.set_aux_show(false);
    let hidden = e.query().unwrap();
    assert!(hidden.candidates.items.iter().all(|c| c.aux_code.is_none()));
    assert!(hidden.marked_text().contains("[p]"));
    e.clear_aux();
    e.set_aux_show(true);
    e.set_aux_mode(AuxCodeMode::Trigger);
    assert!(e.shows_candidate_code());
    let plain = e.query().unwrap();
    let word = plain
        .candidates
        .items
        .iter()
        .find(|c| c.text == "石狮")
        .unwrap();
    assert_eq!(word.aux_code.as_deref(), Some("yq"));
}

#[test]
fn one_syllable_shows_the_single_code_only_while_editing() {
    let mut e = engine();
    e.set_aux_show(true);
    feed(&mut e, "ui");
    assert!(
        e.query()
            .unwrap()
            .candidates
            .items
            .iter()
            .all(|c| c.aux_code.is_none())
    );
    feed(&mut e, ";");
    let q = e.query().unwrap();
    let stone = q.candidates.items.iter().find(|c| c.text == "石").unwrap();
    assert_eq!(stone.aux_code.as_deref(), Some("y"));
    e.clear_aux();
    assert!(
        e.query()
            .unwrap()
            .candidates
            .items
            .iter()
            .all(|c| c.aux_code.is_none())
    );
}

#[test]
fn moving_by_trigger_or_mouse_keeps_the_caret_inside_the_active_brackets() {
    for raw in [true, false] {
        let mut e = engine();
        e.set_shuangpin_raw_preedit(raw);
        e.set_shuangpin_raw_window(!raw);
        feed(&mut e, "uiuiuiuiui;;");
        for index in [1, 4, 0] {
            if index != 1 {
                let q = e.query().unwrap();
                assert!(e.focus_per_char(q.per_char.as_ref().unwrap(), index));
            }
            let q = e.query().unwrap();
            assert_eq!(q.per_char.as_ref().unwrap().active, index);
            assert_eq!(q.marked_text().chars().nth(q.marked_cursor()), Some(']'));
            let (parts, cursor) = q.window_segments(None);
            assert_eq!(
                parts.iter().flat_map(|p| p.text.chars()).nth(cursor),
                Some(']')
            );
        }
    }
}
