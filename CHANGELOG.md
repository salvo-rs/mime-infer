# Changelog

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
