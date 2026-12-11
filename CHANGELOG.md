# Changelog

This file gives the changes in each release. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). The version numbers
obey [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.0.0] - 2026-12-11

This is the first stable release. From this release, the public API obeys
Semantic Versioning. A change that is not compatible must have a new major
version.

### Added

- The four CJK encodings from Apple's mapping files: `Encoding::Japanese`,
  `Encoding::ChineseSimplified`, `Encoding::ChineseTraditional`, and
  `Encoding::Korean`. Together they have approximately 38,000 two-byte codes.
- The decoder for lead bytes and trail bytes. If the byte after a lead byte
  does not complete a code, the decoder gives one error. This is the rule of
  the multi-byte decoders in the WHATWG Encoding Standard.
- The Shift-JIS user-defined range of Mac OS Japanese, `0xF040` to `0xFCFC`.
  It maps to U+E000 to U+E98B, as the notes in `JAPANESE.TXT` say.
- The feature `cjk`, on by default. It controls the four CJK tables, which
  add approximately 310 KB to a program.
- `Decoder` and `Encoder`, with `Encoding::new_decoder` and
  `Encoding::new_encoder`, for input in more than one part. A part can stop in
  a two-byte code or in a sequence of code points.
- `DecodeError::len`, the number of bytes in the error: 1 or 2.
- `Encoding::charset_name`, the name that Apple's CoreFoundation gives, for
  example `x-mac-japanese`.
- `Encoding::from_name`, which knows the labels, the identifiers, Apple's
  names, and the CoreFoundation names.
- `Encoding::from_script`, which finds the encoding from a classic Mac OS
  script code and a system region code. It obeys section 9 of Apple's
  `ReadMe.txt`. For example, `smRoman` with `verTurkey` is Mac OS Turkish.
- `Encoding::from_font_name`, for the fonts Symbol, Zapf Dingbats, and
  .Keyboard.
- `Encoding::text_encoding` and `Encoding::from_text_encoding`, for Apple's
  `TextEncoding` numbers. CoreFoundation uses the same numbers.
- `Encoding::encode_with_replacement` and `Encoder::encode_with_replacement`,
  which write a byte that you select for a character with no code. The byte
  must be a complete one-byte code of the encoding. If not, the functions
  panic. A lead byte or a byte with no character gives bytes that do not
  decode correctly.
- `Encoding::is_one_byte_code`, which tells you if a byte is a complete
  one-byte code. Use it to select a byte for `encode_with_replacement`.
- Seven old variants from before the euro sign: `RomanCurrencySign`,
  `CroatianCurrencySign`, `IcelandicCurrencySign`, `RomanianCurrencySign`,
  `CyrillicCurrencySign`, `UkrainianCurrencySign`, and `GreekNoEuroSign`.
  The notes in Apple's mapping files give their mappings. They are the
  variants that Apple's Text Encoding Converter has, and
  `Encoding::text_encoding` gives the converter's numbers for them.
- `Encoding::for_system`, which gives the variant of an encoding that a Mac
  OS release used, from the version of the release and the system region
  code. For example, Mac OS Roman on System 7.5.3 gives
  `RomanCurrencySign`.
- The encoder accepts decomposed text (NFD), for example `e` and U+0301 for
  `é`, and Hangul jamo. The jamo can also start a code for a syllable and a
  mark, for example `운` and U+20DE in Mac OS Korean. HFS+ keeps file names
  in this form. The generator reads the decompositions from
  `UnicodeData.txt` 17.0.0, which is now in `SOURCES.lock`.
- `Encoding::from_language`, which finds the encoding for a language code,
  from the comments in `Script.h`.
- `script_of_font`, which gives the script code of a font family ID, from
  Apple Technical Note TE 02.
- `Encoding::codes` and `Encoding::floor_code_boundary`, which divide bytes
  into codes. A cut at a code boundary does not divide a two-byte character.
- `Encoding::decode_pascal`, `Encoding::encode_pascal`, and `PascalError`,
  for Pascal strings.
- `remove_transcoding_hints`, which removes Apple's private use characters
  U+F860 to U+F87F from decoded text.
- `tests/whatwg_cjk.rs`, which compares the CJK tables with the `Shift_JIS`,
  `GBK`, `Big5`, and `EUC-KR` indexes of the standard.
- `tests/script.rs`, which examines the script codes, the region codes, the
  language codes, the font ID ranges, and the `TextEncoding` numbers.
- `tests/codes.rs` and `tests/decomposed.rs`.
- Fuzz targets for `cargo-fuzz` in `fuzz/`.
- `tests/anthology.rs` and `scripts/extract-anthology.py`. The test decodes
  real text from the installers of System 7 and Mac OS 8 on Apple's Mac OS
  Anthology discs. The samples are documents, file names, and string
  resources. On macOS, the test also compares each code with Apple's Text
  Encoding Converter. The script gives the number of damaged resources in
  each image.
- `tests/stream.rs`, which compares the results for random input in parts
  with the results for all the input at one time.
- `examples/throughput.rs`, which measures the speed of each encoding.
- The release workflow stops before the upload if the entry for the version
  in `CHANGELOG.md` has no date. A manual run must select a version tag.

### Changed

- **Not compatible with 0.1:** `Encoding::encode_is_lossy` is now
  `Encoding::decode_is_lossy`. The old name said that the encoder loses data.
  But the decoder loses it: two codes decode to the same text, and the text
  does not tell you which code the bytes had. The result is the same as
  before.
- A rule for the Rust version: only a new minor version can make a later
  release of Rust necessary. A patch version never does. This release must
  have Rust 1.81 or later.
- **Not compatible with 0.1:** `DecodeError` and `EncodeError` are
  `#[non_exhaustive]`. A program outside this crate cannot make them with a
  struct expression, and a pattern for them must have `..`.
- Each table uses `u16` values and not pointers. In the old format, the CJK
  tables add approximately 2 MB to a program. In the new format, they add
  approximately 310 KB. The 21 single-byte tables are also approximately
  200 KB smaller. Without the feature `cjk`, a program that uses Mac OS Roman
  is 35% smaller than with 0.1.1. The single-byte encodings give the same
  results as before.
- The encoder finds a mapping with more than one code point with an index
  of first code points. Mac OS Korean has more than 800 such mappings.
- If text encodes, the bytes decode to the same text, or to canonically
  equivalent text if the text was decomposed. Before, decomposed text gave
  an error.

### Fixed

- In Mac OS Devanagari, Gujarati, and Gurmukhi, the encoder wrote a code
  that joined with the byte before it. For example, VIRAMA and then NUKTA
  gave `0xE8 0xE9`, which decodes as VIRAMA and ZERO WIDTH JOINER. Now the
  encoder gives an error for NUKTA at that position.

## [0.1.1] - 2026-08-16

No code changed in this release. The crate gives the same result as 0.1.0.

### Changed

- The README shows a crates.io badge and a docs.rs badge.

### Added

- A release workflow that publishes to crates.io with trusted publishing. The
  package does not contain this workflow.
- `CHANGELOG.md`.

## [0.1.0] - 2026-08-16

First release.

### Added

- 21 single-byte encodings from Apple's mapping files. They include Roman,
  Central European, Cyrillic, Greek, Arabic, Hebrew, and Thai. They also
  include the Indic encodings and the Symbol, Dingbats, and Keyboard font
  encodings.
- `Encoding::decode` and `Encoding::decode_strict` for the two decoder error
  modes of the WHATWG Encoding Standard.
- `Encoding::encode` and `Encoding::encode_html` for the two encoder error
  modes.
- `Encoding::from_label` for the two encodings that the standard names, and
  `Encoding::from_id` for the other 19.
- `Encoding::is_directional`, `Encoding::encode_is_lossy`, and
  `Encoding::defines_every_byte`, which give the unusual conditions in the
  tables.
- The module `macroman` for Mac OS Roman.
- Two conformance test suites. One compares each table with Apple's mapping
  file. The other compares Mac OS Roman with the index file of the standard.

### Notes

- The crate is `no_std` and uses `alloc`. It has no dependencies and no
  features. It must have Rust 1.81 or later.
- The repository does not contain Apple's mapping files. `SOURCES.lock` gives
  the address and the checksum of each file.

[Unreleased]: https://github.com/codybrom/mac-encoding/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/codybrom/mac-encoding/compare/v0.1.1...v1.0.0
[0.1.1]: https://github.com/codybrom/mac-encoding/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/codybrom/mac-encoding/releases/tag/v0.1.0
