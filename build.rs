#[cfg(feature = "rev-map")]
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use mime_types::MIME_TYPES;
// Activate the host-side PhfHash implementation for UniCase keys.
#[cfg(feature = "phf-map")]
use phf as _;
use unicase::UniCase;

#[path = "build_support/validation.rs"]
mod validation;

#[path = "src/mime_types.rs"]
mod mime_types;

#[cfg(feature = "phf-map")]
const PHF_PATH: &str = "phf";

#[cfg(feature = "rev-map")]
type SubLevelMap = BTreeMap<UniCase<&'static str>, Vec<&'static str>>;
#[cfg(feature = "rev-map")]
type ReverseMap = BTreeMap<UniCase<&'static str>, SubLevelMap>;

fn main() {
    println!("cargo:rerun-if-changed=src/mime_types.rs");

    println!("cargo:rerun-if-changed=build_support/validation.rs");
    validation::validate_mappings(MIME_TYPES);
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
struct PackedExts {
    items: Vec<&'static str>,
    all_len: usize,
}

#[cfg(feature = "rev-map")]
impl PackedExts {
    fn new(all_exts: Vec<&'static str>) -> Self {
        let all_len = all_exts.len();
        Self {
            items: all_exts,
            all_len,
        }
    }

    fn intern(&mut self, slice: &[&'static str]) -> (u16, u16) {
        assert!(!slice.is_empty(), "reverse extension slice cannot be empty");
        let pos = if let [only] = slice {
            self.items[..self.all_len]
                .binary_search(only)
                .expect("every extension must appear in sorted ALL_EXTS prefix")
        } else if let Some(existing) = self
            .items
            .windows(slice.len())
            .position(|window| window == slice)
        {
            existing
        } else {
            let max_overlap = (slice.len() - 1).min(self.items.len());
            let overlap = (1..=max_overlap)
                .rev()
                .find(|&len| self.items.ends_with(&slice[..len]))
                .unwrap_or(0);
            let start = self.items.len() - overlap;
            self.items.extend_from_slice(&slice[overlap..]);
            start
        };
        let end = pos + slice.len();
        assert_eq!(&self.items[pos..end], slice);
        (
            u16::try_from(pos).expect("reverse extension table start exceeds u16 offsets"),
            u16::try_from(end).expect("reverse extension table end exceeds u16 offsets"),
        )
    }
}

#[cfg(feature = "rev-map")]
fn build_rev_map(out: &mut impl Write) {
    let rev_map = get_rev_map();
    let all_exts = unique_extensions(MIME_TYPES.iter().map(|&(ext, _)| ext));
    let mut packed = PackedExts::new(all_exts);

    let top_wildcards: BTreeMap<UniCase<&'static str>, Vec<&'static str>> = rev_map
        .iter()
        .map(|(&top, subs)| (top, unique_extensions(subs.values().flatten().copied())))
        .collect();

    // Intern longer multi-extension lists first so shorter lists can reuse
    // contiguous sub-slices inside `ALL_EXTS` or top-level wildcard lists.
    let mut multi_slices: Vec<&[&'static str]> = top_wildcards
        .values()
        .chain(rev_map.values().flat_map(|subs| subs.values()))
        .map(Vec::as_slice)
        .filter(|slice| slice.len() > 1)
        .collect();
    multi_slices.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    multi_slices.dedup();

    let mut multi_ranges = BTreeMap::new();
    for slice in multi_slices {
        multi_ranges.insert(slice, packed.intern(slice));
    }

    let mut range_for = |slice: &[&'static str]| -> (u16, u16) {
        if slice.len() > 1 {
            multi_ranges[slice]
        } else {
            packed.intern(slice)
        }
    };

    let mut tops = Vec::new();
    for (top, subs) in &rev_map {
        let (top_start, top_end) = range_for(&top_wildcards[top]);
        let mut ranges = Vec::new();
        for (&sub, values) in subs {
            let (start, end) = range_for(values);
            ranges.push((sub, format!("({start}, {end})")));
        }
        let subs = render_map(ranges);
        tops.push((
            *top,
            format!("TopLevelExts {{ extensions: ({top_start}, {top_end}), subs: {subs} }}"),
        ));
    }
    let index = render_map(tops);
    writeln!(out, "static REV_MAPPINGS: Index<TopLevelExts> = {index};").unwrap();
    writeln!(out, "static EXTS: &[&str] = &{:?};", packed.items).unwrap();
    writeln!(out, "const ALL_EXTS_LEN: usize = {};", packed.all_len).unwrap();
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
