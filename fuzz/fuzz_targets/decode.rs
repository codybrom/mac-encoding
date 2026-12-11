//! Fuzzes the decoder. The first byte selects the encoding, and the second
//! byte selects the positions of the parts. The other bytes are the input.
//!
//! Do `cargo +nightly fuzz run decode` in the repository.

#![no_main]

use libfuzzer_sys::fuzz_target;
use mac_encoding::ALL;

fuzz_target!(|data: &[u8]| {
    let [select, cuts, bytes @ ..] = data else {
        return;
    };
    let encoding = ALL[usize::from(*select) % ALL.len()];

    // The decoder writes U+FFFD only for an error. No table maps U+FFFD.
    let text = encoding.decode(bytes);
    let strict = encoding.decode_strict(bytes);
    assert_eq!(strict.is_ok(), !text.contains('\u{FFFD}'));
    if let Ok(strict) = &strict {
        assert_eq!(strict, &text);
    }

    // The same result for the input in parts.
    let step = usize::from(*cuts % 7) + 1;
    let mut decoder = encoding.new_decoder();
    let mut joined = String::new();
    let parts: Vec<&[u8]> = bytes.chunks(step).collect();
    for (n, part) in parts.iter().enumerate() {
        joined.push_str(&decoder.decode(part, n + 1 == parts.len()));
    }
    if !parts.is_empty() {
        assert_eq!(joined, text);
    }

    // The codes join to the input, and the boundaries are in sequence.
    let codes: Vec<&[u8]> = encoding.codes(bytes).collect();
    assert_eq!(codes.concat(), bytes);
    for index in 0..=bytes.len() {
        assert!(encoding.floor_code_boundary(bytes, index) <= index);
    }
    let _ = encoding.decode_pascal(bytes);

    // Text that the decoder writes encodes to bytes that show the same text.
    if let Ok(encoded) = encoding.encode(&text) {
        assert_eq!(encoding.decode(&encoded), text);
    }
});
