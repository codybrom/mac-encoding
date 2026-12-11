# mac-encoding

[![crates.io](https://img.shields.io/crates/v/mac-encoding.svg)](https://crates.io/crates/mac-encoding)
[![docs.rs](https://docs.rs/mac-encoding/badge.svg)](https://docs.rs/mac-encoding)
[![CI](https://github.com/codybrom/mac-encoding/actions/workflows/ci.yml/badge.svg)](https://github.com/codybrom/mac-encoding/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

This crate translates text between classic Mac OS encodings and Unicode.

The crate has 25 encodings. 21 of them are single-byte encodings. They
include Roman, Central European, Cyrillic, Greek, Arabic, Hebrew, and Thai.
They also include the Indic encodings and the Symbol, Dingbats, and Keyboard
font encodings. The other four are the CJK encodings: Japanese, Chinese
Simplified, Chinese Traditional, and Korean. The crate also has seven old
variants from before the euro sign. The decode and encode operations obey the
WHATWG [Encoding Standard](https://encoding.spec.whatwg.org/).

The crate has no dependencies and no build script. It is `no_std` and uses
`alloc`. It must have Rust 1.81 or later. Only a new minor version can make
a later release of Rust necessary. A patch version never does.

```rust
use mac_encoding::Encoding;

assert_eq!(Encoding::Roman.decode(b"CODE"), "CODE");
assert_eq!(Encoding::Roman.encode("CODE").unwrap(), b"CODE");

// The standard calls Mac OS Roman `macintosh`.
assert_eq!(Encoding::from_label("X-Mac-Roman"), Some(Encoding::Roman));
```

Mac OS Roman is the encoding that most persons use. The module
[`macroman`](src/macroman.rs) is a short front for it.

```rust
use mac_encoding::macroman;

assert_eq!(macroman::decode(b"CODE"), "CODE");
```

## The feature `cjk`

The four CJK tables add approximately 310 KB to a program. The feature `cjk`
controls them, and it is on by default. If your program does not use the CJK
encodings, turn the feature off:

```toml
[dependencies]
mac-encoding = { version = "1", default-features = false }
```

## Input in parts

`Encoding::decode` and `Encoding::encode` must have all the input at one
time. If you read a file in blocks, use a `Decoder` or an `Encoder`. A block
can stop in a two-byte code. The decoder keeps that byte until the next
block. Thus the result is the same as the result for all the input at one
time.

```rust
use mac_encoding::Encoding;

let mut decoder = Encoding::Roman.new_decoder();
let mut text = decoder.decode(b"CO", false);
text += &decoder.decode(b"DE", true);
assert_eq!(text, "CODE");
```

## Names

`Encoding::from_label` knows only the labels in the standard. Apple's software
writes other names, for example `x-mac-japanese`. `Encoding::from_name` also
knows those names, the identifiers, and Apple's names:

```rust
use mac_encoding::Encoding;

assert_eq!(Encoding::from_name("x-mac-turkish"), Some(Encoding::Turkish));
assert_eq!(Encoding::from_label("x-mac-turkish"), None);
```

`Encoding::charset_name` gives the name that Apple's CoreFoundation gives,
for example `x-mac-centraleurroman`.

## Script codes, region codes, and language codes

Classic Mac OS does not keep an encoding name with text. The Script Manager
identifies an encoding by its script code. A file name has the script code in
the Finder information of the file, and each font family ID has a script
code. Some encodings share a script code. The system region code or the font
name tells you which of them to use.

`Encoding::from_script` obeys the rules in section 9 of Apple's `ReadMe.txt`.
`Encoding::from_language` obeys the comments of the language codes in
`Script.h`. `script_of_font` gives the script code of a font family ID, from
the ranges in Apple Technical Note TE 02. `Encoding::from_font_name` finds the
encoding of the fonts Symbol, Zapf Dingbats, and .Keyboard.
`Encoding::text_encoding` gives Apple's `TextEncoding` number from
`TextCommon.h`, and `Encoding::from_text_encoding` finds the encoding for a
number.

```rust
use mac_encoding::Encoding;

// smRoman (0) with verIceland (21) is Mac OS Icelandic.
assert_eq!(Encoding::from_script(0, 21), Some(Encoding::Icelandic));
// smArabic (4) with verIran (48) is Mac OS Farsi.
assert_eq!(Encoding::from_script(4, 48), Some(Encoding::Farsi));
assert_eq!(Encoding::from_font_name("Zapf Dingbats"), Some(Encoding::Dingbats));
assert_eq!(Encoding::from_text_encoding(35), Some(Encoding::Turkish));
// langIcelandic (15).
assert_eq!(Encoding::from_language(15), Some(Encoding::Icelandic));
// Font family ID 17920 is in the range of smArabic (4).
assert_eq!(mac_encoding::script_of_font(17920), Some(4));
```

## Old variants

Apple changed some encodings for the euro sign. Before Mac OS 8.5, byte
`0xDB` in Mac OS Roman was `¤` U+00A4 CURRENCY SIGN. Now it is `€`. Text from
System 7 or Mac OS 8 with a `0xDB` byte has a currency sign. The current
encodings decode it as a euro sign. The bytes alone do not tell you which
character the text had. Use the date of the text, or the system that made
it, to select the encoding.

The crate has the seven old variants that Apple's Text Encoding Converter
has. The notes in each mapping file give the old mappings:

| Variant | Used before | Old characters |
| --- | --- | --- |
| `RomanCurrencySign` | Mac OS 8.5 | `0xDB` `¤` |
| `CroatianCurrencySign` | Mac OS 8.5 | `0xDB` `¤` |
| `IcelandicCurrencySign` | Mac OS 8.5 | `0xDB` `¤` |
| `RomanianCurrencySign` | Mac OS 8.5 | `0xDB` `¤` |
| `CyrillicCurrencySign` | Mac OS 9.0 | `0xA2` `¢`, `0xB6` `∂`, `0xFF` `¤` |
| `UkrainianCurrencySign` | Mac OS 9.0 | `0xFF` `¤` |
| `GreekNoEuroSign` | Mac OS 9.2.2 | `0x9C` soft hyphen, `0xFF` none |

Before Mac OS 9.0, Russian and Bulgarian systems used
`CyrillicCurrencySign`. Ukrainian systems and the Cyrillic Language Kit used
`UkrainianCurrencySign`.

`Encoding::for_system` gives the variant that a release used, from the
version of the release and the system region code:

```rust
use mac_encoding::Encoding;

assert_eq!(Encoding::Roman.decode(&[0xDB]), "€");
assert_eq!(Encoding::RomanCurrencySign.decode(&[0xDB]), "¤");

// System 7.5.3, United States (region code 0).
let old = Encoding::Roman.for_system((7, 5, 3), 0);
assert_eq!(old, Encoding::RomanCurrencySign);
// Mac OS 8.6, Ukraine (region code 62).
let old = Encoding::Cyrillic.for_system((8, 6, 0), 62);
assert_eq!(old, Encoding::UkrainianCurrencySign);
```

Apple's Text Encoding Converter decodes each byte of each variant to the same
character as this crate. The one difference is byte `0xFF` of
`GreekNoEuroSign`. Apple's note says that it had no character. The converter
gives it a private use character.

## Decomposed text

Unicode can write `é` as one code point, U+00E9, or as `e` and U+0301
COMBINING ACUTE ACCENT. HFS+ keeps file names in the decomposed form (NFD).
The encoder accepts the two forms and gives the same bytes. Hangul jamo make a
syllable, also in a code for a syllable and a mark, for example `운` and
U+20DE in Mac OS Korean. Kana with U+3099 make a voiced kana. The decoder
always gives the composed form of Apple's mapping file.

```rust
use mac_encoding::Encoding;

assert_eq!(Encoding::Roman.encode("Cafe\u{301}").unwrap(), b"Caf\x8E");
assert_eq!(Encoding::Roman.decode(b"Caf\x8E"), "Caf\u{E9}");
```

Apple's CoreFoundation obeys the same rules. A comparison of the two encoders
for each decomposed character found no code with different bytes.
CoreFoundation does not encode 28 of the forms that this crate encodes, for
example `=` with U+0338 for `≠`. Unicode makes these forms equivalent.

## Characters with no code

`Encoding::encode` gives an error for a character that the encoding does not
have. `Encoding::encode_html` writes an HTML character reference, as the
standard says. `Encoding::encode_with_replacement` writes a byte that you
select:

```rust
use mac_encoding::Encoding;

assert_eq!(Encoding::Roman.encode_with_replacement("a→b", b'?'), b"a?b");
```

The byte must be a complete one-byte code of the encoding. If not, the
function panics. For example, in Mac OS Japanese, `0x88` is a lead byte, and
it joins with the next byte. In Mac OS Devanagari, `0xE9` joins with `0xE8`
before it. Mac OS Keyboard has no character for `?`.
`Encoding::is_one_byte_code` tells you if a byte is permitted.

Do not encode one character at a time. Some codes are for a sequence of code
points, and the encoder finds a sequence only if it has all of it. If you
have the text in parts, use an `Encoder`.

## Pascal strings and codes

Resources and Finder data keep text as Pascal strings: a length byte, and
then the bytes. `Encoding::decode_pascal` gives the text and the bytes after
the string. `Encoding::encode_pascal` gives an error if the text is too long
for the string.

```rust
use mac_encoding::{Encoding, PascalError};

let (name, rest) = Encoding::Roman.decode_pascal(b"\x08Read Me!\x00").unwrap();
assert_eq!(name, "Read Me!");
assert_eq!(rest, b"\x00");

// A Str31 holds 31 bytes.
let pascal = Encoding::Roman.encode_pascal("Read Me!", 31).unwrap();
assert_eq!(pascal, b"\x08Read Me!");
assert!(matches!(
    Encoding::Roman.encode_pascal(&"x".repeat(32), 31),
    Err(PascalError::TooLong { len: 32, max: 31 })
));

// A resource type is four bytes.
let code: [u8; 4] = Encoding::Roman.encode("TEXT").unwrap().try_into().unwrap();
assert_eq!(&code, b"TEXT");
```

In a CJK encoding, the second byte of a two-byte code can have the same value
as a one-byte code. Thus a cut at a random byte can divide a character.
`Encoding::codes` divides bytes into codes, as the Script Manager routine
`ParseTable` does. `Encoding::floor_code_boundary` finds the last position
before an index that does not divide a code. Use it to cut text to a length.

## The source of the tables

**This repository does not contain the mapping files.** Apple's published
mapping files are available at
<https://www.unicode.org/Public/MAPPINGS/VENDORS/APPLE/>.

A mapping tells you which byte shows which character. A generator in this
crate writes the mappings into `src/tables.rs`.

[`SOURCES.lock`](SOURCES.lock) contains the address and the SHA-256 checksum
of each mapping file, from the last time that the generator wrote the tables.

The mapping files are not necessary to build the crate or to use it. The file
`src/tables.rs` is in the repository, and the crate builds from it.

### How to refresh the tables

Do these steps only if Apple changes a mapping file.

1. Download the mapping files into `data/`:

   ```sh
   ./scripts/fetch-sources.sh
   ```

   The script checks each file against its checksum in `SOURCES.lock`.

2. Write the tables again:

   ```sh
   cargo run -p generate-tables
   ```

3. Format the result and do the tests:

   ```sh
   cargo fmt && cargo test
   ```

To check the files in `data/` but not download them, use
`./scripts/fetch-sources.sh --check`.

If a checksum does not agree, a source file changed or moved.
Examine the change first. Then correct `SOURCES.lock` and do step 2 again.

## Tests

The command `cargo test` runs from a new clone. Most of the tests read only
`src/tables.rs`, which is in the repository:

- `tests/cjk.rs` examines the lead bytes, the errors, and the user-defined
  range of the CJK encodings.
- `tests/stream.rs` makes random input with a fixed start value. It divides
  the input into parts at random positions. The result for the parts must be
  the same as the result for all the input at one time.
- `tests/names.rs` examines the names and the transcoding hints.
- `tests/codes.rs` examines the codes, the boundaries, and the Pascal strings.
- `tests/decomposed.rs` examines decomposed text. It also reads
  `UnicodeData.txt` if it is in `data/`. Its decomposition code is
  independent of the generator.
- `tests/script.rs` examines the script codes, the region codes, the font
  names, and the `TextEncoding` numbers. The expected values are from
  Apple's files.
- `tests/replacement.rs` examines the replacement byte. For each byte of
  each encoding, it compares `Encoding::is_one_byte_code` with the decoder.

Three test files also read the files in `data/`:

- `tests/apple_conformance.rs` compares each table with its mapping file.
- `tests/whatwg_conformance.rs` compares Mac OS Roman with the index file of
  the standard.
- `tests/whatwg_cjk.rs` compares the CJK tables with the index files of
  `Shift_JIS`, `GBK`, `Big5`, and `EUC-KR`. Apple's tables extend those
  standards. Outside Apple's own ranges and variants, the tables differ in
  only 34 codes. The test has the list of those codes.

Each of these files has its own parser, and no parser uses the generator. If
the generator or one parser has a fault, the two results disagree.

These three files read the directory `data/`. Without it, they write a notice
and stop. To run them, download the mapping files first:

```sh
./scripts/fetch-sources.sh
```

`tests/anthology.rs` decodes real text from the Mac OS Anthology (1999), a
set of DVD-ROMs from Apple. Discs 1 to 3 contain the installers of System 7.0
to Mac OS 8.1 in more than 30 languages. The test reads samples from them:
documents, file names, and the strings of `STR#` resources. It decodes each
run of a document with the encoding of the font of the run, as the Mac did.
Each sample that decodes with no error must encode again to the same bytes.
On macOS, the test also compares each code with Apple's Text Encoding
Converter. The two decoders agree on each code, except some codes where this
crate follows Apple's mapping files. `KNOWN_DIFFERENCES` in the test gives
these codes, and the reason for each.

The repository does not contain the discs or the samples. To make the
samples, use `scripts/extract-anthology.py` on macOS. Give it the path of each
disc image:

```sh
python3 -I scripts/extract-anthology.py data/anthology d1.cdr d2.cdr d3.cdr
```

Without the directory `data/anthology/`, the test writes a notice and stops.

The workflow `.github/workflows/ci.yml` downloads the files also. Its five
jobs do these operations:

- run the tests on the stable release and on Rust 1.81, with the feature
  `cjk` and without it
- check the format with `cargo fmt` and the code with `cargo clippy`
- build the crate for a target that has no `std`
- write the tables again and compare the result with `src/tables.rs`
- package the crate with `cargo publish --dry-run`

## Unusual conditions in the tables

- **Four encodings give other characters to the printable ASCII bytes.**
  They are Mac OS Symbol, Dingbats, Keyboard, and Japanese. Mac OS Symbol has
  GREEK CAPITAL LETTER ALPHA at byte `0x41`. Mac OS Japanese has YEN SIGN at
  byte `0x5C` and REVERSE SOLIDUS at byte `0x80`. The standard says that an
  ASCII byte decodes to itself. This rule is not correct for these four
  encodings. Thus the decoder always uses the table.

- **Byte `0xDB` in Mac OS Roman is `€`, not `¤`.** Mac OS 8.5 replaced the
  currency sign with the euro sign. Apple Technote TN1140 gives this change.
  RFC 1345 and the IANA `macintosh` registration show the mapping of 1991.
  Thus they do not agree with this crate.

- **Byte `0xF0` is the Apple logo.** Unicode has no character for it. The
  mapping uses U+F8FF, which is a private use character.

- **Four encodings cannot encode a byte again correctly.** They are Arabic,
  Farsi, Hebrew, and Keyboard. The first three give a direction to each
  mapping. Thus the left-to-right form and the right-to-left form of a
  character have the same code point. Keyboard has one such condition at
  U+2423. Apple's comment for that mapping says "hence no round-trip". The
  function `Encoding::decode_is_lossy` tells you which encodings do this. To
  encode text and then to decode it always gives the same text, or text that
  is canonically equivalent. Only the opposite sequence can give a different
  byte.

- **Mac OS Keyboard has no code for 22 control characters.** Apple's mapping
  files do not include the bytes `0x00` to `0x1F` and the byte `0x7F`. For all
  the other encodings, each of these bytes gives the control character with
  the same value. Mac OS Keyboard gives key symbols to 22 of them. For
  example, byte `0x02` is U+21E5 LEFTWARDS ARROW TO BAR. Thus `encode` gives
  an error for those 22 control characters.

## The CJK encodings

The standard does not have Apple's four CJK encodings. Its `Shift_JIS`, `GBK`,
`Big5`, and `EUC-KR` are different mappings. Apple's encodings extend those
standards, and Apple's mapping files are the source of these tables. Together
the four tables have approximately 38,000 two-byte codes.

- **A lead byte alone is an error.** A two-byte code starts with a lead byte.
  If the byte after a lead byte does not complete a code, the decoder gives
  one error. This is the rule of the `Shift_JIS`, `Big5`, and `EUC-KR`
  decoders in the standard. If the next byte is an ASCII byte, the decoder
  reads it again. If not, the next byte is part of the error. The lead ranges
  come from the notes in each mapping file.

- **Some codes give a sequence of code points.** Unicode has no single
  character for some of Apple's symbols. For example, in Mac OS Korean, the
  code `0xA541` is DIGIT ZERO and COMBINING ENCLOSING SQUARE. The encoder uses
  the longest match. Thus that sequence encodes to `0xA541`, and a `0` alone
  encodes to `0x30`. No sequence contains only ASCII characters.

- **Mac OS Japanese has a user-defined range.** `JAPANESE.TXT` does not list
  the codes `0xF040` to `0xFCFC`. But its notes give a rule for them: they map
  to the private use characters U+E000 to U+E98B. The generator adds these
  codes from that rule.

- **Apple adds transcoding hints.** Unicode has no single character for some
  of Apple's characters. For those characters, Apple adds a private use
  character from U+F860 to U+F87F. Most fonts have no glyph for these hints.
  `remove_transcoding_hints` removes them. The result does not encode back to
  the same bytes.

## Speed

`examples/throughput.rs` measures the speed of each encoding:

```sh
cargo run --release --example throughput
```

## Fuzz tests

The directory `fuzz/` has two targets for `cargo-fuzz`. They run only on the
nightly toolchain:

```sh
cargo +nightly fuzz run decode
cargo +nightly fuzz run encode
```

The targets examine the same conditions as the tests, with input from the
fuzzer. The encode target also compares the text before and after the encoder
with an independent decomposition, from the crate `unicode-normalization`.

## What this crate does not have

Apple's notes describe font variants of Mac OS Japanese, for example the
PostScript screen fonts. Apple publishes no mappings for them. The notes of
Arabic, Farsi, Hebrew, and Icelandic also describe font variants, for example
the TrueType fonts. This crate has no font variants.

The notes of Mac OS Celtic, Gaelic, and Symbol also give changes for Mac OS
8.5. Apple's Text Encoding Converter has no variant numbers for them. Thus
this crate has no old variants for them.

The notes for Chinese Simplified, Chinese Traditional, and Korean give no
rule for a user-defined range. Thus a user-defined code in those encodings
gives an error.

The crate has no separate Mac OS Ukrainian encoding. The file `UKRAINE.TXT`
says that Mac OS 9 put the Ukrainian characters into Mac OS Cyrillic.
This is the reason that `x-mac-cyrillic` in the standard also has the label
`x-mac-ukrainian`. For Ukrainian text from before Mac OS 9.0, use
`UkrainianCurrencySign`.

## License

You can use this crate under the MIT license or under the Apache License 2.0.
The two files are [LICENSE-MIT](LICENSE-MIT) and
[LICENSE-APACHE](LICENSE-APACHE).

The license covers the code in this repository. It does not cover Apple's
mapping files, which this repository does not contain. Refer to "The source of
the tables" above.
