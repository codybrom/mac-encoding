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
//!
//! Each loop operates on one part of a stream. The one-shot functions in
//! [`crate::Encoding`] give all the input as one part. [`crate::Decoder`]
//! and [`crate::Encoder`] give the input in more than one part. Thus the two
//! interfaces use the same code, and they give the same result.

use alloc::borrow::Cow;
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
pub(crate) enum Step {
    /// A mapping: its decoder value and its number of bytes.
    Text(u16, usize),
    /// No mapping. The value is the number of bytes in the error.
    Error(usize),
    /// The byte can start a two-byte code, but the input stops after it. The
    /// decoder must keep the byte until the next part of the stream.
    Wait,
}

/// Decodes the code that starts with `byte`.
///
/// `next` is the byte after `byte`, if the input has one. `last` is true if
/// no more input comes after this input.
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
pub(crate) fn step(table: &Table, byte: u8, next: Option<u8>, last: bool) -> Step {
    let dec2 = table.dec2.filter(|dec2| dec2.starts_code(byte));
    if let Some(dec2) = dec2 {
        match next {
            Some(trail) => {
                let value = dec2.get(byte, trail);
                if value != UNMAPPED {
                    return Step::Text(value, 2);
                }
            }
            None if !last => return Step::Wait,
            None => {}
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

/// Tells you if `byte` alone is a complete code: it has a one-byte mapping,
/// no two-byte code starts with it, and it joins with no one-byte code
/// before it. Thus [`step`] gives `Text(_, 1)` for it, and the codes around
/// it have no effect. A lead byte of a CJK encoding has no one-byte
/// mapping. Thus the encoder never writes it alone, and a byte after it is
/// not part of the check.
pub(crate) fn is_one_byte_code(table: &Table, byte: u8) -> bool {
    let alone = |b: u8| table.dec1[usize::from(b)] != UNMAPPED;
    alone(byte)
        && !table.dec2.is_some_and(|dec2| dec2.starts_code(byte))
        && !(0..=u8::MAX).any(|before| alone(before) && joins(table, before, byte))
}

/// Tells you if the decoder reads `before` and `byte` as one two-byte code.
///
/// In Mac OS Devanagari, Gujarati, and Gurmukhi, a byte with a one-byte
/// mapping can also start a two-byte code. For example, in Mac OS
/// Devanagari, `0xE8` is VIRAMA, and `0xE8 0xE9` is VIRAMA and ZERO WIDTH
/// JOINER. If the encoder writes `0xE8` and then `0xE9`, the decoder reads
/// one code. Thus the encoder does not write a code that joins with the byte
/// before it.
fn joins(table: &Table, before: u8, byte: u8) -> bool {
    matches!(step(table, before, Some(byte), true), Step::Text(_, 2))
}

/// Gives the first byte of a code.
fn first_byte(code: u16) -> u8 {
    u8::try_from(code).unwrap_or(code.to_be_bytes()[0])
}

/// What the decoder does with a code that has no mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecodeMode {
    /// The "replacement" error mode of section 4.1: write U+FFFD.
    Replace,
    /// The "fatal" error mode of section 4.1: give an error.
    Fatal,
}

/// The condition of a decoder between two parts of a stream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DecodeState {
    /// A byte from the end of the last part that can start a two-byte code.
    pending: Option<u8>,
    /// The number of bytes before the current part, without `pending`.
    position: usize,
}

impl DecodeState {
    /// Tells you if the decoder keeps a byte.
    pub(crate) fn is_waiting(&self) -> bool {
        self.pending.is_some()
    }
}

/// Decodes one part of a stream. `mode` controls the codes with no mapping.
///
/// After the last part, or after an error, `state` is in its start
/// condition again.
pub(crate) fn decode(
    encoding: Encoding,
    state: &mut DecodeState,
    bytes: &[u8],
    last: bool,
    mode: DecodeMode,
) -> Result<String, DecodeError> {
    let table = encoding.table();
    let mut out = String::with_capacity(bytes.len() + 1);

    // The input is the byte that the state keeps, and then `bytes`.
    let first = state.pending.take();
    let at = |i: usize| match first {
        Some(byte) if i == 0 => Some(byte),
        Some(_) => bytes.get(i - 1).copied(),
        None => bytes.get(i).copied(),
    };

    let mut i = 0;
    while let Some(byte) = at(i) {
        match step(table, byte, at(i + 1), last) {
            Step::Text(value, len) => {
                push_value(&mut out, table, value);
                i += len;
            }
            Step::Error(len) => {
                if mode == DecodeMode::Fatal {
                    let error = DecodeError {
                        encoding,
                        byte,
                        index: state.position + i,
                        len,
                    };
                    *state = DecodeState::default();
                    return Err(error);
                }
                out.push(REPLACEMENT);
                i += len;
            }
            Step::Wait => {
                // Only the last byte of the input can wait, because `step`
                // gives `Wait` only if there is no next byte.
                state.pending = Some(byte);
                break;
            }
        }
    }

    state.position += i;
    if last {
        *state = DecodeState::default();
    }
    Ok(out)
}

/// Gives the texts in [`Table::seqs`] that start with `c`.
///
/// The function finds `c` in the short list [`Table::seq_index`]. Most code
/// points start no text. Thus most calls compare only numbers.
fn seqs_from(table: &Table, c: char) -> &'static [(&'static str, u16)] {
    let Ok(key) = u16::try_from(u32::from(c)) else {
        return &[];
    };
    let index = table.seq_index;
    match index.binary_search_by_key(&key, |(first, _)| *first) {
        Ok(i) => {
            let start = usize::from(index[i].1);
            let end = index
                .get(i + 1)
                .map_or(table.seqs.len(), |(_, s)| usize::from(*s));
            &table.seqs[start..end]
        }
        Err(_) => &[],
    }
}

/// Finds the one-code-point mapping for `c`.
fn encode_char(table: &Table, c: char) -> Option<u16> {
    let key = u16::try_from(u32::from(c)).ok()?;
    table
        .enc1
        .binary_search_by_key(&key, |(k, _)| *k)
        .ok()
        .map(|i| table.enc1[i].1)
}

// The Hangul jamo and syllables. Section 3.12 of The Unicode Standard gives
// these values and the formula in `compose_hangul`.
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11A7;
const S_BASE: u32 = 0xAC00;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
/// The length in UTF-8 of each jamo: three bytes.
const JAMO_LEN: usize = 3;

/// Gives the index of `c` if it is a leading consonant.
fn jamo_l(c: char) -> Option<u32> {
    (u32::from(c).checked_sub(L_BASE)).filter(|l| *l < L_COUNT)
}

/// Gives the index of `c` if it is a vowel.
fn jamo_v(c: char) -> Option<u32> {
    (u32::from(c).checked_sub(V_BASE)).filter(|v| *v < V_COUNT)
}

/// Gives the index of `c` if it is a trailing consonant. Index 0 is not a
/// consonant. It shows a syllable with no trailing consonant.
fn jamo_t(c: char) -> Option<u32> {
    (u32::from(c).checked_sub(T_BASE)).filter(|t| (1..T_COUNT).contains(t))
}

/// Tells you if `c` is a Hangul syllable with no trailing consonant. A
/// trailing consonant after it makes a different syllable.
fn syllable_lv(c: char) -> Option<u32> {
    let s = u32::from(c).checked_sub(S_BASE)?;
    (s < L_COUNT * V_COUNT * T_COUNT && s % T_COUNT == 0).then_some(u32::from(c))
}

/// Finds the code for the Hangul syllable at the start of `rest`, if `rest`
/// starts with decomposed jamo.
///
/// HFS+ keeps a Hangul syllable as two or three jamo. Mac OS Korean has codes
/// only for the syllables. For other characters, the generator adds the
/// decomposed forms to the table. It cannot do this for Hangul: Mac OS Korean
/// has 2,350 syllables, and the list of texts with more than one code point
/// has space for 2,047 texts. Refer to `SEQ_BASE` in `src/lib.rs`. Thus this
/// function uses the formula of Unicode. These forms are equivalent to a
/// syllable:
///
/// - a leading consonant and a vowel,
/// - a leading consonant, a vowel, and a trailing consonant,
/// - a syllable with no trailing consonant, and a trailing consonant.
///
/// The function tries the syllable with the trailing consonant first, and
/// then the syllable without it.
fn compose_hangul(table: &Table, rest: &str) -> Option<(u16, usize)> {
    hangul_forms(rest)
        .into_iter()
        .flatten()
        .find_map(|(syllable, len)| encode_char(table, syllable).map(|code| (code, len)))
}

/// Gives the syllables that the decomposed forms at the start of `rest`
/// make, and the number of bytes of `rest` for each syllable.
///
/// The first result is the syllable with a trailing consonant, if `rest`
/// has one. The second result is the syllable without it. A syllable alone
/// is not a decomposed form. Thus it gives no result. Refer to
/// [`compose_hangul`] for the forms.
fn hangul_forms(rest: &str) -> [Option<(char, usize)>; 2] {
    let mut chars = rest.chars();
    let Some(first) = chars.next() else {
        return [None, None];
    };
    let (lv, len) = match syllable_lv(first) {
        Some(lv) => (lv, first.len_utf8()),
        None => match (jamo_l(first), chars.next().and_then(jamo_v)) {
            (Some(l), Some(v)) => (S_BASE + (l * V_COUNT + v) * T_COUNT, 2 * JAMO_LEN),
            _ => return [None, None],
        },
    };
    let syllable = |value: u32| char::from_u32(value).expect("a Hangul syllable");
    let with_t = chars
        .next()
        .and_then(jamo_t)
        .map(|t| (syllable(lv + t), len + JAMO_LEN));
    let without_t = (len != first.len_utf8()).then(|| (syllable(lv), len));
    [with_t, without_t]
}

/// Finds the code for the longest mapping at the start of `rest`.
///
/// The result has the code and the number of bytes of `rest` that it
/// replaces. The function examines the mappings with more than one code
/// point first. Thus the longest mapping wins. For example, in Mac OS
/// Symbol, `®` with U+F87F after it is one byte. A `®` alone is a different
/// byte.
///
/// A text can start with a Hangul syllable in decomposed jamo. Then the
/// function also examines the texts that start with that syllable. For
/// example, in Mac OS Korean, `운` with U+20DE after it is the code
/// `0xAA41`. The same text with `운` as three jamo is also `0xAA41`.
fn encode_prefix(table: &Table, rest: &str) -> Option<(u16, usize)> {
    let c = rest.chars().next()?;
    let direct = seqs_from(table, c)
        .iter()
        .filter(|(text, _)| rest.starts_with(text))
        .map(|(text, code)| (*code, text.len()));
    let after_jamo = hangul_forms(rest)
        .into_iter()
        .flatten()
        .flat_map(|(syllable, len)| {
            seqs_from(table, syllable)
                .iter()
                .filter_map(move |(text, code)| {
                    let marks = &text[syllable.len_utf8()..];
                    rest[len..]
                        .starts_with(marks)
                        .then_some((*code, len + marks.len()))
                })
        });
    if let Some(longest) = direct.chain(after_jamo).max_by_key(|(_, len)| *len) {
        return Some(longest);
    }
    if let Some(found) = compose_hangul(table, rest) {
        return Some(found);
    }
    encode_char(table, c).map(|code| (code, c.len_utf8()))
}

/// Tells you if `rest` can be the start of a longer sequence.
///
/// If the input stops in a sequence, the encoder cannot know the longest
/// match before the next part. For example, in Mac OS Korean, `0` is byte
/// `0x30`. But `0` with U+20DE after it is the code `0xA541`. In Mac OS
/// Roman, `e` is byte `0x65`, but `e` with U+0301 after it is `é`, byte
/// `0x8E`.
fn can_grow(table: &Table, rest: &str) -> bool {
    let Some(c) = rest.chars().next() else {
        return false;
    };
    if rest.len() < table.seq_max
        && seqs_from(table, c)
            .iter()
            .any(|(text, _)| text.len() > rest.len() && text.starts_with(rest))
    {
        return true;
    }
    // A syllable in decomposed jamo, and then the start of a text that
    // starts with that syllable. Refer to `encode_prefix`.
    let grows_after_jamo = hangul_forms(rest)
        .into_iter()
        .flatten()
        .any(|(syllable, len)| {
            let tail = &rest[len..];
            seqs_from(table, syllable).iter().any(|(text, _)| {
                let marks = &text[syllable.len_utf8()..];
                marks.len() > tail.len() && marks.starts_with(tail)
            })
        });
    if grows_after_jamo {
        return true;
    }
    // A leading consonant, a leading consonant and a vowel, or a syllable
    // with no trailing consonant can become a different syllable with the
    // next jamo. Each of these forms has two jamo or fewer.
    if rest.len() > 2 * JAMO_LEN {
        return false;
    }
    let mut chars = rest.chars();
    let grows = match (chars.next(), chars.next(), chars.next()) {
        (Some(l), None, None) => jamo_l(l).is_some() || syllable_lv(l).is_some(),
        (Some(l), Some(v), None) => jamo_l(l).is_some() && jamo_v(v).is_some(),
        _ => false,
    };
    grows && has_hangul(table)
}

/// Tells you if the table has a Hangul syllable.
fn has_hangul(table: &Table) -> bool {
    let first = table.enc1.partition_point(|(k, _)| u32::from(*k) < S_BASE);
    table
        .enc1
        .get(first)
        .is_some_and(|(k, _)| u32::from(*k) < S_BASE + L_COUNT * V_COUNT * T_COUNT)
}

/// Writes a code: one byte, or a lead byte and a trail byte.
fn push_code(out: &mut Vec<u8>, code: u16) {
    match u8::try_from(code) {
        Ok(byte) => out.push(byte),
        Err(_) => out.extend_from_slice(&code.to_be_bytes()),
    }
}

/// The condition of an encoder between two parts of a stream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EncodeState {
    /// Text from the end of the last part that can start a sequence.
    pending: String,
    /// The number of bytes of text before the current part, without
    /// `pending`.
    position: usize,
    /// The last byte that the encoder wrote, if it is a one-byte code. A
    /// code that joins with this byte has no correct encoding. Refer to
    /// [`joins`].
    before: Option<u8>,
}

impl EncodeState {
    /// Tells you if the encoder keeps text.
    pub(crate) fn is_waiting(&self) -> bool {
        !self.pending.is_empty()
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
    /// Write this byte. The standard does not have this mode.
    Replace(u8),
}

/// Encodes one part of a stream. `mode` controls the code points with no
/// code.
///
/// This function does not do step 2 of section 9.2. The cause is the same as
/// for [`step`] and step 2 of the decoder.
///
/// If more than one code gives the same text, the lowest code wins. Refer to
/// [`Encoding::decode_is_lossy`] for the encodings with this condition.
///
/// After the last part, or after an error, `state` is in its start
/// condition again.
///
/// # Panics
///
/// The function panics if the mode is [`EncodeMode::Replace`] and its byte
/// is not a complete one-byte code. Refer to [`is_one_byte_code`]. A
/// different byte gives bytes that do not decode, or bytes that join with the
/// next code.
pub(crate) fn encode(
    encoding: Encoding,
    state: &mut EncodeState,
    text: &str,
    last: bool,
    mode: EncodeMode,
) -> Result<Vec<u8>, EncodeError> {
    let table = encoding.table();
    if let EncodeMode::Replace(byte) = mode {
        assert!(
            is_one_byte_code(table, byte),
            "the replacement byte {byte:#04X} is not a one-byte code of {encoding}"
        );
    }
    let input: Cow<'_, str> = if state.pending.is_empty() {
        Cow::Borrowed(text)
    } else {
        let mut joined = core::mem::take(&mut state.pending);
        joined.push_str(text);
        Cow::Owned(joined)
    };
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    let mut before = state.before;

    while i < input.len() {
        let rest = &input[i..];
        if !last && can_grow(table, rest) {
            break;
        }
        // A code that joins with the byte before it decodes to different
        // text. Thus the character has no code at this position.
        let found = encode_prefix(table, rest)
            .filter(|(code, _)| !before.is_some_and(|b| joins(table, b, first_byte(*code))));
        match found {
            Some((code, consumed)) => {
                push_code(&mut out, code);
                before = u8::try_from(code).ok();
                i += consumed;
            }
            None => {
                let c = rest.chars().next().expect("index is on a char boundary");
                match mode {
                    EncodeMode::Fatal => {
                        // Step 4 of section 9.2: return error with codePoint.
                        let error = EncodeError {
                            encoding,
                            code_point: c,
                            index: state.position + i,
                        };
                        *state = EncodeState::default();
                        return Err(error);
                    }
                    EncodeMode::Html => {
                        out.extend_from_slice(b"&#");
                        // For a u32, `to_string` gives the shortest base-ten
                        // form.
                        out.extend_from_slice(u32::from(c).to_string().as_bytes());
                        out.push(b';');
                        before = Some(b';');
                    }
                    EncodeMode::Replace(byte) => {
                        out.push(byte);
                        before = Some(byte);
                    }
                }
                i += c.len_utf8();
            }
        }
    }

    if last {
        *state = EncodeState::default();
    } else {
        state.pending = input[i..].to_string();
        state.position += i;
        state.before = before;
    }
    Ok(out)
}
