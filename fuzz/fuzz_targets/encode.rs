//! Fuzzes the encoder. The first byte selects the encoding, and the second
//! byte selects the positions of the parts. The other bytes, if they are
//! UTF-8, are the text.
//!
//! Do `cargo +nightly fuzz run encode` in the repository.

#![no_main]

use libfuzzer_sys::fuzz_target;
use mac_encoding::ALL;
use unicode_normalization::UnicodeNormalization;

fuzz_target!(|data: &[u8]| {
    let [select, cuts, rest @ ..] = data else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let encoding = ALL[usize::from(*select) % ALL.len()];
    // `?`, or the next ASCII byte that is a one-byte code. Mac OS Keyboard
    // has no `?`.
    let replacement = (b'?'..=b'~')
        .find(|&b| encoding.is_one_byte_code(b))
        .expect("each encoding has a one-byte code from `?` to `~`");

    match encoding.encode(text) {
        // The bytes show the same text, or a canonically equivalent text.
        Ok(bytes) => {
            let shown = encoding.decode(&bytes);
            assert!(
                shown.nfd().eq(text.nfd()),
                "{encoding}: {text:?} shows {shown:?}"
            );
        }
        Err(error) => {
            assert_eq!(text[error.index..].chars().next(), Some(error.code_point));
        }
    }

    // The three modes give the same result for the text in parts.
    let mut ends: Vec<usize> = (1..=text.len())
        .filter(|i| text.is_char_boundary(*i))
        .step_by(usize::from(*cuts % 5) + 1)
        .collect();
    if ends.last() != Some(&text.len()) {
        ends.push(text.len());
    }
    let mut parts = Vec::new();
    let mut start = 0;
    for end in ends {
        parts.push(&text[start..end]);
        start = end;
    }

    let mut encoder = encoding.new_encoder();
    let mut html = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        html.extend(encoder.encode_html(part, n + 1 == parts.len()));
    }
    assert_eq!(html, encoding.encode_html(text));

    let mut encoder = encoding.new_encoder();
    let mut replaced = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        replaced.extend(encoder.encode_with_replacement(part, n + 1 == parts.len(), replacement));
    }
    assert_eq!(
        replaced,
        encoding.encode_with_replacement(text, replacement)
    );

    let mut encoder = encoding.new_encoder();
    let mut strict = Ok(Vec::new());
    for (n, part) in parts.iter().enumerate() {
        match encoder.encode(part, n + 1 == parts.len()) {
            Ok(bytes) => strict.as_mut().unwrap().extend(bytes),
            Err(error) => {
                strict = Err(error);
                break;
            }
        }
    }
    assert_eq!(strict, encoding.encode(text));
});
