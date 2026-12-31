//! 逐字选择与实际装配共用码表能力，覆盖旧配置和方案文件变化。

use qingjian_dictionary::AuxCodeTable;

use super::AuxCodeSources;
use crate::Config;

#[test]
fn per_char_selection_checks_contents_and_prefers_strokes_as_fallback() {
    let dir = std::env::temp_dir().join(format!("qingjian-aux-selection-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let codes = dir.join("codes");
    std::fs::create_dir_all(&codes).unwrap();
    for (id, source) in [
        ("first-component", "你\tr\n说\ty\n你说\try\n"),
        ("alias", "你\tr\n你\tp\n"),
        ("words", "你说\try\n"),
        ("stroke", "你\tpspzn\n一\th\n"),
        ("custom", "你\twq\n"),
    ] {
        AuxCodeTable::parse(source)
            .unwrap()
            .write_qj(&codes.join(format!("{id}.qj")), &Default::default())
            .unwrap();
    }
    std::fs::write(codes.join("broken.qj"), "bad").unwrap();
    let scheme = dir.join("schemes/parts");
    std::fs::create_dir_all(&scheme).unwrap();
    std::fs::write(scheme.join("scheme.toml"), "type = 'aux'\nname = 'parts'\n").unwrap();
    std::fs::write(scheme.join("table.tsv"), "你\tnr\n").unwrap();
    let sources = AuxCodeSources {
        bundled_codes: Some(codes),
        user_dir: Some(dir.clone()),
        ..Default::default()
    };
    let code = |cfg: &Config| {
        let loaded = sources.load(&cfg.aux_selection());
        assert!(loaded.len() <= 1);
        loaded
            .first()
            .and_then(|t| t.code_with_prefix("你", "").map(|s| s.into_owned()))
    };
    let mut cfg: Config = toml::from_str("[aux_code]\nscheme = 'first-component'\n").unwrap();
    assert_eq!(code(&cfg).as_deref(), Some("r"));
    cfg.general.aux_code_mode = "trigger_per_char".to_owned();
    for id in ["", "first-component", "words", "alias", "missing", "broken"] {
        cfg.aux_code.per_char_scheme = id.to_owned();
        assert_eq!(code(&cfg).as_deref(), Some("pspzn"), "{id}");
    }
    cfg.aux_code.per_char_scheme = "parts".to_owned();
    assert_eq!(code(&cfg).as_deref(), Some("nr"));
    std::fs::write(scheme.join("table.tsv"), "你\tn\n").unwrap();
    assert_eq!(code(&cfg).as_deref(), Some("pspzn"));
    cfg.aux_code.disabled.push("stroke".to_owned());
    assert_eq!(code(&cfg).as_deref(), Some("wq"));
    cfg.aux_code.disabled.push("custom".to_owned());
    assert_eq!(code(&cfg), None);
    cfg.general.aux_code_mode = "direct".to_owned();
    assert_eq!(code(&cfg).as_deref(), Some("r"));

    cfg.general.aux_code_mode = "trigger_per_char".to_owned();
    cfg.aux_code.disabled.clear();
    cfg.aux_code.per_char_scheme.clear();
    cfg.aux_code.scheme = "custom".to_owned();
    assert_eq!(code(&cfg).as_deref(), Some("wq"));
    std::fs::remove_dir_all(dir).unwrap();
}
