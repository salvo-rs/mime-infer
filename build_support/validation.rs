use unicase::UniCase;

// Both backends require unique case-insensitive keys. Check the source
// before writing anything, including when reverse lookup is disabled.
pub fn validate_mappings(mappings: &[(&str, &[&str])]) {
    let mut previous = None;
    for &(ext, types) in mappings {
        assert!(
            !ext.is_empty() && ext.is_ascii() && !ext.bytes().any(|b| b.is_ascii_uppercase()),
            "invalid extension {ext:?}"
        );
        let key = UniCase::new(ext);
        if let Some(prev) = previous {
            assert!(
                prev < key,
                "unordered or duplicate extensions {prev:?}, {ext:?}"
            );
        }
        previous = Some(key);
        assert!(!types.is_empty(), "no media type for {ext}");
        for (index, &raw) in types.iter().enumerate() {
            assert!(
                !raw.contains('*'),
                "{ext}: expected a concrete media type, got {raw:?}"
            );
            let parsed = raw
                .parse::<mime::Mime>()
                .unwrap_or_else(|e| panic!("{ext}: invalid media type {raw:?}: {e}"));
            assert!(
                parsed.essence_str().eq_ignore_ascii_case(raw),
                "{ext}: expected a bare media type, got {raw:?}"
            );
            assert!(
                !types[..index]
                    .iter()
                    .any(|prior| prior.eq_ignore_ascii_case(raw)),
                "{ext}: duplicate media type {raw:?}"
            );
            assert_eq!(
                parsed.essence_str(),
                raw,
                "{ext}: expected lowercase media type"
            );
        }
    }
}
