//! Decodes real text from the installers of System 7 and Mac OS 8.
//!
//! The Mac OS Anthology (1999) is a set of DVD-ROMs from Apple. Discs 1 to 3
//! contain the installers of System 7.0 to Mac OS 8.1 in more than 30
//! languages. `scripts/extract-anthology.py` takes samples of text from them
//! into `data/anthology/`: documents, file names, and string resources. The
//! repository does not contain the discs or the samples. Without the
//! directory `data/anthology/`, these tests write a notice and stop. They do
//! not fail.
//!
//! The name of each language folder starts with Apple's code for the
//! language, for example `J-Kanji` or `HB-Hebrew`. The code gives the script
//! and the region of the system. A document can have runs of text in
//! different scripts. Its `styl` resource gives the font of each run, and
//! [`script_of_font`] gives the script of the font. The tests decode each run
//! with the encoding of its script, as the Mac did. Each release on discs 1
//! to 3 is older than Mac OS 8.5. [`Encoding::for_system`] thus gives the old
//! variant of each encoding that has one, for example
//! [`Encoding::RomanCurrencySign`].

use mac_encoding::{script_of_font, Encoding};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The system script and system region of each language folder, from the
/// code at the start of its name. The region codes are the `ver` constants
/// in `Script.h`, for example `verTurkey` (24).
const SYSTEMS: &[(&str, i16, i16)] = &[
    // The Greek release 7.0.1.1 has no language code in its name.
    ("7.0.1.1", 6, 20),
    ("AB", 4, 16),  // Arabic
    ("B", 0, 2),    // British
    ("BF", 0, 6),   // Belgian French
    ("BG", 7, 72),  // Bulgarian
    ("BR", 0, 71),  // Brazilian Portuguese
    ("C", 0, 11),   // Canadian French
    ("CA", 0, 73),  // Catalan
    ("CH", 25, 52), // Simplified Chinese
    ("CR", 0, 68),  // Croatian
    ("CZ", 29, 56), // Czech
    ("D", 0, 3),    // German
    ("DK", 0, 9),   // Danish
    ("E", 0, 8),    // Spanish
    ("F", 0, 1),    // French
    ("GR", 6, 20),  // Greek
    ("H", 0, 12),   // Norwegian
    ("HB", 5, 13),  // Hebrew
    ("IS", 0, 21),  // Icelandic
    ("J", 1, 14),   // Japanese
    ("K", 0, 17),   // Finnish
    ("KH", 3, 51),  // Korean
    ("MG", 29, 43), // Hungarian
    ("N", 0, 5),    // Dutch
    ("Norwegian", 0, 12),
    ("PL", 29, 42), // Polish
    ("PO", 0, 10),  // Portuguese
    ("RO", 0, 39),  // Romanian
    ("RS", 7, 49),  // Russian
    ("S", 0, 7),    // Swedish
    ("SD", 0, 19),  // Swiss German
    ("SF", 0, 18),  // Swiss French
    ("T", 0, 4),    // Italian
    ("TA", 2, 53),  // Traditional Chinese
    ("TH", 21, 54), // Thai
    ("TU", 0, 24),  // Turkish
    ("UA", 7, 62),  // Ukrainian
    ("US", 0, 0),   // US English
    ("Z", 0, 37),   // International English
    ("ZM", 0, 37),  // International English, multilingual
];

fn root() -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/anthology");
    if dir.is_dir() {
        Some(dir)
    } else {
        eprintln!(
            "note: the directory data/anthology/ does not exist. Thus these tests \
             examine no samples. Refer to scripts/extract-anthology.py."
        );
        None
    }
}

/// Gives the system script and region of a language folder.
fn system(language: &str) -> (i16, i16) {
    let code = language.split('-').next().unwrap_or(language).trim();
    SYSTEMS
        .iter()
        .find(|(c, _, _)| *c == code)
        .map(|&(_, script, region)| (script, region))
        .unwrap_or_else(|| panic!("add the language folder {language:?} to SYSTEMS"))
}

/// Gives the version of a release from the name of its folder, for example
/// `(7, 5, 3)` for `7.5.3` or `(8, 1, 0)` for `Mac OS 8.1`.
fn release_version(release: &str) -> (u8, u8, u8) {
    let version = release
        .trim_start_matches("Mac OS ")
        .split(' ')
        .next()
        .unwrap();
    let mut parts = version.split('.').map(|p| {
        p.parse::<u8>().unwrap_or_else(|_| {
            panic!("the release folder {release:?} does not start with a version")
        })
    });
    let major = parts.next().unwrap();
    (major, parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

/// Tells you if a script is one of the CJK scripts, and the feature `cjk` is
/// off. The tests then skip its samples.
fn cjk_missing(script: i16) -> bool {
    cfg!(not(feature = "cjk")) && matches!(script, 1 | 2 | 3 | 25)
}

/// Gives the encoding that a release used for a script.
fn encoding(script: i16, region: i16, version: (u8, u8, u8)) -> Option<Encoding> {
    Encoding::from_script(script, region).map(|e| e.for_system(version, region))
}

/// One sample of text: its bytes, its encoding, and where it is.
struct Sample {
    bytes: Vec<u8>,
    encoding: Encoding,
    place: String,
}

/// The kind of a sample.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    Document,
    Name,
    String,
}

fn pascal_strings(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut rest = bytes;
    while let Some((&len, tail)) = rest.split_first() {
        let len = usize::from(len).min(tail.len());
        out.push(tail[..len].to_vec());
        rest = &tail[len..];
    }
    out
}

/// Reads all the samples. Each run of a document is a separate sample.
fn samples(root: &Path) -> BTreeMap<Kind, Vec<Sample>> {
    let mut out: BTreeMap<Kind, Vec<Sample>> = BTreeMap::new();
    for release in sorted_dirs(root) {
        let release_name = name(&release);
        let version = release_version(&release_name);
        for language in sorted_dirs(&release) {
            let language_name = name(&language);
            let (script, region) = system(&language_name);
            if cjk_missing(script) {
                continue;
            }
            let system_encoding = encoding(script, region, version)
                .unwrap_or_else(|| panic!("no encoding for {language_name:?}"));
            let mut folders = Vec::new();
            sample_folders(&language, &mut folders);
            for folder in folders {
                let place = folder.strip_prefix(root).unwrap().display().to_string();
                for (file, kind) in [("names.bin", Kind::Name), ("strings.bin", Kind::String)] {
                    if let Ok(bytes) = std::fs::read(folder.join(file)) {
                        for s in pascal_strings(&bytes) {
                            out.entry(kind).or_default().push(Sample {
                                bytes: s,
                                encoding: system_encoding,
                                place: format!("{place}/{file}"),
                            });
                        }
                    }
                }
                for doc in sorted_files(&folder, "data") {
                    let bytes = std::fs::read(&doc).unwrap();
                    let runs = std::fs::read_to_string(doc.with_extension("runs")).unwrap();
                    let mut starts: Vec<(usize, i16)> = runs
                        .lines()
                        .map(|l| {
                            let (s, f) = l.split_once(' ').unwrap();
                            (s.parse().unwrap(), f.parse().unwrap())
                        })
                        .collect();
                    if starts.is_empty() {
                        starts.push((0, 0));
                    }
                    // A style run can start in the middle of a two-byte
                    // character, if only the size or the face changes. Thus
                    // the test joins the style runs that have the same
                    // encoding into one script run, and decodes that.
                    // The encoding is `None` for a CJK run if the feature
                    // `cjk` is off. The test then skips the run.
                    let mut script_runs: Vec<(usize, Option<Encoding>, i16)> = Vec::new();
                    for &(start, font) in &starts {
                        // Fonts 0 and 1 are the system font and the
                        // application font. A font ID with no script, for
                        // example -1, is not a real font. The Font Manager
                        // then uses the application font. Thus these fonts
                        // get the script of the system.
                        let run_script = match font {
                            0 | 1 => Some(script),
                            _ => script_of_font(font).or(Some(script)),
                        };
                        let enc = match run_script {
                            Some(s) if cjk_missing(s) => None,
                            _ => Some(
                                run_script
                                    .and_then(|s| encoding(s, region, version))
                                    .unwrap_or_else(|| {
                                        panic!("no encoding for font {font} in {}", doc.display())
                                    }),
                            ),
                        };
                        if script_runs.last().map(|r| r.1) != Some(enc) {
                            script_runs.push((start, enc, font));
                        }
                    }
                    for (k, &(start, enc, font)) in script_runs.iter().enumerate() {
                        let Some(enc) = enc else { continue };
                        let end = script_runs
                            .get(k + 1)
                            .map_or(bytes.len(), |r| r.0)
                            .min(bytes.len());
                        if start >= end {
                            continue;
                        }
                        out.entry(Kind::Document).or_default().push(Sample {
                            bytes: bytes[start..end].to_vec(),
                            encoding: enc,
                            place: format!(
                                "{}, bytes {start} to {end}, font {font}",
                                doc.strip_prefix(root).unwrap().display()
                            ),
                        });
                    }
                }
            }
        }
    }
    out
}

fn name(p: &Path) -> String {
    p.file_name().unwrap().to_string_lossy().into_owned()
}

fn sorted_dirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    v.sort();
    v
}

fn sorted_files(p: &Path, extension: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == extension))
        .collect();
    v.sort();
    v
}

/// Finds each folder below `p` that has samples.
fn sample_folders(p: &Path, out: &mut Vec<PathBuf>) {
    let has = |f: &str| p.join(f).exists();
    if has("names.bin") || has("strings.bin") || !sorted_files(p, "data").is_empty() {
        out.push(p.to_path_buf());
    }
    for d in sorted_dirs(p) {
        sample_folders(&d, out);
    }
}

/// Tells you if a sample decodes to text that encodes again to the same
/// bytes. For an encoding with directions, the test compares the text
/// again, because two bytes can have the same character.
fn round_trips(s: &Sample, text: &str) -> bool {
    match s.encoding.encode(text) {
        Ok(bytes) if s.encoding.is_directional() => s.encoding.decode(&bytes) == text,
        Ok(bytes) => bytes == s.bytes,
        Err(_) => false,
    }
}

/// Writes a count of the samples of each kind and encoding.
fn report(all: &BTreeMap<Kind, Vec<Sample>>) {
    for (kind, list) in all {
        let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for s in list {
            let c = counts.entry(format!("{:?}", s.encoding)).or_default();
            c.0 += 1;
            c.1 += usize::from(s.encoding.decode(&s.bytes).contains('\u{FFFD}'));
        }
        eprintln!("{kind:?}: {} samples", list.len());
        for (enc, (n, bad)) in counts {
            eprintln!("  {enc:<24} {n:>7} samples, {bad:>5} with U+FFFD");
        }
    }
}

#[test]
fn each_sample_that_decodes_encodes_again() {
    let Some(root) = root() else { return };
    let all = samples(&root);
    report(&all);
    let mut failures = Vec::new();
    for (kind, list) in &all {
        for s in list {
            let text = s.encoding.decode(&s.bytes);
            if !text.contains('\u{FFFD}') && !round_trips(s, &text) {
                failures.push(format!("{kind:?} {:?} {}: {text:?}", s.encoding, s.place));
            }
        }
    }
    for f in failures.iter().take(20) {
        eprintln!("{f}");
    }
    assert!(
        failures.is_empty(),
        "{} samples do not round-trip",
        failures.len()
    );
}

/// Apple's Text Encoding Converter, a part of CoreServices on macOS.
#[cfg(target_os = "macos")]
mod tec {
    use std::ffi::c_void;

    #[link(name = "CoreServices", kind = "framework")]
    extern "C" {
        fn TECCreateConverter(conv: *mut *mut c_void, from: u32, to: u32) -> i32;
        fn TECConvertText(
            conv: *mut c_void,
            input: *const u8,
            input_len: usize,
            input_read: *mut usize,
            output: *mut u8,
            output_len: usize,
            output_len_used: *mut usize,
        ) -> i32;
        fn TECFlushText(
            conv: *mut c_void,
            output: *mut u8,
            output_len: usize,
            output_len_used: *mut usize,
        ) -> i32;
        fn TECClearConverterContextInfo(conv: *mut c_void) -> i32;
        fn TECDisposeConverter(conv: *mut c_void) -> i32;
    }

    /// The `TextEncoding` of UTF-8: `kTextEncodingUnicodeDefault` with
    /// `kUnicodeUTF8Format` in bits 26 to 31.
    const UTF8: u32 = 0x100 | (2 << 26);

    pub struct Converter(*mut c_void);

    impl Converter {
        pub fn new(text_encoding: u32) -> Option<Self> {
            let mut conv = std::ptr::null_mut();
            // SAFETY: the function writes a converter to `conv`, or gives
            // an error.
            let status = unsafe { TECCreateConverter(&mut conv, text_encoding, UTF8) };
            (status == 0).then_some(Converter(conv))
        }

        /// Decodes `bytes`. The result is `None` if the converter gives an
        /// error, for example for a byte with no mapping.
        pub fn decode(&mut self, bytes: &[u8]) -> Option<String> {
            let mut out = vec![0u8; bytes.len() * 8 + 64];
            let (mut read, mut used, mut more) = (0, 0, 0);
            // SAFETY: each pointer and length agrees with its buffer.
            unsafe {
                TECClearConverterContextInfo(self.0);
                let status = TECConvertText(
                    self.0,
                    bytes.as_ptr(),
                    bytes.len(),
                    &mut read,
                    out.as_mut_ptr(),
                    out.len(),
                    &mut used,
                );
                if status != 0 || read != bytes.len() {
                    return None;
                }
                let status = TECFlushText(
                    self.0,
                    out[used..].as_mut_ptr(),
                    out.len() - used,
                    &mut more,
                );
                if status != 0 {
                    return None;
                }
            }
            out.truncate(used + more);
            String::from_utf8(out).ok()
        }
    }

    impl Drop for Converter {
        fn drop(&mut self) {
            // SAFETY: `self.0` is a converter from `TECCreateConverter`.
            unsafe {
                TECDisposeConverter(self.0);
            }
        }
    }
}

/// The codes that this crate and the converter decode differently. In each
/// case, this crate follows Apple's mapping file.
#[cfg(target_os = "macos")]
const KNOWN_DIFFERENCES: &[(Encoding, &[u8], &str)] = &[
    // The notes in GREEK.TXT say that before Mac OS 9.2.2, 0xFF had no
    // character. The converter gives U+F8A0, a private use character.
    (Encoding::GreekNoEuroSign, &[0xFF], "\u{F8A0}"),
    // HEBREW.TXT maps 0xDE to QAMATS with U+F87F after it. The converter gives
    // U+05C7 HEBREW POINT QAMATS QATAN.
    (Encoding::Hebrew, &[0xDE], "\u{05C7}"),
    // KOREAN.TXT maps 0xA74C to U+F84E, a private use character for a
    // quadrilateral with a shorter right side. The converter gives U+23E2
    // WHITE TRAPEZIUM.
    #[cfg(feature = "cjk")]
    (Encoding::Korean, &[0xA7, 0x4C], "\u{23E2}"),
];

#[cfg(target_os = "macos")]
#[test]
fn the_samples_agree_with_the_text_encoding_converter() {
    let Some(root) = root() else { return };
    let all = samples(&root);
    let mut converters: BTreeMap<u32, tec::Converter> = BTreeMap::new();
    // (encoding, code, crate / converter) to (count, first place).
    let mut differences: BTreeMap<(String, String, String), (usize, String)> = BTreeMap::new();
    let mut note = |s: &Sample, code: String, ours: &str, theirs: Option<&str>| {
        let results = format!(
            "{} / {}",
            points(ours),
            theirs.map_or("error".into(), points)
        );
        let e = differences
            .entry((format!("{:?}", s.encoding), code, results))
            .or_insert((0, s.place.clone()));
        e.0 += 1;
    };
    let mut codes = 0;
    for list in all.values() {
        for s in list {
            let te = s.encoding.text_encoding();
            let conv = converters
                .entry(te)
                .or_insert_with(|| tec::Converter::new(te).expect("a converter"));
            // For a byte with a direction in Arabic, Farsi, and Hebrew, the
            // converter writes the character between direction overrides
            // (U+202D or U+202E, then U+202C). Apple's mapping files give the
            // direction only as a hint, and this crate does not write it.
            let mut convert = |bytes: &[u8]| {
                conv.decode(bytes)
                    .map(|t| t.replace(['\u{202C}', '\u{202D}', '\u{202E}'], ""))
            };
            for code in s.encoding.codes(&s.bytes) {
                codes += 1;
                let (ours, theirs) = (s.encoding.decode(code), convert(code));
                let agree = if ours.contains('\u{FFFD}') {
                    // The two decoders reject the code. The text of the error
                    // can differ, for example in which byte after a lead byte
                    // starts the next code.
                    theirs.as_deref().map_or(true, |t| t.contains('\u{FFFD}'))
                } else {
                    theirs.as_deref() == Some(ours.as_str())
                };
                let known = KNOWN_DIFFERENCES.iter().any(|(e, c, t)| {
                    *e == s.encoding && *c == code && theirs.as_deref() == Some(*t)
                });
                if !agree && !known {
                    note(s, format!("{code:02X?}"), &ours, theirs.as_deref());
                }
            }
            // A sample with no error also agrees as a whole. This finds a
            // difference that comes from the context of a code.
            let ours = s.encoding.decode(&s.bytes);
            let known = KNOWN_DIFFERENCES
                .iter()
                .any(|(e, c, _)| *e == s.encoding && s.bytes.windows(c.len()).any(|w| w == *c));
            if !ours.contains('\u{FFFD}') && !known {
                let theirs = convert(&s.bytes);
                if theirs.as_deref() != Some(ours.as_str()) {
                    note(s, "context".into(), &ours, theirs.as_deref());
                }
            }
        }
    }
    eprintln!("{codes} codes, {} kinds of difference", differences.len());
    for ((enc, code, results), (n, place)) in differences.iter().take(40) {
        eprintln!("{enc:<20} {code:<12} {n:>6}x crate / converter: {results} in {place}");
    }
    assert!(differences.is_empty());
}

/// Writes text as a list of code points, for the report.
#[cfg(target_os = "macos")]
fn points(text: &str) -> String {
    let v: Vec<String> = text
        .chars()
        .map(|c| format!("{:04X}", u32::from(c)))
        .collect();
    v.join(" ")
}
