use std::env;
use std::fs::File;
use std::io::BufWriter;
use std::io::Write;
use std::path::Path;

#[cfg(feature = "rev-map")]
use std::collections::{BTreeMap, BTreeSet};

use mime_types::MIME_TYPES;
use unicase::UniCase;

#[path = "src/mime_types.rs"]
mod mime_types;

#[cfg(feature = "phf-map")]
const PHF_PATH: &str = "phf";

#[cfg(feature = "rev-map")]
type SubLevelMap = BTreeMap<UniCase<&'static str>, Vec<&'static str>>;
#[cfg(feature = "rev-map")]
type ReverseMap = BTreeMap<UniCase<&'static str>, SubLevelMap>;

// Both backends require unique case-insensitive keys. Check the source
// before writing anything, including when reverse lookup is disabled.
fn validate_mappings() {
    let mut previous = None;
    for &(ext, types) in MIME_TYPES {
        assert!(
            !ext.is_empty() && ext.is_ascii(),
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
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=src/mime_types.rs");

    validate_mappings();
    let out_dir = env::var("OUT_DIR").unwrap();
    let dest_path = Path::new(&out_dir).join("mime_types_generated.rs");
    let mut outfile = BufWriter::new(File::create(&dest_path).unwrap());

    // Unicode case folding emits at least one scalar per input scalar, and an
    // input scalar occupies at most four UTF-8 bytes. Thus no equivalent input
    // can exceed four times the longest folded key's byte length. Keep this
    // conservative bound derived from the actual table rather than assuming
    // extensions are ASCII or rejecting supported Unicode equivalents.
    let max_ext_input_bytes = MIME_TYPES
        .iter()
        .map(|(ext, _)| UniCase::new(ext).to_folded_case().len())
        .max()
        .unwrap_or(0)
        * 4;
    writeln!(
        outfile,
        "pub(crate) const MAX_EXT_INPUT_BYTES: usize = {max_ext_input_bytes};"
    )
    .unwrap();

    #[cfg(feature = "rev-map")]
    {
        // Reverse lookup only accepts ASCII tokens, so their byte lengths can
        // be bounded directly by the registered components. Include wildcards.
        let (max_top_bytes, max_sub_bytes) = MIME_TYPES
            .iter()
            .flat_map(|(_, types)| types.iter())
            .map(|mime| split_mime(mime))
            .fold((1, 1), |(max_top, max_sub), (top, sub)| {
                (max_top.max(top.len()), max_sub.max(sub.len()))
            });
        writeln!(
            outfile,
            "pub(crate) const MAX_MIME_TOPLEVEL_BYTES: usize = {max_top_bytes};"
        )
        .unwrap();
        writeln!(
            outfile,
            "pub(crate) const MAX_MIME_SUBLEVEL_BYTES: usize = {max_sub_bytes};"
        )
        .unwrap();
    }

    #[cfg(feature = "phf-map")]
    build_forward_map(&mut outfile);

    #[cfg(feature = "rev-map")]
    build_rev_map(&mut outfile);

    outfile.flush().unwrap();
}

// Build forward mappings (ext -> mime type)
#[cfg(feature = "phf-map")]
fn build_forward_map<W: Write>(out: &mut W) {
    use phf_codegen::Map as PhfMap;

    let mut forward_map = PhfMap::new();
    forward_map.phf_path(PHF_PATH);

    for &(key, types) in MIME_TYPES {
        forward_map.entry(UniCase::new(key), format!("&{types:?}"));
    }

    writeln!(
        out,
        "static MIME_TYPES: phf::Map<UniCase<&'static str>, &'static [&'static str]> = \n{};",
        forward_map.build()
    )
    .unwrap();
}

#[cfg(feature = "rev-map")]
fn build_rev_map(out: &mut impl Write) {
    let mut exts = Vec::new();
    let mut tops = Vec::new();
    for (top, subs) in get_rev_map() {
        let extensions = unique_extensions(subs.values().flatten().copied());
        let mut ranges = Vec::new();
        for (sub, values) in subs {
            let start = exts.len();
            exts.extend(values);
            let end =
                u16::try_from(exts.len()).expect("reverse extension table exceeds u16 offsets");
            ranges.push((sub, format!("({start}, {end})")));
        }
        let subs = render_map(ranges);
        tops.push((
            top,
            format!("TopLevelExts {{ extensions: &{extensions:?}, subs: {subs} }}"),
        ));
    }
    let index = render_map(tops);
    writeln!(out, "static REV_MAPPINGS: Index<TopLevelExts> = {index};").unwrap();
    writeln!(out, "const EXTS: &[&str] = &{exts:?};").unwrap();
    write_all_extensions(out);
}

#[cfg(all(feature = "rev-map", feature = "phf-map"))]
fn render_map(entries: Vec<(UniCase<&'static str>, String)>) -> String {
    let mut map = phf_codegen::Map::new();
    map.phf_path(PHF_PATH);
    for (key, value) in entries {
        map.entry(key, value);
    }
    map.build().to_string()
}

#[cfg(all(feature = "rev-map", not(feature = "phf-map")))]
fn render_map(entries: Vec<(UniCase<&'static str>, String)>) -> String {
    use std::fmt::Write as _;
    let mut output = String::from("&[");
    for (key, value) in entries {
        write!(output, "(UniCase::ascii({:?}), {value}),", key.into_inner()).unwrap();
    }
    output.push(']');
    output
}

#[cfg(feature = "rev-map")]
fn unique_extensions<'a>(extensions: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    extensions
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(feature = "rev-map")]
fn write_all_extensions<W: Write>(out: &mut W) {
    let all_exts = unique_extensions(MIME_TYPES.iter().map(|&(ext, _)| ext));
    writeln!(out, "const ALL_EXTS: &[&str] = &{:?};", all_exts).unwrap();
}

#[cfg(feature = "rev-map")]
fn get_rev_map() -> ReverseMap {
    // First, collect all the mime type -> ext mappings)
    let mut dyn_map = BTreeMap::new();
    for &(key, types) in MIME_TYPES {
        for val in types {
            let (top, sub) = split_mime(val);
            dyn_map
                .entry(UniCase::new(top))
                .or_insert_with(BTreeMap::new)
                .entry(UniCase::new(sub))
                .or_insert_with(Vec::new)
                .push(key);
        }
    }
    dyn_map
}

#[cfg(feature = "rev-map")]
fn split_mime(mime: &str) -> (&str, &str) {
    mime.split_once('/')
        .expect("MIME type mapping must contain a slash")
}
