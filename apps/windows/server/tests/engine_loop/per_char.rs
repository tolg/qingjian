//! Windows Server 按键分派和逐字操作，走协议与真实候选布局。

use std::sync::Arc;

use qingjian_core::{AuxCodeMode, Engine};
use qingjian_dictionary::{AuxCodeTable, Dictionary};

use super::support::{
    KeyModifiers, Router, RouterConfig, SESSION, candidate_texts, digit, function_key, letter,
    letter_with, open_session, preedit, press, type_letters,
};

fn setup() -> Router {
    let dict = Dictionary::parse("石\tshi\t100\n是\tshi\t500\n狮\tshi\t70\n石狮\tshi shi\t8000\n")
        .unwrap();
    let table = AuxCodeTable::parse("石\tyk\n狮\tq\n是\tr\n").unwrap();
    let mut engine = Engine::new(dict).with_aux_codes(vec![Arc::new(table)]);
    engine.set_aux_enabled(true);
    engine.set_aux_mode(AuxCodeMode::TriggerPerChar);
    let mut router = Router::new(engine, RouterConfig::default());
    open_session(&mut router, SESSION, None);
    router
}

#[test]
fn per_char_ctrl_trigger_and_candidate_action() {
    let mut router = setup();
    type_letters(&mut router, "shishi");
    let (_, _, frame) = press(&mut router, letter(';'));
    assert!(preedit(&frame).contains("1/2"));
    let edit = candidate_texts(&frame)
        .iter()
        .position(|t| *t == "石")
        .unwrap();
    let (_, text, frame) = press(&mut router, digit(edit as u32 + 1));
    assert!(text.unwrap_or_default().is_empty());
    assert!(preedit(&frame).contains("2/2"));
    let (_, text, _) = press(&mut router, letter('q'));
    assert!(text.is_none());
    let (_, text, _) = press(
        &mut router,
        letter_with(
            ';',
            KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
        ),
    );
    assert!(text.is_none());
    let (_, text, _) = press(&mut router, letter(' '));
    assert_eq!(text.as_deref(), Some("石狮"));
}

#[test]
fn per_char_no_match_does_not_leak_keys() {
    let mut router = setup();
    type_letters(&mut router, "shishi");
    press(&mut router, letter(';'));
    press(&mut router, letter('z'));
    for event in [letter(' '), letter(','), digit(1)] {
        let (_, text, frame) = press(&mut router, event);
        assert!(text.unwrap_or_default().is_empty());
        assert!(preedit(&frame).contains("1/2"));
    }
    let (_, _, frame) = press(&mut router, function_key(0x1b));
    assert_eq!(preedit(&frame), "shi'shi");
    press(&mut router, letter(';'));
    press(&mut router, letter('y'));
    press(&mut router, letter(';'));
    press(&mut router, letter('q'));
    let (_, text, _) = press(&mut router, letter(','));
    assert_eq!(text.as_deref(), Some("石狮，"));
}
