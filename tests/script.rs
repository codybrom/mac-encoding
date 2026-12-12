//! Tests for the script codes, the region codes, the font names, and the
//! `TextEncoding` numbers.
//!
//! The expected values are from Apple's files: section 9 of `ReadMe.txt`
//! with the mapping files, `Script.h`, and `TextCommon.h`. These tests do
//! not use the functions of the crate to make the expected values.

use mac_encoding::Encoding;

/// Each encoding and its number in `TextCommon.h`.
const TEXT_ENCODINGS: &[(Encoding, u32)] = &[
    (Encoding::Roman, 0),
    #[cfg(feature = "cjk")]
    (Encoding::Japanese, 1),
    #[cfg(feature = "cjk")]
    (Encoding::ChineseTraditional, 2),
    #[cfg(feature = "cjk")]
    (Encoding::Korean, 3),
    (Encoding::Arabic, 4),
    (Encoding::Hebrew, 5),
    (Encoding::Greek, 6),
    (Encoding::Cyrillic, 7),
    (Encoding::Devanagari, 9),
    (Encoding::Gurmukhi, 10),
    (Encoding::Gujarati, 11),
    (Encoding::Thai, 21),
    #[cfg(feature = "cjk")]
    (Encoding::ChineseSimplified, 25),
    (Encoding::CentralEuropean, 29),
    (Encoding::Symbol, 33),
    (Encoding::Dingbats, 34),
    (Encoding::Turkish, 35),
    (Encoding::Croatian, 36),
    (Encoding::Icelandic, 37),
    (Encoding::Romanian, 38),
    (Encoding::Celtic, 39),
    (Encoding::Gaelic, 40),
    (Encoding::Keyboard, 41),
    (Encoding::Farsi, 0x8C),
    (Encoding::Inuit, 0xEC),
    // The old variants: the variant value is in bits 16 to 25. The values
    // are the results of `CreateTextEncoding` in CoreServices.
    (Encoding::RomanCurrencySign, 0x1_0000),
    (Encoding::GreekNoEuroSign, 0x1_0006),
    (Encoding::CyrillicCurrencySign, 0x1_0007),
    (Encoding::UkrainianCurrencySign, 0x2_0007),
    (Encoding::CroatianCurrencySign, 0x1_0024),
    (Encoding::IcelandicCurrencySign, 0x2_0025),
    (Encoding::RomanianCurrencySign, 0x1_0026),
];

#[test]
fn each_encoding_has_the_number_in_text_common() {
    assert_eq!(TEXT_ENCODINGS.len(), mac_encoding::ALL.len());
    for &(encoding, value) in TEXT_ENCODINGS {
        assert_eq!(encoding.text_encoding(), value, "{encoding}");
        assert_eq!(Encoding::from_text_encoding(value), Some(encoding));
    }
}

#[test]
fn ukrainian_is_cyrillic() {
    assert_eq!(Encoding::from_text_encoding(0x98), Some(Encoding::Cyrillic));
}

#[test]
fn a_euro_sign_variant_is_the_current_encoding() {
    let cases = [
        (0x2_0000, Encoding::Roman),     // kMacRomanEuroSignVariant
        (0x2_0006, Encoding::Greek),     // kMacGreekEuroSignVariant
        (0x3_0007, Encoding::Cyrillic),  // kMacCyrillicEuroSignVariant
        (0x2_0024, Encoding::Croatian),  // kMacCroatianEuroSignVariant
        (0x4_0025, Encoding::Icelandic), // kMacIcelandicStdEuroSignVariant
        (0x2_0026, Encoding::Romanian),  // kMacRomanianEuroSignVariant
    ];
    for (value, encoding) in cases {
        assert_eq!(
            Encoding::from_text_encoding(value),
            Some(encoding),
            "{value:#X}"
        );
        // The base encoding is in bits 0 to 15.
        assert_eq!(encoding.text_encoding(), value & 0xFFFF);
    }
    // Font variants: kMacArabicTrueTypeVariant and
    // kMacIcelandicTTCurrSignVariant.
    assert_eq!(Encoding::from_text_encoding(0x1_0004), None);
    assert_eq!(Encoding::from_text_encoding(0x3_0025), None);
}

#[test]
fn numbers_with_no_encoding_give_none() {
    // kTextEncodingMacRSymbol, smUninterp, kTextEncodingMacTibetan,
    // kTextEncodingMacVT100, kTextEncodingMacHFS, and Unicode.
    for value in [8, 26, 32, 0xFC, 0xFF, 0x100] {
        assert_eq!(Encoding::from_text_encoding(value), None, "{value}");
    }
}

#[test]
fn without_a_special_region_the_script_code_selects_the_encoding() {
    // Region 0 is verUS. A script encoding has the script code as its
    // `TextEncoding` number.
    for &(encoding, value) in TEXT_ENCODINGS {
        if value < 32 {
            let script = i16::try_from(value).unwrap();
            assert_eq!(Encoding::from_script(script, 0), Some(encoding), "{script}");
        }
    }
}

#[test]
fn script_codes_with_no_encoding_give_none() {
    // smRSymbol (8), smOriya (12) to smGeorgian (23) other than smThai,
    // smArmenian, smTibetan, smMongolian, smEthiopic without verNunavut,
    // smVietnamese, smExtArabic, smUninterp, and values out of range.
    let none = [
        8,
        12,
        13,
        20,
        22,
        24,
        26,
        27,
        28,
        30,
        31,
        32,
        -1,
        64,
        i16::MAX,
    ];
    for script in none {
        assert_eq!(Encoding::from_script(script, 0), None, "{script}");
    }
}

#[test]
fn the_region_selects_a_roman_variant() {
    // Section 9a of ReadMe.txt.
    let cases = [
        (24, Encoding::Turkish),   // verTurkey
        (68, Encoding::Croatian),  // verCroatia
        (66, Encoding::Croatian),  // verSlovenian
        (25, Encoding::Croatian),  // verYugoCroatian
        (21, Encoding::Icelandic), // verIceland
        (47, Encoding::Icelandic), // verFaroeIsl
        (39, Encoding::Romanian),  // verRomania
        (50, Encoding::Celtic),    // verIreland
        (75, Encoding::Celtic),    // verScottishGaelic
        (76, Encoding::Celtic),    // verManxGaelic
        (77, Encoding::Celtic),    // verBreton
        (79, Encoding::Celtic),    // verWelsh
        (81, Encoding::Gaelic),    // verIrishGaelicScript
        (20, Encoding::Greek),     // verGreece
        (0, Encoding::Roman),      // verUS
        (1, Encoding::Roman),      // verFrance
        (108, Encoding::Roman),    // verIrelandEnglish
    ];
    for (region, encoding) in cases {
        assert_eq!(Encoding::from_script(0, region), Some(encoding), "{region}");
    }
}

#[test]
fn the_region_selects_farsi_and_inuit() {
    // Sections 9e and 9o of ReadMe.txt.
    assert_eq!(Encoding::from_script(4, 48), Some(Encoding::Farsi));
    assert_eq!(Encoding::from_script(4, 0), Some(Encoding::Arabic));
    assert_eq!(Encoding::from_script(28, 78), Some(Encoding::Inuit));
    assert_eq!(Encoding::from_script(28, 0), None);
}

#[test]
fn the_region_has_no_effect_on_other_scripts() {
    // verTurkey with smCyrillic is not Turkish, and verIran with smHebrew is
    // not Farsi.
    assert_eq!(Encoding::from_script(7, 24), Some(Encoding::Cyrillic));
    assert_eq!(Encoding::from_script(5, 48), Some(Encoding::Hebrew));
    assert_eq!(
        Encoding::from_script(29, 68),
        Some(Encoding::CentralEuropean)
    );
}

#[test]
fn three_fonts_have_their_own_encoding() {
    assert_eq!(Encoding::from_font_name("Symbol"), Some(Encoding::Symbol));
    assert_eq!(Encoding::from_font_name("symbol"), Some(Encoding::Symbol));
    assert_eq!(
        Encoding::from_font_name("Zapf Dingbats"),
        Some(Encoding::Dingbats)
    );
    assert_eq!(
        Encoding::from_font_name(".Keyboard"),
        Some(Encoding::Keyboard)
    );
    assert_eq!(Encoding::from_font_name("Geneva"), None);
    assert_eq!(Encoding::from_font_name("Keyboard"), None);
    assert_eq!(Encoding::from_font_name("Symbol "), None);
}

#[test]
fn each_language_gives_the_encoding_in_script_h() {
    // The comments of the language codes in `Script.h`.
    let cases = [
        (0, Some(Encoding::Roman)),            // langEnglish: smRoman script
        (14, Some(Encoding::Greek)),           // langGreek: "using smRoman script code"
        (15, Some(Encoding::Icelandic)),       // langIcelandic
        (30, Some(Encoding::Icelandic)),       // langFaroese
        (17, Some(Encoding::Turkish)),         // langTurkish
        (18, Some(Encoding::Croatian)),        // langCroatian
        (40, Some(Encoding::Croatian)),        // langSlovenian
        (37, Some(Encoding::Romanian)),        // langRomanian
        (128, Some(Encoding::Celtic)),         // langWelsh
        (35, Some(Encoding::Celtic)),          // langIrishGaelic
        (146, Some(Encoding::Gaelic)),         // langIrishGaelicScript
        (31, Some(Encoding::Farsi)),           // langFarsi
        (20, Some(Encoding::Arabic)),          // langUrdu
        (41, Some(Encoding::Hebrew)),          // langYiddish
        (45, Some(Encoding::Cyrillic)),        // langUkrainian
        (25, Some(Encoding::CentralEuropean)), // langPolish
        (66, Some(Encoding::Devanagari)),      // langMarathi
        (70, Some(Encoding::Gurmukhi)),        // langPunjabi
        (143, Some(Encoding::Inuit)),          // langInuktitut
        (16, None),                            // langMaltese: "Roman script"
        (47, None),                            // langUzbek: "Cyrillic script"
        (59, None),                            // langPashto: "Arabic script"
        (63, None),                            // langTibetan
        (148, None),                           // langGreekAncient
        (32767, None),                         // langUnspecified
        (-1, None),
    ];
    for (language, encoding) in cases {
        assert_eq!(Encoding::from_language(language), encoding, "{language}");
    }
    #[cfg(feature = "cjk")]
    {
        assert_eq!(Encoding::from_language(11), Some(Encoding::Japanese));
        assert_eq!(
            Encoding::from_language(19),
            Some(Encoding::ChineseTraditional)
        );
        assert_eq!(
            Encoding::from_language(33),
            Some(Encoding::ChineseSimplified)
        );
        assert_eq!(Encoding::from_language(23), Some(Encoding::Korean));
    }
}

#[test]
fn the_language_agrees_with_the_region() {
    // A language and its region give the same encoding.
    let pairs = [
        (17, 24),  // Turkish, verTurkey
        (15, 21),  // Icelandic, verIceland
        (18, 68),  // Croatian, verCroatia
        (37, 39),  // Romanian, verRomania
        (128, 79), // Welsh, verWelsh
        (146, 81), // Irish Gaelic script, verIrishGaelicScript
        (14, 20),  // Greek, verGreece
    ];
    for (language, region) in pairs {
        assert_eq!(
            Encoding::from_language(language),
            Encoding::from_script(0, region),
            "{language}"
        );
    }
    assert_eq!(Encoding::from_language(31), Encoding::from_script(4, 48));
    assert_eq!(Encoding::from_language(143), Encoding::from_script(28, 78));
}

#[test]
fn font_ids_are_in_the_ranges_of_te_02() {
    use mac_encoding::script_of_font;
    // The table in Apple Technical Note TE 02.
    let cases = [
        (0, None),
        (1, None),
        (2, Some(0)),
        (3, Some(0)), // Geneva
        (16382, Some(0)),
        (16383, Some(0)), // Chicago on a system that is not Roman
        (16384, Some(1)), // Japanese: 16384 - 16895
        (16895, Some(1)),
        (16896, Some(2)),  // Chinese: 16896 - 17407
        (17920, Some(4)),  // Arabic: 17920 - 18431
        (19456, Some(7)),  // Russian: 19456 - 19967
        (26624, Some(21)), // Thai: 26624 - 27135
        (30720, Some(29)), // Non-Cyrillic Slavic: 30720 - 31231
        (32255, Some(31)), // Sindhi: 31744 - 32255
        (32256, Some(32)), // Uninterpreted symbols: 32256 - 32767
        (32767, Some(32)),
        (-1, None),
        (i16::MIN, None),
    ];
    for (font, script) in cases {
        assert_eq!(script_of_font(font), script, "{font}");
    }
}

#[test]
fn for_system_gives_the_variant_of_each_release() {
    use Encoding::*;
    // The current encoding, the old variant, the last release with the old
    // variant, and the first release with the current encoding.
    let cases = [
        (Roman, RomanCurrencySign, (8, 1, 0), (8, 5, 0)),
        (Croatian, CroatianCurrencySign, (8, 1, 0), (8, 5, 0)),
        (Icelandic, IcelandicCurrencySign, (8, 1, 0), (8, 5, 0)),
        (Romanian, RomanianCurrencySign, (8, 1, 0), (8, 5, 0)),
        (Cyrillic, CyrillicCurrencySign, (8, 6, 0), (9, 0, 0)),
        (Greek, GreekNoEuroSign, (9, 2, 1), (9, 2, 2)),
    ];
    for (current, old, last_old, first_current) in cases {
        for encoding in [current, old] {
            assert_eq!(encoding.for_system(last_old, 0), old, "{encoding}");
            assert_eq!(encoding.for_system(first_current, 0), current, "{encoding}");
            assert_eq!(encoding.for_system((10, 0, 0), 0), current, "{encoding}");
        }
    }
    // Only Mac OS Cyrillic uses the region code. 62 is verUkraine.
    for encoding in [Cyrillic, CyrillicCurrencySign, UkrainianCurrencySign] {
        assert_eq!(encoding.for_system((8, 6, 0), 62), UkrainianCurrencySign);
        assert_eq!(encoding.for_system((8, 6, 0), 49), CyrillicCurrencySign);
        assert_eq!(encoding.for_system((9, 0, 0), 62), Cyrillic);
    }
    assert_eq!(Roman.for_system((7, 5, 3), 62), RomanCurrencySign);
    // Each other encoding gives itself, and the old variants are the seven
    // with a variant value in their `TextEncoding` number.
    let mut old = Vec::new();
    for encoding in mac_encoding::ALL.iter().copied() {
        let result = encoding.for_system((7, 0, 0), 0);
        if result != encoding {
            old.push(result);
        }
        assert_eq!(result.for_system((7, 0, 0), 0), result, "{encoding}");
    }
    let mut variants: Vec<Encoding> = mac_encoding::ALL
        .iter()
        .copied()
        .filter(|e| e.text_encoding() >> 16 != 0)
        .collect();
    old.push(UkrainianCurrencySign);
    old.sort();
    old.dedup();
    variants.sort();
    assert_eq!(old, variants);
}
