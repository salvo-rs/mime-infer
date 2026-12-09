# mime-infer

[![Rust](https://github.com/salvo-rs/mime-infer/actions/workflows/rust.yml/badge.svg?branch=main)](https://github.com/salvo-rs/mime-infer/actions/workflows/rust.yml)
[![Crates.io](https://img.shields.io/crates/v/mime-infer.svg)](https://crates.io/crates/mime-infer)
[![Documentation](https://docs.rs/mime-infer/badge.svg)](https://docs.rs/mime-infer/)
[![License](https://img.shields.io/crates/l/mime-infer.svg)](LICENSE)

MIME/MediaType inference by file extension.
Uses a static map of known file extension -> MIME type mappings.

##### Required Rust Version: 1.95

#### [Documentation](https://docs.rs/mime-infer/)

### Features and binary size

- `rev-map` is enabled by default and provides `get_extensions`,
  `get_mime_extensions`, and `get_mime_extensions_str` for MIME-to-extension queries.
- `phf-map` selects perfect-hash lookup instead of binary search. It can be used
  with or without `rev-map`.

If only `from_ext` or `from_path` is needed, disable the default reverse mappings:

```toml
mime-infer = { version = "4.1.0", default-features = false }
```

To also select perfect-hash lookup, add `features = ["phf-map"]` to that dependency.
Cargo features are additive: another dependency enabling `rev-map` on the same
crate version will enable the reverse APIs and tables for the combined build.

Reverse queries return static slices without allocating at runtime. Their tables
include separate sorted, deduplicated lists for wildcard queries. These lists
have a static-data cost when linked into an application. Unused tables may be
removed by the linker, so compare final application binaries with the same target
and build profile; a library archive's size is not the application's size cost.

### Versioning

Due to a mistaken premature release, `mime_infer` currently publicly depends on a pre-1.0 `mime`,
which means `mime` upgrades are breaking changes and necessitate a major version bump. 
Refer to the following table to find a version of `mime_infer` which matches your version of `mime`:

| `mime` version | `mime_infer` version |
|----------------|----------------------|
| `0.1.x, 0.2.x` | `1.x.y` |
| `0.3.x`        | `2.x.y` and later current releases |

#### Note: MIME Types Returned Are Not Stable/Guaranteed
The media types returned for a given extension are not considered to be part of the crate's
 stable API and are often updated in patch (`x.y.z + 1`) releases to be as correct as possible. MIME
 changes are backported to previous major releases on a best-effort basis.
 
Note that only the extensions of paths/filenames are inspected in order to infer the MIME type. The
file that may or may not reside at that path may or may not be a valid file of the returned MIME type.
Be wary of unsafe or un-validated assumptions about file structure or length.

Extension matching uses Unicode case folding, including for non-ASCII input. For example,
`jſ` matches `js`, `ſvg` matches `svg`, and `Kml` matches `kml`. This applies to both
`from_ext` and the extension extracted by `from_path`. Applications that require ASCII-only
filenames or extension allowlists must validate that requirement separately.

An extension may also have multiple applicable MIME types. When more than one is returned, the first
is considered to be the most "correct"--see below for elaboration.

### Benchmarks

Run `cargo bench --bench benchmark` for binary-search lookups and
`cargo bench --bench benchmark --features phf-map` for PHF lookups. Use the same
feature set, machine, and sampling options when comparing changes. Add
`--no-default-features` to measure without reverse mappings.

Inputs, including uppercase extensions and file paths, are prepared outside the
timed closures. Full-table benchmarks use sorted or fixed-seed shuffled order.
`from_path_parsed` measures batches of ten common web paths or four paths
that require MIME parsing. Each path has equal weight within its batch.
Use the item counter for per-lookup throughput. Separate cases cover parsing, unknown and
Unicode extensions, long inputs, paths, and reverse lookups when enabled.
Long-input cases use 50 samples with adaptive batch sizes so fast length
rejections can be measured above the timer's resolution. Each input is allocated
once and reused across iterations.
For a quick execution check, append `-- --sample-count 3 --sample-size 1`.
That override checks execution only; single-lookup samples may be below the
timer's resolution and should not be used to compare performance.

Contributing
-----------

#### Adding or correcting MIME types for extensions

Is the MIME type for a file extension wrong or missing? Great! 
Well, not great for us, but great for you if you'd like to open a pull request! 

The file extension -> MIME type mappings are listed in `src/mime_types.rs`. 
**The list is sorted lexicographically by file extension, and all extensions are lowercase (where applicable).** 
The former is necessary to support fallback to binary search when the 
`phf-map` feature is turned off, and for the maintainers' sanity.
The latter is only for consistency's sake; the search is case-insensitive.

Simply add or update the appropriate string pair(s) to make the correction(s) needed. 
Run `cargo test` to make sure the library continues to work correctly.

#### Important! Citing the corrected MIME type 

When opening a pull request, please include a link to an official document or RFC noting 
the correct MIME type for the file type in question **in the commit message** so
that the commit history can be used as an audit trail.

Though we're only inferring here, we like to be as correct as we can.
It makes it much easier to vet your contribution if we don't have to search for corroborating material.

#### Multiple MIME types per extension
As of `2.0.0`, multiple MIME types per extension are supported. The first MIME type in the list for 
a given extension should be the most "correct" so users who only care about getting a single MIME 
type can use the `first*()` methods.

The definition of "correct" is open to debate, however. In the author's opinion this should be 
whatever is defined by the latest IETF RFC for the given file format, or otherwise explicitly 
supersedes all others.

If an official IANA registration replaces an older "experimental" style media type, please
place the new type before the old type in the list, but keep the old type for reference:

```
- ("md", &["text/x-markdown"]),
+ ("md", &["text/markdown", "text/x-markdown"]),
```

#### Changes to the API or operation of the crate

We're open to changes to the crate's API or its inner workings, breaking or not, if it improves the overall operation, efficiency, or ergonomics of the crate. However, it would be a good idea to open an issue on the repository so we can discuss your proposed changes and decide how best to approach them.


License
-------

MIT (See the `LICENSE` file in this repository for more information.)
