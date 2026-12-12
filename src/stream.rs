//! The decoder and the encoder for input in more than one part.

use alloc::string::String;
use alloc::vec::Vec;

use crate::codec::{self, DecodeMode, DecodeState, EncodeMode, EncodeState};
use crate::{DecodeError, EncodeError, Encoding};

/// Decodes bytes that come in more than one part.
///
/// A part can stop after a lead byte or after the first byte of an Indic
/// two-byte code. The decoder keeps that byte until the next call. Thus the
/// result is the same as the result of [`Encoding::decode`] for all the
/// bytes at one time.
///
/// Set `last` to true for the last part. Then the decoder does not keep a
/// byte. After the last part, the decoder is ready for a new stream.
///
/// ```
/// # #[cfg(feature = "cjk")] {
/// use mac_encoding::Encoding;
///
/// // The part stops between the two bytes of 0x88EA.
/// let mut decoder = Encoding::Japanese.new_decoder();
/// assert_eq!(decoder.decode(b"A\x88", false), "A");
/// assert!(decoder.is_waiting());
/// assert_eq!(decoder.decode(b"\xEA", true), "\u{4E00}");
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoder {
    encoding: Encoding,
    state: DecodeState,
}

impl Decoder {
    /// Makes a decoder for `encoding`. [`Encoding::new_decoder`] does the
    /// same.
    pub fn new(encoding: Encoding) -> Self {
        Self {
            encoding,
            state: DecodeState::default(),
        }
    }

    /// The encoding of this decoder.
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Tells you if the decoder keeps a byte from the last part.
    ///
    /// If you stop the stream and this is true, the stream stops in a code.
    /// Call [`Self::decode`] with no bytes and `last` set to true to get the
    /// error for that byte.
    pub fn is_waiting(&self) -> bool {
        self.state.is_waiting()
    }

    /// Decodes one part. A code with no mapping becomes U+FFFD.
    ///
    /// This is the "replacement" error mode in the standard.
    pub fn decode(&mut self, bytes: &[u8], last: bool) -> String {
        codec::decode(
            self.encoding,
            &mut self.state,
            bytes,
            last,
            DecodeMode::Replace,
        )
        .expect("only the fatal mode gives an error")
    }

    /// Decodes one part. The first code with no mapping gives an error.
    ///
    /// This is the "fatal" error mode in the standard.
    /// [`DecodeError::index`] counts all the bytes from the start of the
    /// stream. After an error, the decoder is ready for a new stream.
    pub fn decode_strict(&mut self, bytes: &[u8], last: bool) -> Result<String, DecodeError> {
        codec::decode(
            self.encoding,
            &mut self.state,
            bytes,
            last,
            DecodeMode::Fatal,
        )
    }
}

/// Encodes text that comes in more than one part.
///
/// A part can stop in a sequence of code points that has one code. The
/// encoder keeps that text until the next call. Thus the result is the same
/// as the result of [`Encoding::encode`] for all the text at one time.
///
/// Set `last` to true for the last part. Then the encoder does not keep
/// text. After the last part, the encoder is ready for a new stream.
///
/// ```
/// # #[cfg(feature = "cjk")] {
/// use mac_encoding::Encoding;
///
/// // In Mac OS Korean, `0` and U+20DE together are the code 0xA541.
/// let mut encoder = Encoding::Korean.new_encoder();
/// assert_eq!(encoder.encode("10", false).unwrap(), b"1");
/// assert!(encoder.is_waiting());
/// assert_eq!(encoder.encode("\u{20DE}", true).unwrap(), b"\xA5\x41");
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoder {
    encoding: Encoding,
    state: EncodeState,
}

impl Encoder {
    /// Makes an encoder for `encoding`. [`Encoding::new_encoder`] does the
    /// same.
    pub fn new(encoding: Encoding) -> Self {
        Self {
            encoding,
            state: EncodeState::default(),
        }
    }

    /// The encoding of this encoder.
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Tells you if the encoder keeps text from the last part.
    ///
    /// Call [`Self::encode`] with no text and `last` set to true to encode
    /// that text.
    pub fn is_waiting(&self) -> bool {
        self.state.is_waiting()
    }

    /// Encodes one part. The first code point with no byte gives an error.
    ///
    /// This is the "fatal" error mode in the standard.
    /// [`EncodeError::index`] counts all the bytes of text from the start
    /// of the stream. After an error, the encoder is ready for a new stream.
    pub fn encode(&mut self, text: &str, last: bool) -> Result<Vec<u8>, EncodeError> {
        codec::encode(
            self.encoding,
            &mut self.state,
            text,
            last,
            EncodeMode::Fatal,
        )
    }

    /// Encodes one part. A code point with no byte becomes `&#NNN;`.
    ///
    /// This is the "html" error mode in the standard. Refer to
    /// [`Encoding::encode_html`] for its warning.
    pub fn encode_html(&mut self, text: &str, last: bool) -> Vec<u8> {
        codec::encode(self.encoding, &mut self.state, text, last, EncodeMode::Html)
            .expect("only the fatal mode gives an error")
    }

    /// Encodes one part. A code point with no byte becomes `replacement`.
    ///
    /// Refer to [`Encoding::encode_with_replacement`].
    ///
    /// # Panics
    ///
    /// The function panics if [`Encoding::is_one_byte_code`] is false for
    /// `replacement`.
    pub fn encode_with_replacement(&mut self, text: &str, last: bool, replacement: u8) -> Vec<u8> {
        let mode = EncodeMode::Replace(replacement);
        codec::encode(self.encoding, &mut self.state, text, last, mode)
            .expect("only the fatal mode gives an error")
    }
}
