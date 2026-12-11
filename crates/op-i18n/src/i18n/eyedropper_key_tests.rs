//! Eyedropper labels, errors and hints must exist directly in every terminal shard.

#[test]
fn eyedropper_keys_exist_in_every_locale_without_placeholders() {
    const KEYS: [&str; 9] = [
        "eyedropper.canvas",
        "eyedropper.screen",
        "eyedropper.unavailable",
        "eyedropper.unsupportedTarget",
        "eyedropper.readbackFailed",
        "eyedropper.imageTooLarge",
        "eyedropper.staleTarget",
        "eyedropper.hint",
        "eyedropper.variableHint",
    ];
    type Lookup = fn(&str) -> Option<&'static str>;
    let tables: [(&str, Lookup); 15] = [
        ("en", super::en_collab::lookup),
        ("zh_cn", super::zh_cn_collab::lookup),
        ("zh_tw", super::zh_tw_collab::lookup),
        ("ja", super::ja_collab::lookup),
        ("ko", super::ko_collab::lookup),
        ("fr", super::fr_collab::lookup),
        ("es", super::es_collab::lookup),
        ("de", super::de_collab::lookup),
        ("pt", super::pt_collab::lookup),
        ("ru", super::ru_collab::lookup),
        ("hi", super::hi_collab::lookup),
        ("tr", super::tr_collab::lookup),
        ("th", super::th_collab::lookup),
        ("vi", super::vi_collab::lookup),
        ("id", super::id_collab::lookup),
    ];
    for (name, lookup) in tables {
        for key in KEYS {
            let value = lookup(key)
                .unwrap_or_else(|| panic!("locale terminal shard `{name}` is missing `{key}`"));
            assert!(
                !value.trim().is_empty() && value != key,
                "locale `{name}` has no usable eyedropper translation for `{key}`"
            );
            assert!(
                !value.contains(['{', '}', '\n', '\r']),
                "locale `{name}` must keep `{key}` a single-line label without placeholders"
            );
        }
    }
}
