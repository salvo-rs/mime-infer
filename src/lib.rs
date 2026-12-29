//! Inferring MIME types by file extension.
//!
//! Uses a static list of file-extension : MIME type mappings.
//!
//! ### Features
//! - `rev-map` (enabled by default) adds MIME-to-extension queries. Reverse results
//!   are static slices, including separate sorted, deduplicated wildcard lists,
//!   so linked reverse tables trade static data for allocation-free queries.
//!   Disable default features if only forward inference is needed.
//! - `phf-map` selects perfect-hash lookup instead of binary search, independently
//!   of `rev-map`.
//!
//! ```
//! // the file doesn't have to exist, it just looks at the path
//! let infer = mime_infer::from_last_extension("some_file.gif");
//! assert_eq!(infer.first(), Some(mime::IMAGE_GIF));
//!
//! ```
//!
//! #### Note: MIME Types Returned Are Not Stable/Guaranteed
//! The media types returned for a given extension are not considered to be part of the crate's
//! stable API and are often updated in patch <br /> (`x.y.[z + 1]`) releases to be as correct as
//! possible.
//!
//! Additionally, only the extensions of paths/filenames are inspected in order to infer the MIME
//! type. The file that may or may not reside at that path may or may not be a valid file of the
//! returned MIME type.  Be wary of unsafe or un-validated assumptions about file structure or
//! length.
#![forbid(unsafe_code)]

pub extern crate mime;

pub use mime::Mime;

use std::ffi::OsStr;
use std::iter::FusedIterator;
use std::path::Path;
use std::{iter, slice};

mod lookup;
use lookup as impl_;

/// An inference of the MIME/Media Type(s) of an extension or path as one or more
/// [`Mime`] instances.
///
/// ### Note: Ordering
/// A given file format may have one or more applicable Media Types; in this case
/// the first Media Type returned is whatever is declared in the latest IETF RFC for the
/// presumed file format or the one that explicitly supersedes all others.
/// Ordering of additional Media Types is arbitrary.
///
/// ### Note: Values Not Stable
/// The exact Media Types returned in any given infer are not considered to be stable and are often
/// updated in patch releases in order to reflect the most up-to-date information possible.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
// FIXME: change repr when `mime` gains macro/const fn constructor
#[must_use]
pub struct MimeInfer(&'static [&'static str]);

impl MimeInfer {
    /// Construct an empty inference, including in constant expressions.
    ///
    /// ```
    /// use mime_infer::MimeInfer;
    ///
    /// const EMPTY: MimeInfer = MimeInfer::empty();
    /// const _: () = {
    ///     assert!(EMPTY.is_empty());
    ///     assert!(EMPTY.len() == 0);
    ///     assert!(EMPTY.first_raw().is_none());
    /// };
    /// ```
    pub const fn empty() -> Self {
        Self(&[])
    }

    /// `true` if the infer did not return any known mappings for the given path or extension.
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Get the number of MIME types in the current inference.
    pub const fn len(&self) -> usize {
        self.0.len()
    }

    /// Get the first inferred `Mime`, if applicable.
    ///
    /// Each call parses the stored media-type string. If only the string is
    /// needed, use [`Self::first_raw()`] to avoid parsing on a hot path.
    ///
    /// See [Note: Ordering](#note-ordering) above.
    pub fn first(&self) -> Option<Mime> {
        self.first_raw().map(expect_mime)
    }

    /// Get the first inferred Media Type as a string, if applicable.
    ///
    /// See [Note: Ordering](#note-ordering) above.
    pub const fn first_raw(&self) -> Option<&'static str> {
        self.0.first().copied()
    }

    /// Get the first inferred `Mime`, or if the infer is empty, return
    /// [`application/octet-stream`] instead.
    ///
    /// See [Note: Ordering](#note-ordering) above.
    ///
    /// ### Note: HTTP Applications
    /// When serving untrusted uploads, set an explicit content type and
    /// `X-Content-Type-Options: nosniff`. Use an allowlist for inline display.
    /// Even uncommon extensions such as `hxt` and `xss` can infer HTML or XML.
    /// For downloads, consider `Content-Disposition: attachment`.
    ///
    /// In `multipart/form-data`, a missing part type implies `text/plain`. A binary default
    /// for non-text parts is safer. ([RFC 7578, Section 4.4][rfc7578])
    ///
    /// [`application/octet-stream`]: https://docs.rs/mime/0.3/mime/constant.APPLICATION_OCTET_STREAM.html
    /// [rfc7578]: https://tools.ietf.org/html/rfc7578#section-4.4
    pub fn first_or_octet_stream(&self) -> Mime {
        self.first_or(mime::APPLICATION_OCTET_STREAM)
    }

    /// Get the first inferred `Mime`, or if the infer is empty, return
    /// [`text/plain`](::mime::TEXT_PLAIN) instead.
    ///
    /// See [Note: Ordering](#note-ordering) above.
    pub fn first_or_text_plain(&self) -> Mime {
        self.first_or(mime::TEXT_PLAIN)
    }

    /// Get the first inferred `Mime`, or if the infer is empty, return the given `Mime` instead.
    ///
    /// See [Note: Ordering](#note-ordering) above.
    pub fn first_or(&self, default: Mime) -> Mime {
        self.first().unwrap_or(default)
    }

    /// Get the first inferred `Mime`, or if the infer is empty, execute the closure and return its
    /// result.
    ///
    /// See [Note: Ordering](#note-ordering) above.
    pub fn first_or_else<F>(&self, default_fn: F) -> Mime
    where
        F: FnOnce() -> Mime,
    {
        self.first().unwrap_or_else(default_fn)
    }

    /// Get an iterator over the `Mime` values contained in this infer.
    ///
    /// Each yielded value is parsed from its stored media-type string. Use
    /// [`Self::iter_raw()`] when the strings themselves are sufficient.
    ///
    /// See [Note: Ordering](#note-ordering) above.
    pub fn iter(&self) -> Iter {
        Iter(self.iter_raw())
    }

    /// Get an iterator over the raw media-type strings in this infer.
    ///
    /// See [Note: Ordering](#note-ordering) above.
    pub fn iter_raw(&self) -> IterRaw {
        IterRaw(self.0.iter().cloned())
    }
}

impl IntoIterator for MimeInfer {
    type Item = Mime;
    type IntoIter = Iter;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl IntoIterator for &MimeInfer {
    type Item = Mime;
    type IntoIter = Iter;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// An iterator over the `Mime` types of a `MimeInfer`.
///
/// See [Note: Ordering on `MimeInfer`](struct.MimeInfer.html#note-ordering).
#[derive(Clone, Debug)]
pub struct Iter(IterRaw);

impl Iterator for Iter {
    type Item = Mime;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(expect_mime)
    }

    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        self.0.nth(n).map(expect_mime)
    }

    fn count(self) -> usize {
        self.0.len()
    }

    fn last(mut self) -> Option<Self::Item> {
        self.next_back()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl DoubleEndedIterator for Iter {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back().map(expect_mime)
    }

    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        self.0.nth_back(n).map(expect_mime)
    }
}

impl FusedIterator for Iter {}

impl ExactSizeIterator for Iter {
    fn len(&self) -> usize {
        self.0.len()
    }
}

/// An iterator over the raw media type strings of a `MimeInfer`.
///
/// See [Note: Ordering on `MimeInfer`](struct.MimeInfer.html#note-ordering).
#[derive(Clone, Debug)]
pub struct IterRaw(iter::Cloned<slice::Iter<'static, &'static str>>);

impl Iterator for IterRaw {
    type Item = &'static str;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }

    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        self.0.nth(n)
    }

    fn count(self) -> usize {
        self.0.len()
    }

    fn last(mut self) -> Option<Self::Item> {
        self.next_back()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl DoubleEndedIterator for IterRaw {
    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        self.0.nth_back(n)
    }

    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back()
    }
}

impl FusedIterator for IterRaw {}

impl ExactSizeIterator for IterRaw {
    fn len(&self) -> usize {
        self.0.len()
    }
}

fn expect_mime(s: &str) -> Mime {
    // `.parse()` is checked by validate_mappings in build.rs
    s.parse()
        .unwrap_or_else(|e| panic!("failed to parse media-type {:?}: {}", s, e))
}

/// Infer the MIME type of a file (real or otherwise) with the given extension.
///
/// Pass the extension without its leading dot. A compound extension is looked up as a whole.
///
/// ```
/// use mime_infer::from_ext;
///
/// assert!(from_ext(".png").is_empty());
/// assert_eq!(from_ext("png").first_raw(), Some("image/png"));
/// ```
///
/// The search uses Unicode case folding, so non-ASCII input can match an ASCII extension:
/// for example, `jſ` matches `js` and `Kml` matches `kml`.
/// Applications that require ASCII-only extensions must validate that requirement separately.
///
/// If `ext` is empty or has no (currently) known MIME type mapping, then an empty infer is
/// returned.
pub fn from_ext(ext: &str) -> MimeInfer {
    if ext.is_empty() || ext.len() > impl_::MAX_EXT_INPUT_BYTES {
        return MimeInfer::empty();
    }

    impl_::get_mime_types(ext).map_or(MimeInfer::empty(), MimeInfer)
}

/// Infer the MIME type of `path` by its extension (as defined by
/// [`Path::extension()`]). **No disk access is performed.**
///
/// If `path` has no extension, the extension cannot be converted to `str`, or has
/// no known MIME type mapping, then an empty infer is returned.
///
/// Pass a filesystem path. For URLs, extract the path first so a query or fragment
/// such as `?next=page.html` cannot determine the result.
///
/// Only the final extension is used. To look up a known compound extension, pass it
/// directly to [`from_ext`].
///
/// ```
/// use mime_infer::{from_ext, from_last_extension};
///
/// assert_eq!(from_last_extension("app.exe.config"), from_ext("config"));
/// assert_eq!(from_ext("exe.config").first_raw(), Some("text/xml"));
/// ```
///
/// The extension is matched using the same Unicode case folding as [`from_ext`].
/// For example, `file.ſvg` matches the `svg` extension. Applications that require ASCII-only
/// filenames or extensions must validate that requirement separately.
///
/// ## Note
/// **Infer** is the operative word here, as there are no guarantees that the contents of the
/// file that `path` points to match the MIME type associated with the path's extension.
///
/// Take care when processing files with assumptions based on the return value of this function.
///
/// [`Path::extension()`]: https://doc.rust-lang.org/std/path/struct.Path.html#method.extension
pub fn from_last_extension<P: AsRef<Path>>(path: P) -> MimeInfer {
    path.as_ref()
        .extension()
        .and_then(OsStr::to_str)
        .map_or(MimeInfer::empty(), from_ext)
}

/// Get a list of known extensions for a given `Mime`.
///
/// Ignores parameters (only searches with `<main type>/<subtype>`). Case-insensitive (for extension types).
///
/// Returns `None` if the MIME type is unknown.
///
/// ### Wildcards
/// `*/*` returns all extensions. A wildcard top-level with a concrete subtype is invalid.
///
/// If the sub-level of the MIME type is a wildcard, returns all extensions for the top-level.
///
/// Exact results include aliases and compound extensions. The first entry is not
/// a recommended filename extension.
/// Wildcard results contain each extension once, in lexicographic order.
#[cfg(feature = "rev-map")]
pub fn get_mime_extensions(mime: &Mime) -> Option<&'static [&'static str]> {
    // The essence excludes parameters and retains structured suffixes such as +xml.
    let (top, sub) = mime.essence_str().split_once('/')?;
    get_extensions(top, sub)
}

/// Get a list of known extensions for a MIME type string.
///
/// Ignores parameters (only searches `<main type>/<subtype>`). Case-insensitive.
/// ASCII spaces surrounding the essence are ignored; the type and subtype must be nonempty ASCII
/// tokens with no surrounding spaces of their own. ASCII control characters are rejected anywhere
/// in the input. Parameters are otherwise not validated.
///
/// Returns `None` if the MIME type is invalid or unknown.
///
/// ### Wildcards
/// `*/*` returns all extensions. A wildcard top-level with a concrete subtype is invalid.
///
/// If the sub-level of the MIME type is a wildcard, returns all extensions for the top-level.
///
/// Exact results include aliases and compound extensions. The first entry is not
/// a recommended filename extension.
/// Wildcard results contain each extension once, in lexicographic order.
///
#[cfg(feature = "rev-map")]
pub fn get_mime_extensions_str(mime_str: &str) -> Option<&'static [&'static str]> {
    let candidate = mime_str.trim_start_matches(' ');
    // A matching essence must fit the generated component bounds. Search only
    // that prefix rather than walking an arbitrarily long unknown token.
    let slash = candidate
        .bytes()
        .take(impl_::MAX_MIME_TOPLEVEL_BYTES + 1)
        .position(|byte| byte == b'/')?;
    let top = &candidate[..slash];
    let rest = &candidate[slash + 1..];
    let sub_end = rest
        .bytes()
        .take(impl_::MAX_MIME_SUBLEVEL_BYTES + 1)
        .position(|byte| matches!(byte, b' ' | b';'))
        .unwrap_or(rest.len());
    let extensions = get_extensions(top, &rest[..sub_end])?;

    // Only ASCII spaces may separate the essence from the parameter delimiter.
    // Skip parameter validation entirely when the essence cannot match. Leading
    // ASCII spaces, `top`, `/`, `sub`, and spaces before `;` have already been
    // verified free of ASCII control characters, so only any trailing parameter
    // bytes after `;` still need to be checked.
    let tail = rest[sub_end..].trim_start_matches(' ');
    if !tail.is_empty() {
        let params = tail.strip_prefix(';')?;
        if params.bytes().any(|byte| byte.is_ascii_control()) {
            return None;
        }
    }

    Some(extensions)
}

/// Get the extensions for a given top-level and sub-level of a MIME type
/// (`{toplevel}/{sublevel}`).
///
/// Returns `None` if `toplevel` or `sublevel` are invalid or unknown.
/// Both components must be nonempty ASCII tokens without surrounding spaces.
///
/// ### Wildcards
/// `*/*` returns all extensions. A wildcard top-level with a concrete subtype is invalid.
///
/// If the sub-level of the MIME type is a wildcard, returns all extensions for the top-level.
///
/// Exact results include aliases and compound extensions. The first entry is not
/// a recommended filename extension.
/// Wildcard results contain each extension once, in lexicographic order.
#[cfg(feature = "rev-map")]
pub fn get_extensions(toplevel: &str, sublevel: &str) -> Option<&'static [&'static str]> {
    if toplevel.len() > impl_::MAX_MIME_TOPLEVEL_BYTES
        || sublevel.len() > impl_::MAX_MIME_SUBLEVEL_BYTES
    {
        return None;
    }

    let valid = match (toplevel, sublevel) {
        ("*", "*") => true,
        ("*", _) => false,
        (_, "*") => is_mime_token(toplevel),
        _ => is_mime_token(toplevel) && is_mime_token(sublevel),
    };
    if !valid {
        return None;
    }

    impl_::get_extensions(toplevel, sublevel)
}

#[cfg(feature = "rev-map")]
fn is_mime_token(value: &str) -> bool {
    // HTTP token characters, excluding `*`, which is only accepted as a whole wildcard.
    !value.is_empty()
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

#[cfg(test)]
mod tests {
    include!("mime_types.rs");

    #[cfg(feature = "rev-map")]
    use super::get_mime_extensions_str;
    use super::{expect_mime, from_ext, from_last_extension};
    use std::fmt::Debug;
    use std::path::Path;

    #[test]
    fn check_type_bounds() {
        fn assert_type_bounds<T: Clone + Debug + Send + Sync + 'static>() {}

        assert_type_bounds::<super::MimeInfer>();
        assert_type_bounds::<super::Iter>();
        assert_type_bounds::<super::IterRaw>();

        let empty = super::MimeInfer::default();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
    }

    #[test]
    fn test_mime_type_inferring() {
        assert_eq!(
            from_ext("gif").first_or_octet_stream().to_string(),
            "image/gif".to_string()
        );
        assert_eq!(
            from_ext("TXT").first_or_octet_stream().to_string(),
            "text/plain".to_string()
        );
        assert_eq!(
            from_ext("blahblah").first_or_octet_stream().to_string(),
            "application/octet-stream".to_string()
        );
        assert_eq!(from_ext("rpm").first_raw(), Some("application/x-rpm"));
        assert_eq!(from_ext("zst").first_raw(), Some("application/zstd"));

        assert_eq!(
            from_last_extension(Path::new("/path/to/file.gif"))
                .first_or_octet_stream()
                .to_string(),
            "image/gif".to_string()
        );
        assert_eq!(
            from_last_extension("/path/to/file.gif")
                .first_or_octet_stream()
                .to_string(),
            "image/gif".to_string()
        );
    }

    #[test]
    fn test_mime_type_inferring_opt() {
        assert_eq!(
            from_ext("gif").first().unwrap().to_string(),
            "image/gif".to_string()
        );
        assert_eq!(
            from_ext("TXT").first().unwrap().to_string(),
            "text/plain".to_string()
        );
        assert_eq!(from_ext("blahblah").first(), None);

        assert_eq!(
            from_last_extension("/path/to/file.gif")
                .first()
                .unwrap()
                .to_string(),
            "image/gif".to_string()
        );
        assert_eq!(from_last_extension("/path/to/file").first(), None);
    }

    #[test]
    fn test_are_mime_types_parseable() {
        for (_, mimes) in MIME_TYPES {
            mimes.iter().for_each(|s| {
                expect_mime(s);
            });
        }
    }

    // RFC: Is this test necessary anymore? --@cybergeek94, 2/1/2016
    #[test]
    fn test_are_extensions_ascii() {
        for (ext, _) in MIME_TYPES {
            assert!(ext.is_ascii(), "Extension not ASCII: {:?}", ext);
        }
    }

    #[test]
    fn extensions_are_sorted_and_unique() {
        for &[(ext, _), (next, _)] in MIME_TYPES.array_windows() {
            assert!(
                ext < next,
                "expected strictly increasing extensions, found {ext:?} followed by {next:?}"
            );
        }
    }

    #[test]
    fn extension_length_bound_preserves_all_mappings() {
        for &(ext, expected) in MIME_TYPES {
            assert!(ext.len() <= super::impl_::MAX_EXT_INPUT_BYTES);
            assert_eq!(from_ext(ext).iter_raw().collect::<Vec<_>>(), expected);
            assert_eq!(
                from_ext(&ext.to_ascii_uppercase())
                    .iter_raw()
                    .collect::<Vec<_>>(),
                expected
            );
        }
    }

    #[test]
    fn extension_length_bound_preserves_unicode_case_folding() {
        // Kelvin sign, long s, and the fl ligature fold to ASCII, including a
        // fold that expands a single input scalar into multiple output scalars.
        for (unicode, ascii) in [
            ("\u{212a}tx", "ktx"),
            ("\u{017f}vg", "svg"),
            ("\u{fb02}ac", "flac"),
        ] {
            assert!(!from_ext(ascii).is_empty());
            assert_eq!(from_ext(unicode), from_ext(ascii));
        }
    }

    #[test]
    fn unicode_case_folding_does_not_remove_input_scalars() {
        // The length bound relies on this property of the case-folding table.
        // Check every Unicode scalar so dependency upgrades cannot silently
        // invalidate the bound's proof.
        for scalar in (0..=0x10ffff).filter_map(char::from_u32) {
            let mut buf = [0; 4];
            let input = scalar.encode_utf8(&mut buf);
            let folded = unicase::UniCase::unicode(input).to_folded_case();
            assert!(!folded.is_empty(), "case folding removed {scalar:?}");
        }
    }

    #[test]
    fn overlong_extensions_are_unknown() {
        let bound = super::impl_::MAX_EXT_INPUT_BYTES;
        assert!(from_ext(&"z".repeat(bound + 1)).is_empty());
        assert!(from_ext(&"z".repeat(1_000_000)).is_empty());
        assert!(from_ext(&"\u{212a}".repeat(bound + 1)).is_empty());
        assert!(from_last_extension(format!("file.{}", "z".repeat(1_000_000))).is_empty());
    }

    #[test]
    #[cfg(feature = "rev-map")]
    fn test_get_mime_extensions_str_no_panic_if_bad_mime() {
        assert_eq!(get_mime_extensions_str(""), None);
        assert_eq!(get_mime_extensions_str("not-a-mime"), None);
    }

    #[test]
    #[cfg(feature = "rev-map")]
    fn test_get_mime_extensions_str_ignores_parameters_and_whitespace() {
        assert_eq!(
            get_mime_extensions_str(" text/plain ; charset=utf-8 "),
            get_mime_extensions_str("text/plain")
        );
    }
}
