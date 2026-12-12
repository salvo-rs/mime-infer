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
    extensions: &'static [&'static str],
    subs: Index<(u16, u16)>,
}

pub fn get_mime_types(ext: &str) -> Option<&'static [&'static str]> {
    #[cfg(feature = "phf-map")]
    return MIME_TYPES.get(&UniCase::new(ext)).copied();
    #[cfg(not(feature = "phf-map"))]
    map_lookup(MIME_TYPES, UniCase::new(ext)).copied()
}

#[cfg(feature = "rev-map")]
pub fn get_extensions(toplevel: &str, sublevel: &str) -> Option<&'static [&'static str]> {
    if toplevel == "*" {
        return Some(ALL_EXTS);
    }

    let top = lookup(&REV_MAPPINGS, UniCase::ascii(toplevel))?;

    if sublevel == "*" {
        return Some(top.extensions);
    }

    let sub = lookup(&top.subs, UniCase::ascii(sublevel))?;
    Some(&EXTS[usize::from(sub.0)..usize::from(sub.1)])
}

#[cfg(all(feature = "rev-map", feature = "phf-map"))]
fn lookup<V>(map: &'static Index<V>, key: UniCase<&str>) -> Option<&'static V> {
    map.get(&key)
}

#[cfg(all(feature = "rev-map", not(feature = "phf-map")))]
fn lookup<V>(map: &'static Index<V>, key: UniCase<&str>) -> Option<&'static V> {
    map_lookup(map, key)
}

#[cfg(not(feature = "phf-map"))]
fn map_lookup<K, V>(map: &'static [(K, V)], key: UniCase<&str>) -> Option<&'static V>
where
    K: Copy + Into<UniCase<&'static str>>,
{
    map.binary_search_by_key(&key, |(k, _)| (*k).into())
        .ok()
        .map(|i| &map[i].1)
}
