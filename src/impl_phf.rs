use unicase::UniCase;

include!(concat!(env!("OUT_DIR"), "/mime_types_generated.rs"));

#[cfg(feature = "rev-map")]
struct TopLevelExts {
    extensions: &'static [&'static str],
    subs: phf::Map<UniCase<&'static str>, (u16, u16)>,
}

pub fn get_mime_types(ext: &str) -> Option<&'static [&'static str]> {
    MIME_TYPES.get(&UniCase::new(ext)).copied()
}

#[cfg(feature = "rev-map")]
pub fn get_extensions(toplevel: &str, sublevel: &str) -> Option<&'static [&'static str]> {
    if toplevel == "*" {
        return Some(ALL_EXTS);
    }

    let top = REV_MAPPINGS.get(&UniCase::ascii(toplevel))?;

    if sublevel == "*" {
        return Some(top.extensions);
    }

    let sub = top.subs.get(&UniCase::ascii(sublevel))?;
    Some(&EXTS[usize::from(sub.0)..usize::from(sub.1)])
}
