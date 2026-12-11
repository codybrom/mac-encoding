//! The codes in a byte string, and Pascal strings.
//!
//! In a CJK encoding, a character can have two bytes. The second byte of a
//! two-byte code can have the same value as a one-byte code. Apple's guide
//! to worldwide system software (1992) gives an example: byte 93 (`]`) is
//! the low byte of up to 60 Kanji characters. Thus a program that cuts bytes
//! at a random position, or that searches for a byte, can divide a
//! character. The Script Manager has `CharByte` and `ParseTable` for this
//! problem. [`Encoding::codes`] and [`Encoding::floor_code_boundary`] do the
//! same work.

use alloc::string::String;
use alloc::vec::Vec;
use core::iter::FusedIterator;

use crate::codec::{self, Step};
use crate::{Encoding, PascalError};

/// An iterator over the codes in a byte string. [`Encoding::codes`] makes
/// it.
///
/// Each item is the bytes of one code: one byte or two bytes. A byte or a
/// pair of bytes with no mapping is also an item. The decoder gives one
/// U+FFFD for each such item.
#[derive(Debug, Clone)]
pub struct Codes<'a> {
    encoding: Encoding,
    bytes: &'a [u8],
}

impl<'a> Iterator for Codes<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        let (&byte, rest) = self.bytes.split_first()?;
        let len = match codec::step(self.encoding.table(), byte, rest.first().copied(), true) {
            Step::Text(_, len) | Step::Error(len) => len,
            Step::Wait => unreachable!("the input is complete, thus the decoder does not wait"),
        };
        let (code, rest) = self.bytes.split_at(len);
        self.bytes = rest;
        Some(code)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.bytes.len().div_ceil(2), Some(self.bytes.len()))
    }
}

impl FusedIterator for Codes<'_> {}

impl Encoding {
    /// Divides `bytes` into codes, as the decoder does.
    ///
    /// For a single-byte encoding, each item is one byte. For a CJK
    /// encoding, an item can be a lead byte and a trail byte. Use this
    /// function to find a character in bytes, or to count the characters.
    ///
    /// ```
    /// # #[cfg(feature = "cjk")] {
    /// use mac_encoding::Encoding;
    ///
    /// // "ソ]" in Mac OS Japanese. The trail byte of ソ is 0x5C, which is
    /// // also the byte of `¥`. Thus a search for byte 0x5C finds a
    /// // character that the text does not have.
    /// let bytes = [0x83, 0x5C, 0x5D];
    /// let codes: Vec<&[u8]> = Encoding::Japanese.codes(&bytes).collect();
    /// assert_eq!(codes, [&[0x83, 0x5C][..], &[0x5D][..]]);
    /// # }
    /// ```
    pub fn codes(self, bytes: &[u8]) -> Codes<'_> {
        Codes {
            encoding: self,
            bytes,
        }
    }

    /// Tells you if `byte` alone is a complete code of this encoding.
    ///
    /// The byte must have a character, no two-byte code can start with it,
    /// and it must not join with a one-byte code before it. Thus it decodes
    /// to the same text, and the bytes around it have no effect.
    /// [`Self::encode_with_replacement`] accepts only such a byte. In a CJK
    /// encoding, a lead byte is not a complete code. In a single-byte
    /// encoding, a byte with no character is not a complete code. In Mac OS
    /// Devanagari, `0xE9` is not a complete code, because it joins with
    /// `0xE8` before it.
    ///
    /// ```
    /// use mac_encoding::{Encoding, ALL};
    ///
    /// assert!(Encoding::Roman.is_one_byte_code(b'?'));
    /// // Mac OS Keyboard has no character for `?`.
    /// assert!(!Encoding::Keyboard.is_one_byte_code(b'?'));
    ///
    /// // A replacement byte for each encoding: `?` if it can.
    /// for encoding in ALL {
    ///     let byte = (b'?'..=b'~').find(|&b| encoding.is_one_byte_code(b)).unwrap();
    ///     assert_eq!(encoding.encode_with_replacement("\u{1F600}", byte), [byte]);
    /// }
    /// ```
    pub fn is_one_byte_code(self, byte: u8) -> bool {
        codec::is_one_byte_code(self.table(), byte)
    }

    /// Gives the largest position that is not after `index` and that is not
    /// in a code.
    ///
    /// The result is `index` if a code starts at `index`. If `index` is in a
    /// two-byte code, the result is the position of its first byte. If
    /// `index` is after the end of `bytes`, the result is `bytes.len()`. Use
    /// this function to cut bytes to a maximum length:
    ///
    /// ```
    /// # #[cfg(feature = "cjk")] {
    /// use mac_encoding::Encoding;
    ///
    /// let bytes = Encoding::Japanese.encode("日本語").unwrap();
    /// // Five bytes cut the third character. The result keeps two.
    /// let end = Encoding::Japanese.floor_code_boundary(&bytes, 5);
    /// assert_eq!(Encoding::Japanese.decode(&bytes[..end]), "日本");
    /// # }
    /// ```
    pub fn floor_code_boundary(self, bytes: &[u8], index: usize) -> usize {
        if index >= bytes.len() {
            return bytes.len();
        }
        let mut position = 0;
        for code in self.codes(bytes) {
            if position + code.len() > index {
                break;
            }
            position += code.len();
        }
        position
    }

    /// Decodes a Pascal string: a length byte, and then that number of
    /// bytes.
    ///
    /// The result has the text and the bytes after the string. It is `None`
    /// if `bytes` is empty or has fewer bytes than the length byte gives.
    /// Resources and Finder data keep text in this form, for example a
    /// `Str255` or a `Str31` file name.
    ///
    /// ```
    /// use mac_encoding::Encoding;
    ///
    /// let (text, rest) = Encoding::Roman.decode_pascal(b"\x04CODE\x00").unwrap();
    /// assert_eq!(text, "CODE");
    /// assert_eq!(rest, b"\x00");
    /// assert_eq!(Encoding::Roman.decode_pascal(b"\x09CODE"), None);
    /// ```
    pub fn decode_pascal(self, bytes: &[u8]) -> Option<(String, &[u8])> {
        let (&len, rest) = bytes.split_first()?;
        let len = usize::from(len);
        if rest.len() < len {
            return None;
        }
        let (body, rest) = rest.split_at(len);
        Some((self.decode(body), rest))
    }

    /// Encodes `text` as a Pascal string: a length byte, and then the
    /// bytes.
    ///
    /// `max` is the largest number of bytes after the length byte: 255 for a
    /// `Str255`, 31 for a `Str31`. If the text has more bytes, the result
    /// is [`PascalError::TooLong`]. This function does not cut the text. To
    /// cut it, use [`Self::encode`] and then [`Self::floor_code_boundary`].
    ///
    /// ```
    /// use mac_encoding::{Encoding, PascalError};
    ///
    /// assert_eq!(Encoding::Roman.encode_pascal("CODE", 255).unwrap(), b"\x04CODE");
    /// assert!(matches!(
    ///     Encoding::Roman.encode_pascal("Résumé", 4),
    ///     Err(PascalError::TooLong { len: 6, max: 4 })
    /// ));
    /// ```
    pub fn encode_pascal(self, text: &str, max: u8) -> Result<Vec<u8>, PascalError> {
        let body = self.encode(text)?;
        let len = u8::try_from(body.len())
            .ok()
            .filter(|len| *len <= max)
            .ok_or(PascalError::TooLong {
                len: body.len(),
                max,
            })?;
        let mut out = Vec::with_capacity(body.len() + 1);
        out.push(len);
        out.extend_from_slice(&body);
        Ok(out)
    }
}
