//! This crate changes text between Apple's classic Mac OS encodings and
//! Unicode.
//!
//! Apple wrote the mappings and publishes them as mapping files. The
//! generator in `tools/generate-tables` reads those files and writes the
//! tables in `src/tables.rs`. The decode and encode operations obey the WHATWG
//! [Encoding Standard](https://encoding.spec.whatwg.org/), sections 9.1 and
//! 9.2. Thus this crate and a web browser give the same result for each
//! encoding in the standard.
//!
//! The crate has 25 encodings. 21 of them are single-byte encodings. The
//! other four are the CJK encodings: Japanese, Chinese Simplified, Chinese
//! Traditional, and Korean. Refer to [the CJK encodings](#the-cjk-encodings).
//! The crate also has seven old variants of the single-byte encodings, from
//! before the euro sign. Refer to [old variants](#old-variants). [`ALL`] has
//! all 32.
//!
//! ```
//! use mac_encoding::Encoding;
//!
//! // A resource type code goes through Mac OS Roman and comes back.
//! assert_eq!(Encoding::Roman.decode(b"CODE"), "CODE");
//! assert_eq!(Encoding::Roman.encode("CODE").unwrap(), b"CODE");
//!
//! // The standard calls this encoding `macintosh`.
//! assert_eq!(Encoding::from_label("X-Mac-Roman"), Some(Encoding::Roman));
//! ```
//!
//! # The encodings in the standard
//!
//! The standard gives a name to only two of these encodings. Mac OS Roman is
//! `macintosh` and Mac OS Cyrillic is `x-mac-cyrillic`. The other
//! encodings have no name in the standard. Use [`Encoding::from_id`] for
//! them and [`Encoding::from_label`] for the other two.
//!
//! In the standard, `x-mac-cyrillic` also has the label `x-mac-ukrainian`.
//! This agrees with Apple. The mapping file `UKRAINE.TXT` tells us that Mac
//! OS 9 put the Ukrainian characters into Mac OS Cyrillic. Thus this crate
//! has no Ukrainian encoding, because Apple supplies no mapping file for it.
//!
//! # Two conditions that the standard does not include
//!
//! Section 9.1 permits a decoder to answer an ASCII byte with the same
//! value. This is not correct for four of these encodings. Mac OS Symbol has
//! GREEK CAPITAL LETTER ALPHA at byte `0x41`. Mac OS Dingbats and Mac OS
//! Keyboard also give other characters to many bytes in that range. Mac OS
//! Japanese has YEN SIGN at byte `0x5C`. Thus the decoder always uses the
//! table. For the other encodings, the table gives
//! the same result as the rule in the standard.
//!
//! Section 9 also has this rule: one byte gives one code point or none.
//! Apple's tables do not obey that rule. Mac OS Thai gives a character
//! and its position as two code points. Mac OS Devanagari, Gujarati, and
//! Gurmukhi give a two-byte code to some ligatures. Some CJK codes give a
//! sequence of code points. For example, in Mac OS Korean, the code `0xA541`
//! is DIGIT ZERO and COMBINING ENCLOSING SQUARE. The decoder and the encoder
//! both use the longest match first. Thus these mappings are correct in the
//! two directions.
//!
//! In Mac OS Devanagari, Gujarati, and Gurmukhi, a byte with a one-byte
//! mapping can also start a two-byte code. For example, in Mac OS
//! Devanagari, `0xE8` is VIRAMA, and `0xE8 0xE9` is VIRAMA and ZERO WIDTH
//! JOINER. Alone, `0xE9` is NUKTA. Thus VIRAMA and then NUKTA has no correct
//! encoding. The encoder does not write a code that joins with the byte
//! before it. It gives an error for NUKTA at that position.
//!
//! # The CJK encodings
//!
//! The standard does not have these four encodings. Its `Shift_JIS`, `GBK`,
//! `Big5`, and `EUC-KR` are different mappings. Apple's encodings extend
//! those standards, and Apple's mapping files are the source of these
//! tables.
//!
//! Each CJK encoding has one-byte codes and two-byte codes. A two-byte code
//! starts with a lead byte. A lead byte alone has no meaning. If the byte
//! after a lead byte does not complete a code, the decoder gives one error.
//! This is the rule of the `Shift_JIS`, `Big5`, and `EUC-KR` decoders in the
//! standard. If the next byte is an ASCII byte, the decoder reads it again as
//! a new code. If not, the next byte is part of the error.
//!
//! ```
//! # #[cfg(feature = "cjk")] {
//! use mac_encoding::Encoding;
//!
//! assert_eq!(Encoding::Japanese.decode(&[0x88, 0xEA]), "\u{4E00}");
//! // 0x8120 is not a code. The space is read again.
//! assert_eq!(Encoding::Japanese.decode(&[0x81, 0x20]), "\u{FFFD} ");
//! # }
//! ```
//!
//! `JAPANESE.TXT` does not list the Shift-JIS user-defined range. But its
//! notes give a rule for it: the codes `0xF040` to `0xFCFC` map to the
//! private use characters U+E000 to U+E98B. This crate obeys that rule.
//!
//! # Encodings that cannot encode a byte again correctly
//!
//! Mac OS Arabic, Farsi, and Hebrew give a direction to each mapping. Thus
//! more than one byte can have the same code point. For example, byte `0x2B`
//! and byte `0xAB` are both PLUS SIGN. Only the direction is different. The
//! decoder removes the direction and the encoder gives the lowest byte. Thus
//! a byte from the right-to-left group comes back as its left-to-right
//! equivalent.
//!
//! Mac OS Keyboard has one such condition for a different reason. Byte `0x09`
//! and byte `0x61` both decode to U+2423 OPEN BOX. Apple's comment for that
//! mapping says "duplicates mapping for 0x61, hence no round-trip".
//!
//! [`Encoding::decode_is_lossy`] tells you about all four encodings.
//! [`Encoding::is_directional`] tells you about the three with directions. To
//! encode text and then to decode it always gives the same text, or text
//! that is canonically equivalent. Refer to [decomposed
//! text](#decomposed-text). Only the opposite sequence can give a different
//! byte.
//!
//! # Control characters in Mac OS Keyboard
//!
//! Apple's mapping files do not include the bytes `0x00` to `0x1F` and the
//! byte `0x7F`. For almost all encodings, each of these bytes gives the
//! control character with the same value. Mac OS Keyboard is different. It
//! gives key symbols to 22 of these bytes. For example, byte `0x02` is U+21E5
//! LEFTWARDS ARROW TO BAR.
//!
//! That font has no byte for the control character itself. Thus
//! [`Encoding::encode`] gives an error for those 22 control characters, and
//! [`Encoding::encode_html`] writes a character reference.
//!
//! Apple's notes also describe font variants of Mac OS Japanese, for
//! example the PostScript screen fonts. Apple publishes no mappings for
//! them. The notes of Arabic, Farsi, Hebrew, and Icelandic also describe
//! font variants. This crate has no font variants. The other three CJK files
//! give no rule for a user-defined range. Thus a user-defined code in those
//! encodings gives an error.
//!
//! # Old variants
//!
//! Apple changed some encodings for the euro sign. Before Mac OS 8.5, byte
//! `0xDB` in Mac OS Roman was `¤` U+00A4 CURRENCY SIGN. Now it is `€`. Text
//! from System 7 or Mac OS 8 with a `0xDB` byte has a currency sign. The
//! current encodings decode it as a euro sign. The bytes alone do not tell
//! you which character the text had. Use the date of the text, or the system
//! that made it, to select the encoding.
//!
//! The crate has the seven old variants that Apple's Text Encoding Converter
//! has. The notes in each mapping file give the old mappings:
//!
//! | Variant | Used before | Old characters |
//! | --- | --- | --- |
//! | `RomanCurrencySign` | Mac OS 8.5 | `0xDB` `¤` |
//! | `CroatianCurrencySign` | Mac OS 8.5 | `0xDB` `¤` |
//! | `IcelandicCurrencySign` | Mac OS 8.5 | `0xDB` `¤` |
//! | `RomanianCurrencySign` | Mac OS 8.5 | `0xDB` `¤` |
//! | `CyrillicCurrencySign` | Mac OS 9.0 | `0xA2` `¢`, `0xB6` `∂`, `0xFF` `¤` |
//! | `UkrainianCurrencySign` | Mac OS 9.0 | `0xFF` `¤` |
//! | `GreekNoEuroSign` | Mac OS 9.2.2 | `0x9C` soft hyphen, `0xFF` none |
//!
//! Before Mac OS 9.0, Russian and Bulgarian systems used
//! `CyrillicCurrencySign`. Ukrainian systems and the Cyrillic Language Kit used
//! `UkrainianCurrencySign`.
//!
//! [`Encoding::from_script`] and [`Encoding::from_language`] give the
//! current encodings. [`Encoding::for_system`] then gives the variant that a
//! release used. [`Encoding::from_text_encoding`] knows the numbers of the
//! variants.
//!
//! # Decomposed text
//!
//! Unicode can write `é` as one code point, U+00E9, or as `e` and U+0301
//! COMBINING ACUTE ACCENT. The two forms are canonically equivalent. HFS+
//! keeps file names in the decomposed form (NFD). The encoder accepts the
//! two forms and gives the same bytes. The decoder always gives the composed
//! form of Apple's mapping file.
//!
//! ```
//! use mac_encoding::Encoding;
//!
//! assert_eq!(Encoding::Roman.encode("e\u{301}").unwrap(), [0x8E]);
//! assert_eq!(Encoding::Roman.decode(&[0x8E]), "\u{E9}");
//! ```
//!
//! The encoder accepts the full decomposition and the decomposition of one
//! step. The combining marks must be in the canonical sequence. Hangul jamo
//! make a syllable, as Unicode's formula gives. This also applies to a code
//! for a syllable and a mark, for example `운` and U+20DE in Mac OS Korean.
//! Apple's CoreFoundation obeys the same rules. It also does not change a
//! code point with a decomposition of one code point, for example U+212A
//! KELVIN SIGN to `K`. This crate also does not do that.
//!
//! # Streams
//!
//! [`Encoding::decode`] and [`Encoding::encode`] must have all the input at
//! one time. If you have the input in parts, for example from a file that you
//! read in blocks, use a [`Decoder`] or an [`Encoder`]. A part can stop in a
//! two-byte code or in a sequence of code points. The decoder and the
//! encoder keep that part of the input until the next call. Thus the result
//! is the same as the result for all the input at one time.
//!
//! ```
//! use mac_encoding::Encoding;
//!
//! let mut decoder = Encoding::Roman.new_decoder();
//! let mut text = decoder.decode(b"CO", false);
//! text += &decoder.decode(b"DE", true);
//! assert_eq!(text, "CODE");
//! ```
//!
//! # Transcoding hints
//!
//! Unicode has no single character for some of Apple's characters. For those
//! characters, Apple adds a private use character from U+F860 to U+F87F
//! after or before a standard character. Apple calls these characters
//! "transcoding hints". They have no other effect. Most fonts have no glyph
//! for them. [`remove_transcoding_hints`] removes them. The result does not
//! encode back to the same bytes.
//!
//! # Names
//!
//! [`Encoding::from_label`] knows only the labels in the standard. Apple's
//! software writes other names, for example `x-mac-japanese`.
//! [`Encoding::from_name`] also knows those names. Refer to
//! [`Encoding::charset_name`].
//!
//! # Script codes, region codes, and font names
//!
//! Classic Mac OS does not keep an encoding name with text. It keeps a
//! script code, for example in the Finder information of a file or in a font
//! family ID. [`Encoding::from_script`] finds the encoding from a script code
//! and a system region code, with the rules in Apple's notes. For example,
//! the script code `smRoman` with the region code `verTurkey` is Mac OS
//! Turkish. [`Encoding::from_language`] finds the encoding from a language
//! code. [`script_of_font`] gives the script code of a font family ID.
//! [`Encoding::from_font_name`] finds the encoding of the fonts Symbol, Zapf
//! Dingbats, and .Keyboard. [`Encoding::text_encoding`] gives Apple's
//! `TextEncoding` number, which CoreFoundation also uses.
//!
//! ```
//! use mac_encoding::Encoding;
//!
//! // smRoman (0) with verTurkey (24).
//! assert_eq!(Encoding::from_script(0, 24), Some(Encoding::Turkish));
//! assert_eq!(Encoding::Turkish.text_encoding(), 35);
//! ```
//!
//! # Characters with no code
//!
//! An encoding does not have a code for each Unicode character. The encode
//! functions have three ways to process such a character:
//!
//! - [`Encoding::encode`] gives an [`EncodeError`].
//! - [`Encoding::encode_html`] writes an HTML character reference, for
//!   example `&#8594;`. The standard gives this rule.
//! - [`Encoding::encode_with_replacement`] writes a byte that you select,
//!   for example `?`. Classic Mac OS software often did this.
//!
//! # Pascal strings and codes
//!
//! Resources and Finder data keep text as Pascal strings: a length byte,
//! and then the bytes. [`Encoding::decode_pascal`] and
//! [`Encoding::encode_pascal`] read and write them.
//!
//! In a CJK encoding, the second byte of a two-byte code can have the same
//! value as a one-byte code. Thus a cut at a random byte can divide a
//! character. [`Encoding::codes`] divides bytes into codes, as the Script
//! Manager routine `ParseTable` does. [`Encoding::floor_code_boundary`] finds
//! the last position before an index that does not divide a code.
//!
//! ```
//! use mac_encoding::Encoding;
//!
//! let (name, rest) = Encoding::Roman.decode_pascal(b"\x08Read Me!\x00").unwrap();
//! assert_eq!((name.as_str(), rest), ("Read Me!", &b"\x00"[..]));
//!
//! // A resource type is four bytes.
//! let code: [u8; 4] = Encoding::Roman.encode("TEXT").unwrap().try_into().unwrap();
//! assert_eq!(&code, b"TEXT");
//! ```
//!
//! # This crate does not use `std`
//!
//! The crate is `no_std` and uses `alloc` for [`String`] and [`Vec`]. It has
//! no dependencies.
//!
//! # The feature `cjk`
//!
//! The four CJK tables add approximately 310 KB to a program. The feature
//! `cjk` controls them, and it is on by default. If your program does not
//! use the CJK encodings, set `default-features = false` for this crate.
//! Then [`Encoding`] and [`ALL`] do not have the four CJK encodings.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

#[cfg(test)]
extern crate std;

mod codec;
mod codes;
mod error;
pub mod macroman;
mod script;
mod stream;
mod tables;

pub use codes::Codes;
pub use error::{DecodeError, EncodeError, PascalError};
pub use script::script_of_font;
pub use stream::{Decoder, Encoder};
pub use tables::{Encoding, ALL};

use alloc::borrow::Cow;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

/// The decoder value that shows no mapping.
///
/// A decoder value is a code point in the BMP, or a value in the surrogate
/// range. A surrogate is never a code point. Thus that range can hold the
/// two values that are not code points: this value, and the values from
/// [`SEQ_BASE`].
pub(crate) const UNMAPPED: u16 = 0xDFFF;

/// The decoder value for entry 0 of [`Table::seqs`]. The value
/// `SEQ_BASE + n` is entry `n`.
pub(crate) const SEQ_BASE: u16 = 0xD800;

/// The value in [`Dec2::rows`] for a byte with no row.
pub(crate) const NO_ROW: u8 = 0xFF;

/// The table for one encoding.
///
/// The generator writes these tables. They are not part of the public API.
///
/// The four CJK tables have approximately 38,000 mappings. Thus each mapping
/// uses a `u16` and not a pointer. A code is one byte (`0x00` to `0xFF`), or
/// a lead byte and a trail byte (`lead << 8 | trail`). No two-byte code
/// starts with `0x00`. Thus the two forms are different. No mapping file has
/// a code point outside the BMP.
pub(crate) struct Table {
    id: &'static str,
    apple_name: &'static str,
    whatwg_name: Option<&'static str>,
    labels: &'static [&'static str],
    /// The charset name that Apple's CoreFoundation gives.
    charset: Option<&'static str>,
    /// Apple's `TextEncoding` number.
    text_encoding: u32,
    directional: bool,
    lossy: bool,
    /// True if all 256 bytes have a mapping.
    complete: bool,
    /// The decoder value for each byte. Refer to [`UNMAPPED`].
    dec1: &'static [u16; 256],
    /// The two-byte codes. `None` if the encoding has no two-byte codes.
    dec2: Option<&'static Dec2>,
    /// The length in bytes of the longest text in [`Self::seqs`], or 0.
    seq_max: usize,
    /// The texts with more than one code point, in text sequence, and the
    /// code for each text. The decoder and the encoder both use this list.
    /// The list also has decomposed forms that only the encoder uses. Refer
    /// to "Decomposed text" in the generator.
    seqs: &'static [(&'static str, u16)],
    /// The first code point of the texts in [`Self::seqs`], each with the
    /// position of its first text, in code point sequence. The encoder
    /// examines this short list of numbers first. Thus it compares texts
    /// only if a text can start at the current position.
    seq_index: &'static [(u16, u16)],
    /// The mappings with one code point, as `(code point, code)`, in code
    /// point sequence.
    enc1: &'static [(u16, u16)],
}

/// The two-byte codes of one encoding, as a grid.
///
/// The grid has a row for each lead byte and for each other byte that starts
/// a two-byte code. Each row has a column for each trail byte from
/// [`Self::trail_min`]. Each cell holds a decoder value. Refer to
/// [`UNMAPPED`].
pub(crate) struct Dec2 {
    /// The row for each byte, or [`NO_ROW`].
    rows: [u8; 256],
    /// The trail byte in the first column.
    trail_min: u8,
    /// The number of columns.
    trail_count: u8,
    grid: &'static [u16],
}

impl Dec2 {
    /// Tells you if a two-byte code can start with `byte`.
    pub(crate) fn starts_code(&self, byte: u8) -> bool {
        self.rows[usize::from(byte)] != NO_ROW
    }

    /// Gives the decoder value for the two-byte code `lead`, `trail`.
    pub(crate) fn get(&self, lead: u8, trail: u8) -> u16 {
        let row = self.rows[usize::from(lead)];
        let column = trail.wrapping_sub(self.trail_min);
        if row == NO_ROW || column >= self.trail_count {
            return UNMAPPED;
        }
        self.grid[usize::from(row) * usize::from(self.trail_count) + usize::from(column)]
    }
}

impl Encoding {
    /// The permanent identifier, for example `roman` or `central-european`.
    ///
    /// Each encoding has an identifier. Only two have a name in the standard.
    /// Refer to [`Self::whatwg_name`].
    pub fn id(self) -> &'static str {
        self.table().id
    }

    /// Apple's name, for example `Mac OS Roman`.
    pub fn apple_name(self) -> &'static str {
        self.table().apple_name
    }

    /// The name in the standard, if the standard has one.
    ///
    /// The result is `Some("macintosh")` for [`Encoding::Roman`] and
    /// `Some("x-mac-cyrillic")` for [`Encoding::Cyrillic`]. For all other
    /// encodings the result is `None`.
    pub fn whatwg_name(self) -> Option<&'static str> {
        self.table().whatwg_name
    }

    /// The labels in the standard for this encoding.
    ///
    /// The list is empty if the standard does not have this encoding.
    pub fn labels(self) -> &'static [&'static str] {
        self.table().labels
    }

    /// The charset name that Apple's software gives, if it has one.
    ///
    /// This is the name that `CFStringConvertEncodingToIANACharSetName` in
    /// CoreFoundation gives, for example `x-mac-japanese`. Mac OS Roman is
    /// `macintosh`. CoreFoundation has no name for Mac OS Keyboard. Thus the
    /// result is `None` for that encoding.
    ///
    /// ```
    /// # use mac_encoding::Encoding;
    /// assert_eq!(Encoding::CentralEuropean.charset_name(), Some("x-mac-centraleurroman"));
    /// ```
    pub fn charset_name(self) -> Option<&'static str> {
        self.table().charset
    }

    /// Tells you if the table gives a direction to its mappings.
    ///
    /// The result is true for Mac OS Arabic, Farsi, and Hebrew. For these
    /// three encodings, the direction is also the cause of the condition in
    /// [`Self::decode_is_lossy`]. But the two conditions are not the same.
    /// Mac OS Keyboard has the second condition and not the first.
    pub fn is_directional(self) -> bool {
        self.table().directional
    }

    /// Tells you if two codes decode to the same text.
    ///
    /// If the result is true, the decoder loses data: the text does not tell
    /// you which of the two codes the bytes had. Thus one byte can decode to
    /// text that encodes to a different byte. The opposite sequence is always
    /// correct. To encode text and then to decode it always gives the first
    /// text again, or a canonically equivalent text if the first text was
    /// decomposed.
    ///
    /// The result is true for Mac OS Arabic, Farsi, Hebrew, and Keyboard. In
    /// the first three encodings, the left-to-right form and the
    /// right-to-left form of a character have the same code point. Mac OS
    /// Keyboard has one such condition at U+2423 OPEN BOX. Apple's comment
    /// for that mapping says "duplicates mapping for 0x61, hence no
    /// round-trip".
    pub fn decode_is_lossy(self) -> bool {
        self.table().lossy
    }

    /// Tells you if all 256 bytes have a mapping.
    ///
    /// If the result is true, [`Self::decode_strict`] cannot fail. Mac OS
    /// Roman is such an encoding. This is the reason that a resource type
    /// code of four bytes always decodes.
    pub fn defines_every_byte(self) -> bool {
        self.table().complete
    }

    /// Finds the encoding with this [`Self::id`]. The text must agree fully.
    pub fn from_id(id: &str) -> Option<Self> {
        ALL.iter().copied().find(|e| e.id() == id)
    }

    /// Finds the encoding with this label.
    ///
    /// This function obeys "get an encoding" in section 4.2 of the standard.
    /// It removes the ASCII space characters at the start and at the end.
    /// Then it compares the text. A capital letter and a small letter are
    /// equivalent.
    ///
    /// Only two encodings have labels. For all other encodings the result
    /// is `None`. Use [`Self::from_id`] for them.
    ///
    /// ```
    /// # use mac_encoding::Encoding;
    /// assert_eq!(Encoding::from_label("  MACINTOSH\n"), Some(Encoding::Roman));
    /// assert_eq!(Encoding::from_label("x-mac-ukrainian"), Some(Encoding::Cyrillic));
    /// assert_eq!(Encoding::from_label("Mac OS Thai"), None);
    /// ```
    pub fn from_label(label: &str) -> Option<Self> {
        let label = trim_ascii_whitespace(label);
        ALL.iter()
            .copied()
            .find(|e| e.labels().iter().any(|l| l.eq_ignore_ascii_case(label)))
    }

    /// Finds the encoding with this name, label, or identifier.
    ///
    /// The function knows four types of name: the labels in the standard,
    /// [`Self::id`], [`Self::apple_name`], and [`Self::charset_name`]. It
    /// removes the ASCII space characters at the start and at the end, as
    /// [`Self::from_label`] does. A capital letter and a small letter are
    /// equivalent. No two encodings have the same name.
    ///
    /// For a label in the standard, this function gives the same result as
    /// [`Self::from_label`]. Use [`Self::from_label`] if you must obey the
    /// standard, for example for the `charset` of a web page. A browser does
    /// not know the other names.
    ///
    /// ```
    /// # use mac_encoding::Encoding;
    /// assert_eq!(Encoding::from_name("x-mac-turkish"), Some(Encoding::Turkish));
    /// assert_eq!(Encoding::from_name("Mac OS Thai"), Some(Encoding::Thai));
    /// assert_eq!(Encoding::from_name("MACINTOSH"), Some(Encoding::Roman));
    /// assert_eq!(Encoding::from_name("x-mac-turkish"), Encoding::from_id("turkish"));
    /// ```
    pub fn from_name(name: &str) -> Option<Self> {
        let name = trim_ascii_whitespace(name);
        Self::from_label(name).or_else(|| {
            ALL.iter().copied().find(|e| {
                [Some(e.id()), Some(e.apple_name()), e.charset_name()]
                    .into_iter()
                    .flatten()
                    .any(|n| n.eq_ignore_ascii_case(name))
            })
        })
    }

    /// Decodes `bytes`. A byte with no mapping becomes U+FFFD.
    ///
    /// This is the "replacement" error mode in the standard. If
    /// [`Self::defines_every_byte`] is true, no byte becomes U+FFFD.
    pub fn decode(self, bytes: &[u8]) -> String {
        let mut state = codec::DecodeState::default();
        codec::decode(self, &mut state, bytes, true, codec::DecodeMode::Replace)
            .expect("only the fatal mode gives an error")
    }

    /// Decodes `bytes`. The first byte with no mapping gives an error.
    ///
    /// This is the "fatal" error mode in the standard. If a two-byte code has
    /// no mapping, the error gives its lead byte.
    pub fn decode_strict(self, bytes: &[u8]) -> Result<String, DecodeError> {
        let mut state = codec::DecodeState::default();
        codec::decode(self, &mut state, bytes, true, codec::DecodeMode::Fatal)
    }

    /// Encodes `text`. The first code point with no byte gives an error.
    ///
    /// This is the "fatal" error mode in the standard. Use this function for
    /// resource data. A type code of four characters must give four bytes. If
    /// the encoder replaces a character, you find the wrong resource.
    pub fn encode(self, text: &str) -> Result<Vec<u8>, EncodeError> {
        let mut state = codec::EncodeState::default();
        codec::encode(self, &mut state, text, true, codec::EncodeMode::Fatal)
    }

    /// Encodes `text`. A code point with no byte becomes `&#NNN;`.
    ///
    /// This is the "html" error mode in the standard. HTML forms must have
    /// an encoder that cannot fail. The standard gives a warning about this
    /// mode. You cannot see a difference between this result and text that
    /// contains the same characters. Use [`Self::encode`] for all data that
    /// is not form data.
    pub fn encode_html(self, text: &str) -> Vec<u8> {
        let mut state = codec::EncodeState::default();
        codec::encode(self, &mut state, text, true, codec::EncodeMode::Html)
            .expect("only the fatal mode gives an error")
    }

    /// Encodes `text`. A code point with no byte becomes `replacement`.
    ///
    /// The standard does not have this mode. Classic Mac OS software often
    /// wrote `?` for a character that the encoding does not have. Use this
    /// function when a changed character is permitted, for example to make
    /// a file name or a resource name. Use [`Self::encode`] if a changed
    /// character is not permitted.
    ///
    /// Do not encode one character at a time to get this result. Some codes
    /// are for a sequence of code points. Each call examines only its own
    /// text. Thus the encoder cannot find a sequence that is in two calls.
    ///
    /// ```
    /// # use mac_encoding::Encoding;
    /// assert_eq!(Encoding::Roman.encode_with_replacement("a→b", b'?'), b"a?b");
    /// ```
    ///
    /// # Panics
    ///
    /// The function panics if [`Self::is_one_byte_code`] is false for
    /// `replacement`. For example, in Mac OS Japanese, `0x88` is a lead byte.
    /// Such a byte joins with the next byte, or it does not decode. In Mac OS
    /// Devanagari, `0xE9` joins with `0xE8` before it. Mac OS Keyboard has no
    /// character for `?`.
    pub fn encode_with_replacement(self, text: &str, replacement: u8) -> Vec<u8> {
        let mut state = codec::EncodeState::default();
        let mode = codec::EncodeMode::Replace(replacement);
        codec::encode(self, &mut state, text, true, mode)
            .expect("only the fatal mode gives an error")
    }

    /// Makes a [`Decoder`] for input in more than one part.
    pub fn new_decoder(self) -> Decoder {
        Decoder::new(self)
    }

    /// Makes an [`Encoder`] for input in more than one part.
    pub fn new_encoder(self) -> Encoder {
        Encoder::new(self)
    }
}

/// Removes the ASCII space characters at the start and at the end.
///
/// The standard uses the ASCII whitespace of the Infra standard: tab, new
/// line, form feed, carriage return, and space. `str::trim` uses the Unicode
/// property `White_Space`. That set also has vertical tab and no-break
/// space. Thus this crate does not use `str::trim`.
fn trim_ascii_whitespace(text: &str) -> &str {
    text.trim_matches(|c| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' '))
}

/// Removes Apple's transcoding hints, U+F860 to U+F87F.
///
/// Apple's file `CORPCHAR.TXT` gives these characters. U+F860 to U+F86B
/// come before a group of characters. U+F870 to U+F87F come after a
/// character. They tell a converter which code to use. They "have no other
/// effect", and most fonts have no glyph for them. Remove them before you
/// show decoded text or give it to a program that does not know them.
///
/// The result does not encode back to the same bytes. For example, in Mac
/// OS Japanese, the code `0xEB41` is IDEOGRAPHIC COMMA with U+F87E. Without
/// U+F87E, the text encodes to `0x8141`. Keep the decoded text if you must
/// encode it again.
///
/// The function does not change the other private use characters. For
/// example, U+F8FF is the Apple logo, and U+F880 and U+F881 are characters
/// in Mac OS Chinese.
///
/// ```
/// # use mac_encoding::{remove_transcoding_hints, Encoding};
/// let text = Encoding::Symbol.decode(&[0xE2]);
/// assert_eq!(text, "\u{00AE}\u{F87F}");
/// assert_eq!(remove_transcoding_hints(&text), "\u{00AE}");
/// ```
pub fn remove_transcoding_hints(text: &str) -> Cow<'_, str> {
    let is_hint = |c: char| ('\u{F860}'..='\u{F87F}').contains(&c);
    if text.contains(is_hint) {
        Cow::Owned(text.chars().filter(|c| !is_hint(*c)).collect())
    } else {
        Cow::Borrowed(text)
    }
}

impl fmt::Display for Encoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.apple_name())
    }
}
