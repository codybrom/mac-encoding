//! Measures the speed of each encoding.
//!
//! ```text
//! cargo run --release --example throughput
//! cargo run --release --example throughput -- japanese korean
//! ```
//!
//! For each encoding, this program makes approximately 4 MB of correct bytes
//! from all the codes in the table. Then it decodes the bytes, and it encodes
//! the text again. It writes the speed of each operation in MB of bytes for
//! each second. It also does the operations with a `Decoder` and an `Encoder`
//! that get the input in parts of 4 KB.
//!
//! The crate has no dependencies. Thus this program uses `std::time` and not
//! a benchmark crate. Run it a few times, and compare the results on one
//! computer only.

use std::hint::black_box;
use std::time::{Duration, Instant};

use mac_encoding::Encoding;

/// The size of the input for each encoding.
const TARGET: usize = 4 << 20;

/// The size of each part for the `Decoder` and the `Encoder`.
const PART: usize = 4 << 10;

/// Gives correct bytes that contain each code of the encoding.
fn sample(encoding: Encoding) -> Vec<u8> {
    let mut codes: Vec<Vec<u8>> = Vec::new();
    for lead in 0..=0xFFu8 {
        if encoding.decode_strict(&[lead]).is_ok() {
            codes.push(vec![lead]);
            continue;
        }
        for trail in 0..=0xFFu8 {
            if encoding.decode_strict(&[lead, trail]).is_ok() {
                codes.push(vec![lead, trail]);
            }
        }
    }
    let mut out = Vec::with_capacity(TARGET + 2);
    while out.len() < TARGET {
        for code in &codes {
            out.extend_from_slice(code);
        }
    }
    out
}

/// Does `operation` again and again for 300 ms. Gives the speed in MB of
/// `bytes` for each second.
fn speed(bytes: usize, mut operation: impl FnMut()) -> f64 {
    let start = Instant::now();
    let mut count = 0u32;
    while start.elapsed() < Duration::from_millis(300) {
        operation();
        count += 1;
    }
    let seconds = start.elapsed().as_secs_f64();
    (bytes as f64 * f64::from(count)) / seconds / 1e6
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    println!(
        "{:<28} {:>10} {:>10} {:>10} {:>10}",
        "encoding", "decode", "encode", "dec 4 KB", "enc 4 KB"
    );
    for encoding in mac_encoding::ALL.iter().copied() {
        if !wanted.is_empty() && !wanted.iter().any(|w| w == encoding.id()) {
            continue;
        }
        let bytes = sample(encoding);
        let text = encoding.decode(&bytes);
        assert_eq!(encoding.decode_strict(&bytes).as_ref(), Ok(&text));

        let decode = speed(bytes.len(), || {
            black_box(encoding.decode(black_box(&bytes)));
        });
        let encode = speed(bytes.len(), || {
            black_box(encoding.encode(black_box(&text)).unwrap());
        });
        let decode_parts = speed(bytes.len(), || {
            let mut decoder = encoding.new_decoder();
            for part in bytes.chunks(PART) {
                black_box(decoder.decode(part, false));
            }
            black_box(decoder.decode(&[], true));
        });
        let encode_parts = speed(bytes.len(), || {
            let mut encoder = encoding.new_encoder();
            let mut start = 0;
            while start < text.len() {
                let mut end = (start + PART).min(text.len());
                while !text.is_char_boundary(end) {
                    end += 1;
                }
                black_box(encoder.encode(&text[start..end], false).unwrap());
                start = end;
            }
            black_box(encoder.encode("", true).unwrap());
        });

        println!(
            "{:<28} {decode:>7.0} MB/s {encode:>5.0} MB/s {decode_parts:>5.0} MB/s {encode_parts:>5.0} MB/s",
            encoding.apple_name()
        );
    }
}
