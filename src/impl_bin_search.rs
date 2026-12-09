use unicase::UniCase;

include!("mime_types.rs");
include!(concat!(env!("OUT_DIR"), "/mime_types_generated.rs"));

#[cfg(feature = "rev-map")]
#[derive(Copy, Clone)]
struct TopLevelExts {
    extensions: &'static [&'static str],
    subs: &'static [(UniCase<&'static str>, (u16, u16))],
}

pub fn get_mime_types(ext: &str) -> Option<&'static [&'static str]> {
    map_lookup(MIME_TYPES, UniCase::new(ext))
}

#[cfg(feature = "rev-map")]
pub fn get_extensions(toplevel: &str, sublevel: &str) -> Option<&'static [&'static str]> {
    if toplevel == "*" {
        return Some(ALL_EXTS);
    }

    let top = map_lookup(REV_MAPPINGS, UniCase::ascii(toplevel))?;

    if sublevel == "*" {
        return Some(top.extensions);
    }

    let sub = map_lookup(top.subs, UniCase::ascii(sublevel))?;
    Some(&EXTS[usize::from(sub.0)..usize::from(sub.1)])
}

fn map_lookup<K, V>(map: &'static [(K, V)], key: UniCase<&str>) -> Option<V>
where
    K: Copy + Into<UniCase<&'static str>>,
    V: Copy,
{
    map.binary_search_by_key(&key, |(k, _)| (*k).into())
        .ok()
        .map(|i| map[i].1)
}
