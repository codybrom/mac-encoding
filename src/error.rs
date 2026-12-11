//! The errors. Each error gives the item that caused it.
//!
//! Section 4.1 of the standard says that a handler returns "error optionally
//! with a code point". The encoder always gives a code point. Refer to
//! section 9.2, "return error with codePoint". Thus [`EncodeError`] has one.
//! The decoder gives no item, but the byte is the only useful data. Thus
//! [`DecodeError`] has the byte.
//!
//! Each error also gives a position. The standard does not ask for this. But
//! a program that cannot encode a resource must tell you which part of the
//! text caused the error.
//!
//! The two types are `#[non_exhaustive]`. Thus a later version can add a
//! field and not break your program. Use `..` when you match on them.

use core::fmt;

use crate::Encoding;

/// The encoding has no byte for this character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct EncodeError {
    /// The encoding with no byte for [`Self::code_point`].
    pub encoding: Encoding,
    /// The first code point with no mapping. In Mac OS Devanagari, Gujarati,
    /// and Gurmukhi, it can also be a code point with a code that joins with
    /// the byte before it. Refer to [two conditions that the standard does
    /// not include](crate#two-conditions-that-the-standard-does-not-include).
    pub code_point: char,
    /// The position of [`Self::code_point`] in the text, counted in bytes.
    /// For an [`crate::Encoder`], the position is in all the text from the
    /// start of the stream.
    pub index: usize,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} has no byte for U+{:04X} ({:?}) at index {}",
            self.encoding.apple_name(),
            self.code_point as u32,
            self.code_point,
            self.index
        )
    }
}

impl core::error::Error for EncodeError {}

/// The encoding has no character for this byte.
///
/// Almost all of Apple's single-byte tables have a mapping for all 256
/// bytes. Thus almost all single-byte encodings do not give this error.
/// [`Encoding::defines_every_byte`] tells you which encodings have a mapping
/// for all bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DecodeError {
    /// The encoding with no code point for [`Self::byte`].
    pub encoding: Encoding,
    /// The first byte with no mapping. If a two-byte code has no mapping,
    /// this is its lead byte.
    pub byte: u8,
    /// The position of [`Self::byte`] in the bytes. For a
    /// [`crate::Decoder`], the position is in all the bytes from the start
    /// of the stream.
    pub index: usize,
    /// The number of bytes in the error: 1 or 2.
    ///
    /// The value is 2 only for a lead byte of a CJK encoding with a byte
    /// after it that is not ASCII. Those two bytes are one code with no
    /// mapping. Refer to [the CJK encodings](crate#the-cjk-encodings).
    pub len: usize,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.encoding.apple_name();
        if self.len == 1 {
            write!(
                f,
                "{name} has no character for byte {:#04X} at index {}",
                self.byte, self.index
            )
        } else {
            write!(
                f,
                "{name} has no character for the {} bytes that start with byte {:#04X} at index {}",
                self.len, self.byte, self.index
            )
        }
    }
}

impl core::error::Error for DecodeError {}

/// The text does not fit in a Pascal string, or it does not encode.
///
/// [`Encoding::encode_pascal`] gives this error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PascalError {
    /// The encoding has no byte for a character of the text.
    Encode(EncodeError),
    /// The encoded text has more bytes than the Pascal string can hold.
    TooLong {
        /// The number of bytes of the encoded text.
        len: usize,
        /// The largest number of bytes that the Pascal string can hold.
        max: u8,
    },
}

impl fmt::Display for PascalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PascalError::Encode(error) => error.fmt(f),
            PascalError::TooLong { len, max } => write!(
                f,
                "the text has {len} bytes, but the Pascal string holds only {max} bytes"
            ),
        }
    }
}

impl core::error::Error for PascalError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            PascalError::Encode(error) => Some(error),
            PascalError::TooLong { .. } => None,
        }
    }
}

impl From<EncodeError> for PascalError {
    fn from(error: EncodeError) -> Self {
        PascalError::Encode(error)
    }
}
