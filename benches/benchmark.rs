use divan::{Bencher, black_box, counter::ItemsCount};
use mime_infer::{from_ext, from_last_extension};

include!("../src/mime_types.rs");

fn main() {
    divan::main();
}

// Batch timings include one lookup per table entry. The item counter reports
// lookup throughput; the displayed time is for the entire batch.
#[divan::bench]
fn from_ext_lowercase_raw(bencher: Bencher) {
    bencher
        .counter(ItemsCount::new(MIME_TYPES.len()))
        .bench(|| {
            for (ext, _) in MIME_TYPES {
                black_box(from_ext(black_box(ext)).first_raw());
            }
        });
}

#[divan::bench]
fn from_ext_shuffled_raw(bencher: Bencher) {
    let mut extensions: Vec<_> = MIME_TYPES.iter().map(|&(ext, _)| ext).collect();
    // Fixed-seed Fisher-Yates shuffle outside the timer for reproducible access order.
    let mut state = 42u32;
    for i in (1..extensions.len()).rev() {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let j = (u64::from(state) * (i as u64 + 1)) >> 32;
        extensions.swap(i, j as usize);
    }
    bencher
        .counter(ItemsCount::new(extensions.len()))
        .bench(|| {
            for &ext in &extensions {
                black_box(from_ext(black_box(ext)).first_raw());
            }
        });
}

// Each batch represents one request per path, with no assumed traffic weighting.
#[divan::bench(args = ["web", "fallback"], sample_size = 128)]
fn from_last_extension_parsed(bencher: Bencher, group: &str) {
    let paths: &[&str] = match group {
        "web" => &[
            "index.html",
            "app.js",
            "site.css",
            "logo.png",
            "photo.webp",
            "icon.svg",
            "font.woff2",
            "data.json",
            "favicon.ico",
            "app.js.map",
        ],
        "fallback" => &["photo.webp", "favicon.ico", "module.wasm", "image.avif"],
        _ => unreachable!(),
    };
    bencher.counter(ItemsCount::new(paths.len())).bench(|| {
        for &path in paths {
            black_box(from_last_extension(black_box(path)).first());
        }
    });
}

#[divan::bench]
fn from_ext_uppercase_raw(bencher: Bencher) {
    // Prepare all strings before entering the measured closure, matching the
    // lowercase benchmark's scope: lookup only, without conversion/allocation.
    let uppercased: Vec<_> = MIME_TYPES
        .iter()
        .map(|(ext, _)| ext.to_ascii_uppercase())
        .collect();

    bencher
        .counter(ItemsCount::new(uppercased.len()))
        .bench(|| {
            for ext in &uppercased {
                black_box(from_ext(black_box(ext)).first_raw());
            }
        });
}

#[divan::bench]
fn from_ext_lowercase_parsed(bencher: Bencher) {
    bencher
        .counter(ItemsCount::new(MIME_TYPES.len()))
        .bench(|| {
            for (ext, _) in MIME_TYPES {
                // Include parsing and dropping each returned Mime, as a caller of
                // first() would, to compare with the raw-string API separately.
                black_box(from_ext(black_box(ext)).first());
            }
        });
}

// Prepare the inference outside the timer to isolate adapter consumption from
// lookup. Item counters report adapter operations, including any returned
// Mime's parse and drop. These inputs cover empty, single, and multiple values.
#[divan::bench(args = ["unknown-extension", "txt", "ttf"])]
fn parsed_iter_count(bencher: Bencher, ext: &str) {
    let inferred = from_ext(ext);
    bencher.counter(ItemsCount::new(1usize)).bench(|| {
        black_box(black_box(inferred).iter().count());
    });
}

#[divan::bench(args = ["unknown-extension", "txt", "ttf"])]
fn parsed_iter_last(bencher: Bencher, ext: &str) {
    let inferred = from_ext(ext);
    bencher.counter(ItemsCount::new(1usize)).bench(|| {
        black_box(black_box(inferred).iter().last());
    });
}

// For ttf, index 1 skips a MIME value; index 3 is past the end. Both selectors
// also exercise these cases on empty and single-value inferences.
#[divan::bench(args = ["unknown-extension", "txt", "ttf"])]
fn parsed_iter_nth(bencher: Bencher, ext: &str) {
    let inferred = from_ext(ext);
    bencher.counter(ItemsCount::new(2usize)).bench(|| {
        black_box(black_box(inferred).iter().nth(black_box(1)));
        black_box(black_box(inferred).iter().nth(black_box(3)));
    });
}

#[divan::bench(args = ["unknown-extension", "txt", "ttf"])]
fn parsed_iter_nth_back(bencher: Bencher, ext: &str) {
    let inferred = from_ext(ext);
    bencher.counter(ItemsCount::new(2usize)).bench(|| {
        black_box(black_box(inferred).iter().nth_back(black_box(1)));
        black_box(black_box(inferred).iter().nth_back(black_box(3)));
    });
}

#[divan::bench(args = ["unknown-extension", "", ".txt"], sample_size = 256)]
fn from_ext_unknown(bencher: Bencher, ext: &str) {
    bencher.counter(ItemsCount::new(1usize)).bench(|| {
        black_box(from_ext(black_box(ext)).first_raw());
    });
}

// Let Divan batch fast length rejections above the timer's resolution. Each
// input is allocated once outside the timer and reused across iterations.
#[divan::bench(args = [256, 4096, 1_000_000], sample_count = 50)]
fn from_ext_long_unknown(bencher: Bencher, len: usize) {
    let ext = "z".repeat(len);
    bencher.counter(ItemsCount::new(1usize)).bench(|| {
        black_box(from_ext(black_box(ext.as_str())).first_raw());
    });
}

#[divan::bench(args = ["\u{212a}tx", "\u{017f}vg", "\u{fb02}ac"])]
fn from_ext_unicode(bencher: Bencher, ext: &str) {
    bencher.counter(ItemsCount::new(1usize)).bench(|| {
        black_box(from_ext(black_box(ext)).first_raw());
    });
}

#[divan::bench]
fn from_last_extension_raw(bencher: Bencher) {
    let paths: Vec<_> = MIME_TYPES
        .iter()
        .map(|(ext, _)| format!("/assets/file.{ext}"))
        .collect();
    bencher.counter(ItemsCount::new(paths.len())).bench(|| {
        for path in &paths {
            black_box(from_last_extension(black_box(path)).first_raw());
        }
    });
}

#[cfg(feature = "rev-map")]
#[divan::bench(args = ["text/plain", "application/x-unknown", "text/*", "application/*", "*/*"], sample_size = 256)]
fn reverse_lookup(bencher: Bencher, mime: &str) {
    bencher.counter(ItemsCount::new(1usize)).bench(|| {
        black_box(mime_infer::get_mime_extensions_str(black_box(mime)));
    });
}
