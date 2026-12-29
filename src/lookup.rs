use unicase::UniCase;

#[cfg(not(feature = "phf-map"))]
include!("mime_types.rs");
include!(concat!(env!("OUT_DIR"), "/mime_types_generated.rs"));

#[cfg(feature = "rev-map")]
#[cfg(feature = "phf-map")]
type Index<V> = phf::Map<UniCase<&'static str>, V>;
#[cfg(all(feature = "rev-map", not(feature = "phf-map")))]
type Index<V> = &'static [(UniCase<&'static str>, V)];

#[cfg(feature = "rev-map")]
struct TopLevelExts {
    extensions: (u16, u16),
    subs: Index<(u16, u16)>,
}

pub fn get_mime_types(ext: &str) -> Option<&'static [&'static str]> {
    #[cfg(feature = "phf-map")]
    return MIME_TYPES.get(&UniCase::new(ext)).copied();
    #[cfg(not(feature = "phf-map"))]
    {
        let key = UniCase::new(ext);
        MIME_TYPES
            .binary_search_by_key(&key, |(k, _)| UniCase::ascii(*k))
            .ok()
            .map(|i| MIME_TYPES[i].1)
    }
}

#[cfg(feature = "rev-map")]
pub fn get_extensions(toplevel: &str, sublevel: &str) -> Option<&'static [&'static str]> {
    if toplevel == "*" {
        return Some(&EXTS[..ALL_EXTS_LEN]);
    }

    let top = lookup(&REV_MAPPINGS, UniCase::ascii(toplevel))?;

    if sublevel == "*" {
        return Some(ext_slice(top.extensions));
    }

    let &sub = lookup(&top.subs, UniCase::ascii(sublevel))?;
    Some(ext_slice(sub))
}

#[cfg(feature = "rev-map")]
fn ext_slice((start, end): (u16, u16)) -> &'static [&'static str] {
    &EXTS[usize::from(start)..usize::from(end)]
}

#[cfg(all(feature = "rev-map", feature = "phf-map"))]
fn lookup<V>(map: &'static Index<V>, key: UniCase<&str>) -> Option<&'static V> {
    map.get(&key)
}

#[cfg(all(feature = "rev-map", not(feature = "phf-map")))]
fn lookup<V>(map: &'static Index<V>, key: UniCase<&str>) -> Option<&'static V> {
    map.binary_search_by_key(&key, |(k, _)| *k)
        .ok()
        .map(|i| &map[i].1)
}
