//! Helpers for more than one test file.
//!
//! Each test file includes this module with `mod common;`. A test file that
//! does not use all the helpers gets a warning for the others. Thus the
//! module permits dead code.

#![allow(dead_code)]

use mac_encoding::Encoding;

/// xorshift64*. It is not good for cryptography, but it is sufficient to
/// make test input. It has a fixed start value. Thus each run examines the
/// same input, and a failure always occurs again.
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Gives `?`, or the next ASCII byte that is a one-byte code. Mac OS Keyboard
/// has no character for `?`.
pub fn replacement_byte(encoding: Encoding) -> u8 {
    (b'?'..=b'~')
        .find(|&b| encoding.is_one_byte_code(b))
        .expect("each encoding has a one-byte code from `?` to `~`")
}
