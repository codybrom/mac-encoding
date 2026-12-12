//! Tests for the names of the encodings, and for
//! [`mac_encoding::remove_transcoding_hints`].

use mac_encoding::{remove_transcoding_hints, Encoding};

/// Gives all the names of an encoding that [`Encoding::from_name`] knows.
fn names(encoding: Encoding) -> Vec<&'static str> {
    let mut names = vec![encoding.id(), encoding.apple_name()];
    names.extend(encoding.charset_name());
    names.extend(encoding.labels());
    names
}

#[test]
fn no_two_encodings_have_the_same_name() {
    let mut all: Vec<(String, Encoding)> = Vec::new();
    for encoding in mac_encoding::ALL.iter().copied() {
        for name in names(encoding) {
            all.push((name.to_ascii_lowercase(), encoding));
        }
    }
    for (name, encoding) in &all {
        for (other_name, other) in &all {
            assert!(
                name != other_name || encoding == other,
                "{encoding} and {other} both have the name {name}"
            );
        }
    }
}

#[test]
fn from_name_finds_each_name() {
    for encoding in mac_encoding::ALL.iter().copied() {
        for name in names(encoding) {
            assert_eq!(Encoding::from_name(name), Some(encoding), "{name}");
            assert_eq!(
                Encoding::from_name(&format!(" {} ", name.to_ascii_uppercase())),
                Some(encoding),
                "{name}"
            );
        }
    }
    assert_eq!(Encoding::from_name("nonesuch"), None);
    assert_eq!(Encoding::from_name(""), None);
}

#[test]
fn from_name_agrees_with_from_label() {
    for label in [
        "macintosh",
        "x-mac-roman",
        "x-mac-cyrillic",
        "x-mac-ukrainian",
    ] {
        assert_eq!(Encoding::from_name(label), Encoding::from_label(label));
    }
}

#[test]
fn charset_names_are_the_names_of_corefoundation() {
    // The source is `__CFCanonicalNameList` in CFStringEncodingDatabase.c.
    // CoreFoundation writes `x-mac-` and then the name from that list.
    assert_eq!(Encoding::Roman.charset_name(), Some("macintosh"));
    assert_eq!(
        Encoding::CentralEuropean.charset_name(),
        Some("x-mac-centraleurroman")
    );
    assert_eq!(Encoding::Icelandic.charset_name(), Some("x-mac-icelandic"));
    assert_eq!(Encoding::Keyboard.charset_name(), None);
    #[cfg(feature = "cjk")]
    {
        assert_eq!(Encoding::Japanese.charset_name(), Some("x-mac-japanese"));
        assert_eq!(Encoding::Korean.charset_name(), Some("x-mac-korean"));
        assert_eq!(
            Encoding::ChineseSimplified.charset_name(),
            Some("x-mac-simp-chinese")
        );
        assert_eq!(
            Encoding::ChineseTraditional.charset_name(),
            Some("x-mac-trad-chinese")
        );
        // The standard does not know these names.
        assert_eq!(Encoding::from_label("x-mac-japanese"), None);
        assert_eq!(
            Encoding::from_name("x-mac-japanese"),
            Some(Encoding::Japanese)
        );
    }
    // Each encoding except Mac OS Keyboard and the old variants has a name.
    // CoreFoundation has no name for a variant. Its `TextEncoding` number
    // has a variant value above bit 16.
    for encoding in mac_encoding::ALL.iter().copied() {
        let variant = encoding.text_encoding() > 0xFFFF;
        assert_eq!(
            encoding.charset_name().is_none(),
            encoding == Encoding::Keyboard || variant,
            "{encoding}"
        );
    }
}

#[test]
fn hints_are_removed_and_other_characters_stay() {
    assert_eq!(remove_transcoding_hints("\u{00AE}\u{F87F}"), "\u{00AE}");
    // A hint for a group comes before the group.
    assert_eq!(remove_transcoding_hints("\u{F860}AB"), "AB");
    // The Apple logo and the metric characters are not hints.
    let kept = "\u{F8FF}\u{F880}\u{F881}\u{F85F}";
    assert_eq!(remove_transcoding_hints(kept), kept);
    // Text with no hint is not copied.
    assert!(matches!(
        remove_transcoding_hints("CODE"),
        std::borrow::Cow::Borrowed("CODE")
    ));
}

#[test]
fn removing_hints_never_removes_a_standard_character() {
    // Each decoded text, with its hints removed, is not empty. Thus each
    // code shows a character that is not a hint.
    for encoding in mac_encoding::ALL.iter().copied() {
        for lead in 0..=0xFFu8 {
            let one = encoding.decode(&[lead]);
            assert!(!remove_transcoding_hints(&one).is_empty(), "{encoding}");
            for trail in 0..=0xFFu8 {
                if let Ok(text) = encoding.decode_strict(&[lead, trail]) {
                    assert!(
                        !remove_transcoding_hints(&text).is_empty(),
                        "{encoding}: {lead:02X}{trail:02X}"
                    );
                }
            }
        }
    }
}
