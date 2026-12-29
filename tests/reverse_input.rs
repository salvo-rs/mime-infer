#![cfg(feature = "rev-map")]

use mime_infer::{get_extensions, get_mime_extensions, get_mime_extensions_str};

#[test]
fn reverse_lookup_preserves_case_spaces_and_ignored_parameters() {
    let expected = get_extensions("text", "plain").unwrap();
    for input in [
        "text/plain",
        "TEXT/PLAIN",
        " text/plain ; charset=utf-8 ",
        "text/plain;not-a-valid-parameter",
    ] {
        assert_eq!(get_mime_extensions_str(input), Some(expected), "{input:?}");
    }
    assert_eq!(get_extensions("TEXT", "PLAIN"), Some(expected));
}

#[test]
fn reverse_lookup_rejects_invalid_essences() {
    for input in [
        "",
        "text",
        "/plain",
        "text/",
        "text/plain/extra",
        "*/plain",
        "*/bogus/",
        "text/pl*ain",
        "te*xt/plain",
        "**/*",
        "*/*extra",
        "text/pläin",
        "application/jaVAſcript",
        "text/plain\u{2003}",
        "\u{2003}text/plain",
        "text/pl ain",
        "text /plain",
        "text / plain",
        "text/ plain",
        "image / svg+xml",
        "text/(plain)",
        "text/plain?",
    ] {
        assert_eq!(get_mime_extensions_str(input), None, "{input:?}");
    }
    for (top, sub) in [
        ("", "plain"),
        ("text", ""),
        ("*", "plain"),
        ("*", "bogus/"),
        ("text", "plain/extra"),
        ("te*xt", "plain"),
        ("text", "pl*ain"),
        ("application", "jaVAſcript"),
        (" text", "plain"),
        ("text", "plain "),
    ] {
        assert_eq!(get_extensions(top, sub), None, "{top:?}/{sub:?}");
    }
}

#[test]
fn reverse_lookup_rejects_every_ascii_control_character() {
    for byte in (0..=31).chain(std::iter::once(127)) {
        let control = char::from(byte);
        for input in [
            format!("{control}text/plain"),
            format!("  {control}text/plain"),
            format!("text{control}/plain"),
            format!("text/{control}plain"),
            format!("text/pl{control}ain"),
            format!("text/plain{control}"),
            format!("text/plain  {control};charset=utf-8"),
            format!("text/plain;{control}"),
            format!("*/{control}"),
            format!("*/*  {control}"),
            format!("*/*;{control}"),
            format!("text/*  {control}"),
            format!("text/*;charset={control}"),
            format!("text/plain;ignored={control}"),
        ] {
            assert_eq!(get_mime_extensions_str(&input), None, "{input:?}");
        }
        assert_eq!(get_extensions("*", &control.to_string()), None);
        assert_eq!(get_extensions(&format!("text{control}"), "plain"), None);
        assert_eq!(get_extensions("text", &format!("plain{control}")), None);
    }
}

#[test]
fn reverse_lookup_supports_only_complete_wildcards() {
    let all = get_extensions("*", "*").unwrap();
    let text = get_extensions("text", "*").unwrap();
    assert!(!all.is_empty());
    assert!(!text.is_empty());
    assert!(text.iter().all(|extension| all.contains(extension)));
    assert_eq!(get_mime_extensions_str("*/*"), Some(all));
    assert_eq!(get_mime_extensions_str("TEXT/*;ignored"), Some(text));
    assert_eq!(get_mime_extensions(&"*/*".parse().unwrap()), Some(all));
    assert_eq!(get_mime_extensions(&"text/*".parse().unwrap()), Some(text));
    assert_eq!(get_mime_extensions(&"*/plain".parse().unwrap()), None);
}

#[test]
fn reverse_lookup_tail_control_scan_matches_full_scan_oracle() {
    fn oracle(mime_str: &str) -> Option<&'static [&'static str]> {
        let candidate = mime_str.trim_start_matches(' ');
        let (top, rest) = candidate.split_once('/')?;
        let sub_end = rest
            .bytes()
            .position(|byte| matches!(byte, b' ' | b';'))
            .unwrap_or(rest.len());
        let extensions = get_extensions(top, &rest[..sub_end])?;
        let tail = rest[sub_end..].trim_start_matches(' ');
        if (!tail.is_empty() && !tail.starts_with(';'))
            || mime_str.bytes().any(|byte| byte.is_ascii_control())
        {
            return None;
        }
        Some(extensions)
    }

    let prefixes = ["", " ", "   ", "\t", " \r"];
    let essences = [
        "text/plain",
        "TEXT/PLAIN",
        "image/svg+xml",
        "text/*",
        "*/*",
        "*/plain",
        "unknown/type",
        "text/pl\tain",
        "te\0xt/plain",
    ];
    let mids = ["", " ", "   ", "\t", " \n"];
    let tails = [
        "",
        ";",
        ";charset=utf-8",
        "; charset=utf-8 ; boundary=abc",
        ";charset=utf-8\t",
        ";\0",
        ";\x7f",
        "extra",
        ";param=\"value\"",
    ];

    for prefix in prefixes {
        for essence in essences {
            for mid in mids {
                for tail in tails {
                    let input = format!("{prefix}{essence}{mid}{tail}");
                    assert_eq!(
                        get_mime_extensions_str(&input),
                        oracle(&input),
                        "mismatch for {input:?}"
                    );
                }
            }
        }
    }
}
