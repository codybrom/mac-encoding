//! Finds the encoding from the data that classic Mac OS keeps with text: a
//! script code, a region code, a language code, a font, or a `TextEncoding`
//! number.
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
//! `TextCommon.h`. The comments in `Script.h` give the encoding of each
//! language code. The font ID ranges are from Apple Technical Note TE 02,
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
const VER_UKRAINE: i16 = 62;
const VER_SLOVENIAN: i16 = 66;
const VER_CROATIA: i16 = 68;
const VER_SCOTTISH_GAELIC: i16 = 75;
const VER_MANX_GAELIC: i16 = 76;
const VER_BRETON: i16 = 77;
const VER_NUNAVUT: i16 = 78;
const VER_WELSH: i16 = 79;
const VER_IRISH_GAELIC_SCRIPT: i16 = 81;

/// Other `TextEncoding` numbers for the encodings in this crate.
///
/// A `TextEncoding` has the base encoding in bits 0 to 15 and the variant in
/// bits 16 to 25. The current encodings have the variant 0, the "default
/// variant". `TextCommon.h` also gives a number to the euro sign variant.
/// That is the same encoding.
const OTHER_NUMBERS: &[(u32, Encoding)] = &[
    // kTextEncodingMacUkrainian. `TextCommon.h` says that it "maps to
    // kTextEncodingMacCyrillic variant".
    (0x98, Encoding::Cyrillic),
    // kMacRomanEuroSignVariant (2).
    (0x2_0000, Encoding::Roman),
    // kMacGreekEuroSignVariant (2).
    (0x2_0006, Encoding::Greek),
    // kMacCyrillicEuroSignVariant (3).
    (0x3_0007, Encoding::Cyrillic),
    // kMacCroatianEuroSignVariant (2).
    (0x2_0024, Encoding::Croatian),
    // kMacIcelandicStdEuroSignVariant (4).
    (0x4_0025, Encoding::Icelandic),
    // kMacRomanianEuroSignVariant (2).
    (0x2_0026, Encoding::Romanian),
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

    /// Finds the encoding for a language code.
    ///
    /// The comment of each language code in `Script.h` gives its script, for
    /// example "modified smRoman/Icelandic script" for `langIcelandic` (15).
    /// This function gives the encoding of that script. The result is `None`
    /// if the comment gives no script code, for example "Roman script" for
    /// `langMaltese` (16) or "Cyrillic script" for `langUzbek` (47). Mac OS
    /// Roman and Mac OS Cyrillic do not have all the letters of those
    /// languages. The result is also `None` for a language with a script
    /// that has no encoding in this crate, for example `langTibetan` (63).
    ///
    /// Older documents disagree with `Script.h` about one language. The THINK
    /// Reference gives `smEastEurRoman` for `langRomanian` (37). `Script.h`
    /// and Apple's `ReadMe.txt` give Mac OS Romanian, and this function obeys
    /// them.
    ///
    /// Five languages have "smRoman or modified smRoman/Celtic script":
    /// Irish Gaelic, Welsh, Breton, Scottish Gaelic, and Manx Gaelic. This
    /// function gives Mac OS Celtic for them. Mac OS Celtic has the letters
    /// of Mac OS Roman that these languages use.
    ///
    /// ```
    /// # use mac_encoding::Encoding;
    /// assert_eq!(Encoding::from_language(15), Some(Encoding::Icelandic));
    /// assert_eq!(Encoding::from_language(0), Some(Encoding::Roman));
    /// assert_eq!(Encoding::from_language(16), None);
    /// ```
    pub fn from_language(language: i16) -> Option<Self> {
        let encoding = match language {
            // English, French, German, Italian, Dutch, Swedish, Spanish,
            // Danish, Portuguese, Norwegian, Finnish, Flemish, Albanian,
            // Indonesian, Malay, Somali, Swahili, Kinyarwanda, Rundi, Nyanja,
            // Malagasy, Basque, Catalan, Latin, Quechua, Guarani, Aymara,
            // Javanese, Sundanese, Galician, Afrikaans, Tongan, Greenlandic,
            // and Nynorsk: "smRoman script".
            0..=9 | 13 | 34 | 36 | 81 | 83 | 88..=93 | 129..=134 | 138..=141 | 147 | 149 | 151 => {
                Encoding::Roman
            }
            // Greek: "Greek script (monotonic) using smRoman script code".
            14 => Encoding::Greek,
            // Icelandic and Faroese: "modified smRoman/Icelandic script".
            15 | 30 => Encoding::Icelandic,
            // Turkish: "modified smRoman/Turkish script".
            17 => Encoding::Turkish,
            // Croatian and Slovenian: "modified smRoman/Croatian script".
            18 | 40 => Encoding::Croatian,
            // Romanian: "modified smRoman/Romanian script".
            37 => Encoding::Romanian,
            // Irish Gaelic, Breton, Scottish Gaelic, and Manx Gaelic: "smRoman
            // or modified smRoman/Celtic script". Welsh: "modified
            // smRoman/Celtic script".
            35 | 128 | 142 | 144 | 145 => Encoding::Celtic,
            // Irish Gaelic in the old script: "modified smRoman/Gaelic script
            // (using dot above)".
            146 => Encoding::Gaelic,
            // Hebrew and Yiddish: "smHebrew script".
            10 | 41 => Encoding::Hebrew,
            #[cfg(feature = "cjk")]
            11 => Encoding::Japanese,
            // "Chinese (Mandarin) in traditional characters".
            #[cfg(feature = "cjk")]
            19 => Encoding::ChineseTraditional,
            // "Chinese (Mandarin) in simplified characters".
            #[cfg(feature = "cjk")]
            33 => Encoding::ChineseSimplified,
            #[cfg(feature = "cjk")]
            23 => Encoding::Korean,
            // Arabic, Urdu, and Kurdish: "smArabic script".
            12 | 20 | 60 => Encoding::Arabic,
            // Farsi: "modified smArabic/Farsi script".
            31 => Encoding::Farsi,
            // Hindi, Nepali, Sanskrit, and Marathi: "smDevanagari script".
            21 | 64..=66 => Encoding::Devanagari,
            22 => Encoding::Thai,
            69 => Encoding::Gujarati,
            // Punjabi: "smGurmukhi script".
            70 => Encoding::Gurmukhi,
            // Lithuanian, Polish, Hungarian, Estonian, Latvian, Czech, and
            // Slovak: "smCentralEuroRoman script".
            24..=28 | 38 | 39 => Encoding::CentralEuropean,
            // Russian, Serbian, Macedonian, Bulgarian, Byelorussian, and
            // Moldavian: "smCyrillic script". Ukrainian: "modified
            // smCyrillic/Ukrainian script". Mac OS Cyrillic has the
            // Ukrainian letters from Mac OS 9.
            32 | 42..=46 | 53 => Encoding::Cyrillic,
            // Inuktitut: "Inuit script using smEthiopic script code".
            143 => Encoding::Inuit,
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

    /// Gives the variant of this encoding that a Mac OS release used.
    ///
    /// Apple changed seven encodings for the euro sign. Refer to
    /// [old variants](crate#old-variants). For text from an old release, use
    /// the encoding that the release used. `version` is the version of the
    /// release, for example `(7, 5, 3)` for System 7.5.3 or `(8, 1, 0)` for
    /// Mac OS 8.1. `region` is the system region code. Only Mac OS Cyrillic
    /// uses it: before Mac OS 9.0, a Ukrainian system (`verUkraine`, 62) used
    /// [`Encoding::UkrainianCurrencySign`], and the other systems used
    /// [`Encoding::CyrillicCurrencySign`].
    ///
    /// The result is the same if `self` is a variant. Thus
    /// [`Encoding::RomanCurrencySign`] with Mac OS 9 gives
    /// [`Encoding::Roman`]. An encoding with no old variant gives itself.
    ///
    /// The Cyrillic Language Kit also used `UkrainianCurrencySign`, on a
    /// system with any region code. The function cannot know about the kit.
    /// For text from such a system, select the variant yourself.
    ///
    /// ```
    /// # use mac_encoding::Encoding;
    /// let roman = Encoding::from_script(0, 0).unwrap();
    /// assert_eq!(roman.for_system((7, 5, 3), 0), Encoding::RomanCurrencySign);
    /// assert_eq!(roman.for_system((8, 5, 0), 0), Encoding::Roman);
    ///
    /// // Mac OS Cyrillic changed in Mac OS 9.0.
    /// let cyrillic = Encoding::Cyrillic;
    /// assert_eq!(cyrillic.for_system((8, 6, 0), 49), Encoding::CyrillicCurrencySign);
    /// assert_eq!(cyrillic.for_system((8, 6, 0), 62), Encoding::UkrainianCurrencySign);
    /// assert_eq!(cyrillic.for_system((9, 0, 0), 62), Encoding::Cyrillic);
    /// ```
    pub fn for_system(self, version: (u8, u8, u8), region: i16) -> Self {
        // The current encoding, its old variant, and the first release with
        // the current encoding. The "Used before" column of the table in the
        // crate documentation gives the releases.
        let (current, old, first_current) = match self {
            Encoding::Roman | Encoding::RomanCurrencySign => {
                (Encoding::Roman, Encoding::RomanCurrencySign, (8, 5, 0))
            }
            Encoding::Croatian | Encoding::CroatianCurrencySign => (
                Encoding::Croatian,
                Encoding::CroatianCurrencySign,
                (8, 5, 0),
            ),
            Encoding::Icelandic | Encoding::IcelandicCurrencySign => (
                Encoding::Icelandic,
                Encoding::IcelandicCurrencySign,
                (8, 5, 0),
            ),
            Encoding::Romanian | Encoding::RomanianCurrencySign => (
                Encoding::Romanian,
                Encoding::RomanianCurrencySign,
                (8, 5, 0),
            ),
            Encoding::Cyrillic
            | Encoding::CyrillicCurrencySign
            | Encoding::UkrainianCurrencySign => {
                let old = if region == VER_UKRAINE {
                    Encoding::UkrainianCurrencySign
                } else {
                    Encoding::CyrillicCurrencySign
                };
                (Encoding::Cyrillic, old, (9, 0, 0))
            }
            Encoding::Greek | Encoding::GreekNoEuroSign => {
                (Encoding::Greek, Encoding::GreekNoEuroSign, (9, 2, 2))
            }
            other => return other,
        };
        if version < first_current {
            old
        } else {
            current
        }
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
    /// numbers from 0x80. An old variant has its variant value in bits 16 to
    /// 25. Refer to [`Self::from_text_encoding`].
    pub fn text_encoding(self) -> u32 {
        self.table().text_encoding
    }

    /// Finds the encoding with this `TextEncoding` number.
    ///
    /// A `TextEncoding` has the variant in bits 16 to 25. Thus an old
    /// variant has its own number. For example,
    /// [`Encoding::RomanCurrencySign`] is `0x10000`, the number that
    /// `CreateTextEncoding(kTextEncodingMacRoman,
    /// kMacRomanCurrencySignVariant, 0)` gives.
    ///
    /// The function also accepts these numbers:
    ///
    /// - `kTextEncodingMacUkrainian` (0x98) gives [`Encoding::Cyrillic`].
    ///   `TextCommon.h` says that this number "maps to
    ///   kTextEncodingMacCyrillic variant". This agrees with the label
    ///   `x-mac-ukrainian` in the standard.
    /// - The numbers of the euro sign variants give the current encodings.
    ///   For example, `kMacRomanEuroSignVariant` (`0x20000`) gives
    ///   [`Encoding::Roman`].
    ///
    /// The result is `None` for a font variant, for example
    /// `kMacArabicTrueTypeVariant`. This crate has no font variants.
    ///
    /// ```
    /// # use mac_encoding::Encoding;
    /// assert_eq!(Encoding::from_text_encoding(35), Some(Encoding::Turkish));
    /// assert_eq!(Encoding::from_text_encoding(0x98), Some(Encoding::Cyrillic));
    /// assert_eq!(
    ///     Encoding::from_text_encoding(0x1_0000),
    ///     Some(Encoding::RomanCurrencySign)
    /// );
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
