//! Finds the encoding from the data that classic Mac OS keeps with text: a
//! script code, a region code, a font, or a `TextEncoding` number.
//!
//! Classic Mac OS does not keep an encoding name with text. The Script
//! Manager identifies an encoding by its script code. Font family IDs are in
//! ranges, and each range has a script code. A file name has the script code
//! in the field `fdScript` of its Finder information. Some encodings share a
//! script code. The system region code or the font name tells you which of
//! them to use.
//!
//! The source of the rules is section 9, "Mac OS legacy encodings", of
//! Apple's `ReadMe.txt`. That file is with the mapping files.
//! `SOURCES.lock` gives its address. The numbers of the script codes and the
//! region codes are from `Script.h`, and the `TextEncoding` numbers are from
//! `TextCommon.h`. The font ID ranges are from Apple Technical Note TE 02,
//! "Font Family Numbers".

use crate::{Encoding, ALL};

// Script codes, from `Script.h`.
const SM_ROMAN: i16 = 0;
#[cfg(feature = "cjk")]
const SM_JAPANESE: i16 = 1;
#[cfg(feature = "cjk")]
const SM_TRAD_CHINESE: i16 = 2;
#[cfg(feature = "cjk")]
const SM_KOREAN: i16 = 3;
const SM_ARABIC: i16 = 4;
const SM_HEBREW: i16 = 5;
const SM_GREEK: i16 = 6;
const SM_CYRILLIC: i16 = 7;
const SM_DEVANAGARI: i16 = 9;
const SM_GURMUKHI: i16 = 10;
const SM_GUJARATI: i16 = 11;
const SM_THAI: i16 = 21;
#[cfg(feature = "cjk")]
const SM_SIMP_CHINESE: i16 = 25;
const SM_ETHIOPIC: i16 = 28;
const SM_CENTRAL_EURO_ROMAN: i16 = 29;

// Region codes, from `Script.h`.
const VER_GREECE: i16 = 20;
const VER_ICELAND: i16 = 21;
const VER_TURKEY: i16 = 24;
const VER_YUGO_CROATIAN: i16 = 25;
const VER_ROMANIA: i16 = 39;
const VER_FAROE_ISL: i16 = 47;
const VER_IRAN: i16 = 48;
const VER_IRELAND: i16 = 50;
const VER_SLOVENIAN: i16 = 66;
const VER_CROATIA: i16 = 68;
const VER_SCOTTISH_GAELIC: i16 = 75;
const VER_MANX_GAELIC: i16 = 76;
const VER_BRETON: i16 = 77;
const VER_NUNAVUT: i16 = 78;
const VER_WELSH: i16 = 79;
const VER_IRISH_GAELIC_SCRIPT: i16 = 81;

/// Other `TextEncoding` numbers for the encodings in this crate.
const OTHER_NUMBERS: &[(u32, Encoding)] = &[
    // kTextEncodingMacUkrainian. `TextCommon.h` says that it "maps to
    // kTextEncodingMacCyrillic variant".
    (0x98, Encoding::Cyrillic),
];

/// The first font family ID of the ranges for the scripts other than
/// `smRoman`. Each script has 512 IDs.
const FIRST_NON_ROMAN_FONT: i16 = 16384;
const FONTS_PER_SCRIPT: i16 = 512;

/// Gives the script code of a font family ID.
///
/// Apple Technical Note TE 02, "Font Family Numbers", gives the ranges:
///
/// | Font family IDs | Script code |
/// | --- | --- |
/// | 0 and 1 | None. These IDs are the system font and the application font of the system script. |
/// | 2 to 16383 | 0, `smRoman` |
/// | 16384 to 32767 | 1 to 32, in ranges of 512 IDs. For example, 16384 to 16895 is 1, `smJapanese`. |
///
/// The result is `None` for 0, 1, and a negative ID. Font family ID 16383
/// is Chicago on a system with a script other than Roman. Thus it is
/// `smRoman`. Script code 32, `smUninterp`, is for fonts of symbols, for
/// example the symbols of a palette.
///
/// A script code does not identify Mac OS Symbol, Dingbats, and Keyboard. Use
/// the font name for them. Refer to [`Encoding::from_font_name`].
///
/// ```
/// # use mac_encoding::{script_of_font, Encoding};
/// assert_eq!(script_of_font(3), Some(0)); // Geneva
/// assert_eq!(script_of_font(16384), Some(1)); // smJapanese
/// assert_eq!(script_of_font(0), None);
///
/// // A font name first, then the script code of the font ID.
/// let (font_id, name, region) = (17920, "Cairo", 0);
/// let encoding = Encoding::from_font_name(name)
///     .or_else(|| Encoding::from_script(script_of_font(font_id)?, region));
/// assert_eq!(encoding, Some(Encoding::Arabic));
/// ```
pub fn script_of_font(font_id: i16) -> Option<i16> {
    match font_id {
        2..FIRST_NON_ROMAN_FONT => Some(SM_ROMAN),
        FIRST_NON_ROMAN_FONT.. => Some((font_id - FIRST_NON_ROMAN_FONT) / FONTS_PER_SCRIPT + 1),
        _ => None,
    }
}

impl Encoding {
    /// Finds the encoding for a script code and a system region code.
    ///
    /// This function obeys section 9 of Apple's `ReadMe.txt`. The script
    /// code selects the encoding. For script code 0 (`smRoman`) and 4
    /// (`smArabic`), the region code can select a different encoding. For
    /// example, `smRoman` with `verTurkey` (24) is Mac OS Turkish. For the
    /// other script codes, the region code has no effect. If you do not know
    /// the region code, use 0 (`verUS`).
    ///
    /// The result is `None` for a script code that has no encoding in this
    /// crate, for example `smTibetan` (26). Without the feature `cjk`, the
    /// result is also `None` for the four CJK script codes.
    ///
    /// The script code does not identify Mac OS Symbol, Dingbats, or
    /// Keyboard. A font name identifies them. Use [`Self::from_font_name`]
    /// first if you know the font.
    ///
    /// Two conditions have an explanation:
    ///
    /// - `smGreek` (6). Apple's file says that no encoding uses this script
    ///   code: the Greek system uses `smRoman` with `verGreece` (20). But
    ///   `TextCommon.h` gives Mac OS Greek the number 6, the same as
    ///   `smGreek`. Thus this function gives Mac OS Greek for the two.
    /// - Mac OS Inuit has no script code. Apple's file gives it script code
    ///   28 (`smEthiopic`) with region code 78 (`verNunavut`). This crate
    ///   has no Ethiopic encoding. Thus script code 28 with a different
    ///   region code gives `None`.
    ///
    /// The Finder information of a file has the byte `fdScript`. If its
    /// high bit is set, the low seven bits are the script code of the file
    /// name. If not, the name uses the system script. Inside Macintosh
    /// Volume VI, page 9-38, gives this rule.
    ///
    /// ```
    /// # use mac_encoding::Encoding;
    /// assert_eq!(Encoding::from_script(0, 0), Some(Encoding::Roman));
    /// assert_eq!(Encoding::from_script(0, 24), Some(Encoding::Turkish));
    /// assert_eq!(Encoding::from_script(4, 48), Some(Encoding::Farsi));
    /// assert_eq!(Encoding::from_script(26, 0), None);
    /// ```
    pub fn from_script(script: i16, region: i16) -> Option<Self> {
        let encoding = match script {
            SM_ROMAN => match region {
                VER_TURKEY => Encoding::Turkish,
                VER_CROATIA | VER_SLOVENIAN | VER_YUGO_CROATIAN => Encoding::Croatian,
                VER_ICELAND | VER_FAROE_ISL => Encoding::Icelandic,
                VER_ROMANIA => Encoding::Romanian,
                VER_IRELAND | VER_SCOTTISH_GAELIC | VER_MANX_GAELIC | VER_BRETON | VER_WELSH => {
                    Encoding::Celtic
                }
                VER_IRISH_GAELIC_SCRIPT => Encoding::Gaelic,
                VER_GREECE => Encoding::Greek,
                _ => Encoding::Roman,
            },
            #[cfg(feature = "cjk")]
            SM_JAPANESE => Encoding::Japanese,
            #[cfg(feature = "cjk")]
            SM_TRAD_CHINESE => Encoding::ChineseTraditional,
            #[cfg(feature = "cjk")]
            SM_KOREAN => Encoding::Korean,
            #[cfg(feature = "cjk")]
            SM_SIMP_CHINESE => Encoding::ChineseSimplified,
            SM_ARABIC if region == VER_IRAN => Encoding::Farsi,
            SM_ARABIC => Encoding::Arabic,
            SM_HEBREW => Encoding::Hebrew,
            SM_GREEK => Encoding::Greek,
            SM_CYRILLIC => Encoding::Cyrillic,
            SM_DEVANAGARI => Encoding::Devanagari,
            SM_GURMUKHI => Encoding::Gurmukhi,
            SM_GUJARATI => Encoding::Gujarati,
            SM_THAI => Encoding::Thai,
            SM_ETHIOPIC if region == VER_NUNAVUT => Encoding::Inuit,
            SM_CENTRAL_EURO_ROMAN => Encoding::CentralEuropean,
            _ => return None,
        };
        Some(encoding)
    }

    /// Finds the encoding of a font that has its own encoding.
    ///
    /// Three fonts use the script code `smRoman`, but they do not use Mac OS
    /// Roman. Section 9 of Apple's `ReadMe.txt` gives them:
    ///
    /// | Font name | Encoding |
    /// | --- | --- |
    /// | `Symbol` | [`Encoding::Symbol`] |
    /// | `Zapf Dingbats` | [`Encoding::Dingbats`] |
    /// | `.Keyboard` | [`Encoding::Keyboard`] |
    ///
    /// A capital letter and a small letter are equivalent. For all other
    /// fonts the result is `None`. Then use [`Self::from_script`] with the
    /// script code of the font.
    pub fn from_font_name(name: &str) -> Option<Self> {
        [
            ("Symbol", Encoding::Symbol),
            ("Zapf Dingbats", Encoding::Dingbats),
            (".Keyboard", Encoding::Keyboard),
        ]
        .into_iter()
        .find(|(font, _)| font.eq_ignore_ascii_case(name))
        .map(|(_, encoding)| encoding)
    }

    /// Apple's `TextEncoding` number for this encoding.
    ///
    /// `TextCommon.h` gives these numbers, for example
    /// `kTextEncodingMacJapanese` (1). CoreFoundation uses the same numbers
    /// for `CFStringEncoding`. macOS keeps such a number with some text. For
    /// example, the extended attribute `com.apple.TextEncoding` of a file
    /// holds a charset name and this number: `x-mac-japanese;1`. Refer to
    /// [`Self::charset_name`] for the name.
    ///
    /// For an encoding with a script code, the number is the script code.
    /// The other encodings have numbers from 33, and Farsi and Inuit have
    /// numbers from 0x80.
    pub fn text_encoding(self) -> u32 {
        self.table().text_encoding
    }

    /// Finds the encoding with this `TextEncoding` number.
    ///
    /// The function also accepts `kTextEncodingMacUkrainian` (0x98) and gives
    /// [`Encoding::Cyrillic`]. `TextCommon.h` says that this number "maps to
    /// kTextEncodingMacCyrillic variant". This agrees with the label
    /// `x-mac-ukrainian` in the standard.
    ///
    /// ```
    /// # use mac_encoding::Encoding;
    /// assert_eq!(Encoding::from_text_encoding(35), Some(Encoding::Turkish));
    /// assert_eq!(Encoding::from_text_encoding(0x98), Some(Encoding::Cyrillic));
    /// ```
    pub fn from_text_encoding(value: u32) -> Option<Self> {
        ALL.iter()
            .copied()
            .find(|e| e.text_encoding() == value)
            .or_else(|| {
                OTHER_NUMBERS
                    .iter()
                    .find(|(n, _)| *n == value)
                    .map(|(_, e)| *e)
            })
    }
}
