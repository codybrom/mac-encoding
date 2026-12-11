//! Tests for the names of the encodings.

use mac_encoding::Encoding;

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
    // Each encoding except Mac OS Keyboard has a name.
    for encoding in mac_encoding::ALL.iter().copied() {
        assert_eq!(
            encoding.charset_name().is_none(),
            encoding == Encoding::Keyboard,
            "{encoding}"
        );
    }
}
