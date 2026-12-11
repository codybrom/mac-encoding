//! The decode and encode loops. All encodings use them.
//!
//! For a single-byte encoding, these loops obey the single-byte decoder in
//! section 9.1 of the standard and the single-byte encoder in section 9.2.
//! There are two differences, because Apple's tables make them necessary.
//! A comment gives each difference at the correct location.
//! [`crate::Encoding`] tells you which encodings have these conditions.
//!
//! The standard does not have the four CJK encodings. For their lead bytes,
//! the decoder uses the error rule of the multi-byte decoders in the
//! standard. Refer to [`step`].

use alloc::string::{String, ToString as _};
use alloc::vec::Vec;

use crate::{DecodeError, EncodeError, Encoding, Table, SEQ_BASE, UNMAPPED};

/// U+FFFD. The "replacement" error mode in section 4.1 writes this character.
const REPLACEMENT: char = '\u{FFFD}';

/// Writes the text for a decoder value. The value must not be [`UNMAPPED`].
fn push_value(out: &mut String, table: &Table, value: u16) {
    if (SEQ_BASE..UNMAPPED).contains(&value) {
        out.push_str(table.seqs[usize::from(value - SEQ_BASE)].0);
    } else {
        // A value outside the surrogate range is always a code point.
        out.extend(char::from_u32(u32::from(value)));
    }
}

/// The result of one step of the decoder.
enum Step {
    /// A mapping: its decoder value and its number of bytes.
    Text(u16, usize),
    /// No mapping. The value is the number of bytes in the error.
    Error(usize),
}

/// Decodes the code that starts with `byte`.
///
/// `next` is the byte after `byte`, if the input has one.
///
/// This function does not do step 2 of section 9.1. That step says "if byte
/// is an ASCII byte, then return a code point whose value is byte". Mac OS
/// Dingbats, Symbol, Keyboard, and Japanese have other characters in the
/// range `0x20..=0x7E`. For example, Mac OS Symbol has GREEK CAPITAL LETTER
/// ALPHA at byte `0x41`. Step 2 gives the wrong character for these four
/// encodings. The table gives the same result as step 2 for all the other
/// encodings.
///
/// The function examines the two-byte codes first. Thus the longest match
/// wins. If not, the decoder reads a two-byte code as two one-byte codes.
///
/// A lead byte of a CJK encoding has no meaning alone. If the byte after it
/// does not complete a code, the decoder gives one error. This is the rule
/// of the Shift_JIS, Big5, and EUC-KR decoders in the standard. If the next
/// byte is an ASCII byte, the decoder reads it again as a new code. If not,
/// the next byte is part of the error.
fn step(table: &Table, byte: u8, next: Option<u8>) -> Step {
    let dec2 = table.dec2.filter(|dec2| dec2.starts_code(byte));
    if let (Some(dec2), Some(trail)) = (dec2, next) {
        let value = dec2.get(byte, trail);
        if value != UNMAPPED {
            return Step::Text(value, 2);
        }
    }

    let value = table.dec1[usize::from(byte)];
    if value != UNMAPPED {
        return Step::Text(value, 1);
    }

    // Step 4 of section 9.1: the index has no code point for this byte. A
    // byte with no one-byte mapping that starts a two-byte code is a lead
    // byte.
    let takes_next = dec2.is_some() && next.is_some_and(|b| !b.is_ascii());
    Step::Error(if takes_next { 2 } else { 1 })
}

/// What the decoder does with a code that has no mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecodeMode {
    /// The "replacement" error mode of section 4.1: write U+FFFD.
    Replace,
    /// The "fatal" error mode of section 4.1: give an error.
    Fatal,
}

/// Decodes `bytes`. `mode` controls the codes with no mapping.
pub(crate) fn decode(
    encoding: Encoding,
    bytes: &[u8],
    mode: DecodeMode,
) -> Result<String, DecodeError> {
    let table = encoding.table();
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        match step(table, byte, bytes.get(i + 1).copied()) {
            Step::Text(value, len) => {
                push_value(&mut out, table, value);
                i += len;
            }
            Step::Error(len) => {
                if mode == DecodeMode::Fatal {
                    return Err(DecodeError {
                        encoding,
                        byte,
                        index: i,
                        len,
                    });
                }
                out.push(REPLACEMENT);
                i += len;
            }
        }
    }
    Ok(out)
}

/// Finds the code for the longest mapping at the start of `rest`.
///
/// The result has the code and the number of bytes of `rest` that it
/// replaces. The function examines the mappings with more than one code
/// point first. Thus the longest mapping wins. For example, in Mac OS
/// Symbol, `®` with U+F87F after it is one byte. A `®` alone is a different
/// byte.
fn encode_prefix(table: &Table, rest: &str) -> Option<(u16, usize)> {
    let c = rest.chars().next()?;
    let first = &rest[..c.len_utf8()];

    // The list is in text sequence. Thus the texts that start with `first`
    // are adjacent, and the first of them is the first text that is not
    // less than `first`. Mac OS Korean has more than 800 such texts. Thus
    // a binary search is necessary.
    let start = table.seqs.partition_point(|(text, _)| *text < first);
    let longest = table.seqs[start..]
        .iter()
        .take_while(|(text, _)| text.starts_with(first))
        .filter(|(text, _)| rest.starts_with(text))
        .max_by_key(|(text, _)| text.len());
    if let Some((text, code)) = longest {
        return Some((*code, text.len()));
    }

    let key = u16::try_from(u32::from(c)).ok()?;
    table
        .enc1
        .binary_search_by_key(&key, |(k, _)| *k)
        .ok()
        .map(|i| (table.enc1[i].1, c.len_utf8()))
}

/// Writes a code: one byte, or a lead byte and a trail byte.
fn push_code(out: &mut Vec<u8>, code: u16) {
    match u8::try_from(code) {
        Ok(byte) => out.push(byte),
        Err(_) => out.extend_from_slice(&code.to_be_bytes()),
    }
}

/// What the encoder does with a code point that has no code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EncodeMode {
    /// The "fatal" error mode of section 4.1: give an error.
    Fatal,
    /// The "html" error mode of section 4.1: write `&#`, then the value of
    /// the code point in base ten, then `;`.
    Html,
}

/// Encodes `text`. `mode` controls the code points with no code.
///
/// This function does not do step 2 of section 9.2. The cause is the same as
/// for [`step`] and step 2 of the decoder.
///
/// If more than one code gives the same text, the lowest code wins. Refer to
/// [`Encoding::decode_is_lossy`] for the encodings with this condition.
pub(crate) fn encode(
    encoding: Encoding,
    text: &str,
    mode: EncodeMode,
) -> Result<Vec<u8>, EncodeError> {
    let table = encoding.table();
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;

    while i < text.len() {
        let rest = &text[i..];
        match encode_prefix(table, rest) {
            Some((code, consumed)) => {
                push_code(&mut out, code);
                i += consumed;
            }
            None => {
                let c = rest.chars().next().expect("index is on a char boundary");
                match mode {
                    EncodeMode::Fatal => {
                        // Step 4 of section 9.2: return error with codePoint.
                        return Err(EncodeError {
                            encoding,
                            code_point: c,
                            index: i,
                        });
                    }
                    EncodeMode::Html => {
                        out.extend_from_slice(b"&#");
                        // For a u32, `to_string` gives the shortest base-ten
                        // form.
                        out.extend_from_slice(u32::from(c).to_string().as_bytes());
                        out.push(b';');
                    }
                }
                i += c.len_utf8();
            }
        }
    }

    Ok(out)
}
