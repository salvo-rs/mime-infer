# Changelog

## 6.0.2

Released on 2026-12-31.

- Deduplicate reverse extension tables and limit control character scanning to the parameter tail. (#49)

## 6.0.1

Released on 2026-12-27.

- Include XML, MP4 and audio aliases in both lookup directions and recognize
  the `cjs` extension. Raw media types now use lowercase spelling. (#46, #48)
- Validate extension casing and reject wildcard or parameterized media types
  before generating the lookup indexes. (#47)
- Optimize skipping and counting entries in raw iterators. (#48)

## 6.0.0

Released on 2026-12-12. Requires Rust 1.95 or later and `mime` 0.3.18 or later.
Update the dependency requirement to `mime-infer = "6"` to adopt this release.

### Breaking changes

- Use `from_last_extension(path)` for the final path suffix and `from_ext(key)`
  for a raw key, including compound keys such as `exe.config`. Removed
  `from_path`, `MimeInfer::from_path`, and `MimeInfer::from_ext`. (#44)
- Remove the deprecated `infer_mime_type`, `infer_mime_type_opt`,
  `mime_str_for_path_ext`, `get_mime_type`, `get_mime_type_opt`, and
  `get_mime_type_str` wrappers. Use `.first()`, `.first_raw()`, or
  `.first_or_octet_stream()` on the appropriate inference instead. (#44)
- Remove `MimeInfer::count()` and `octet_stream()`. Use `.len()` for an
  inference's size and `mime::APPLICATION_OCTET_STREAM` for the binary fallback.
  Iterator `count()` methods remain available. (#44)

See the [5.x to 6.x migration table](https://github.com/salvo-rs/mime-infer/blob/v6.0.0/README.md#upgrading-from-5x).

### Validation and maintenance

- Validate MIME mappings during build generation, including ordered unique
  extension keys, bare parseable media types, and duplicate aliases. Share
  reverse-index generation and runtime lookup code across binary-search and
  PHF backends. (#43)
- Explicitly label the preferred media type separately from aliases for all
  43 multi-valued extensions, preserving extension keys, preferred values,
  alias order, and the static representation. (#45)
- Expand API and preferred-type regression coverage and update benchmarks to
  use `from_last_extension`.

Full changes: https://github.com/salvo-rs/mime-infer/compare/v5.0.0...v6.0.0

## 5.0.0

Requires Rust 1.95 or later and raises the minimum supported `mime` version to 0.3.18.

- Update the dependency requirement to `mime-infer = "5"` to adopt this release.
  Callers that use the first inferred type now receive `application/vnd.debian.binary-package`
  for `.deb` and `.udeb`, and `model/obj` for `.obj`. The Tgif type remains a
  candidate for `.obj`, and reverse lookup for `application/octet-stream` drops `.deb`.
- Recognize Wavefront material libraries, CBOR, KTX 2, Apache Parquet, SQLite
  (`.sqlite` and `.sqlite3`), and 3MF files in forward and reverse lookups.
- Add `Hash` for `MimeInfer` and a `const` empty constructor. The `is_empty`,
  `len`, `count`, and `first_raw` accessors can be used in constant expressions.
- Reduce reverse-table storage with checked 16-bit offsets. Reverse queries
  reuse validated ASCII keys, and parsed MIME queries retain structured suffixes
  while skipping the string input parser.
- Require unique extension entries across lookup backends and add benchmarks
  for shuffled lookups and parsed web paths.

## 4.1.0

Released on 2026-10-29. Requires Rust 1.95 or later and `mime` 0.3.17 or later.

- Add `Default` and `len` to `MimeInfer` and improve iterator behavior. Counting,
  skipping, and selecting MIME values avoid parsing discarded entries.
- Bound work for oversized extension and reverse MIME lookup inputs. Document
  Unicode case folding and the security limits of extension-based inference.
- Validate reverse MIME queries, including wildcards and parameters, and return
  sorted, deduplicated extension lists without runtime allocation.
- Correct registered MIME associations for calendar, image, document, archive,
  and Matroska formats; prefer current registrations while retaining applicable
  legacy aliases.
- Improve feature documentation and benchmark sampling. Test both lookup
  backends, with and without reverse mappings, on Windows and Linux, Rust 1.95
  and stable. Check the minimum supported `mime` dependency explicitly.
- Add dependency auditing and automated tag releases with verified crates.io
  packages and SHA-256 checksums attached to GitHub Releases.
