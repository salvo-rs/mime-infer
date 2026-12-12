use mime_infer::from_ext;

#[test]
fn preferred_types_stay_stable_when_aliases_change() {
    for (ext, primary, alias) in [
        ("js", "text/javascript", "application/javascript"),
        ("md", "text/markdown", "text/x-markdown"),
    ] {
        let inferred = from_ext(ext);
        assert_eq!(inferred.first_raw(), Some(primary));
        assert!(inferred.iter_raw().any(|candidate| candidate == alias));
    }
}
