use crate::theme;
use egui::{Color32, FontId, TextFormat};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TokenClass {
    Keyword,
    TypeKeyword,
    Builtin,
    String,
    Char,
    Number,
    Comment,
    Operator,
    Punctuation,
    Plain,
}

#[derive(Debug, Clone)]
pub struct Span {
    pub start: usize, // byte offset (inclusive)
    pub end: usize,   // byte offset (exclusive)
    pub class: TokenClass,
}

const KEYWORDS: &[&str] = &[
    "algorithme",
    "debut",
    "fin",
    "constante",
    "constantes",
    "variables",
    "variable",
    "type",
    "types",
    "enregistrement",
    "si",
    "alors",
    "sinon",
    "finsi",
    "pour",
    "de",
    "a",
    "faire",
    "finpour",
    "tantque",
    "fintantque",
    "repeter",
    "jusqua",
    "selon",
    "cas",
    "finselon",
    "fonction",
    "fonctions",
    "procedure",
    "procedures",
    "retourner",
    "ecrire",
    "lire",
    "et",
    "ou",
    "non",
    "mod",
    "div",
    "vrai",
    "faux",
    "var",
];

const TYPES: &[&str] = &["entier", "reel", "chaine", "booleen", "tableau"];

const BUILTINS: &[&str] = &[
    "longueur",
    "trouve",
    "majuscule",
    "minuscule",
    "valeur",
    "convch",
    "concatener",
    "souschaine",
    "abs",
    "racine",
    "carre",
    "arrondi",
    "ent",
    "tronc",
    "puissance",
    "aleatoire",
];

fn normalize(word: &str) -> String {
    word.to_lowercase()
        .replace(['à', 'â', 'ä'], "a")
        .replace(['é', 'è', 'ê', 'ë'], "e")
        .replace(['î', 'ï'], "i")
        .replace(['ô', 'ö'], "o")
        .replace(['ù', 'û', 'ü'], "u")
        .replace('ç', "c")
        .replace(['\'', '_'], "")
}

pub fn highlight(source: &str) -> Vec<Span> {
    let bytes = source.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        // Decode a whole char: casting a UTF-8 lead byte to `char` misclassifies it.
        let Some(ch) = source[i..].chars().next() else {
            break;
        };

        // Whitespace
        if ch.is_whitespace() {
            i += ch.len_utf8();
            continue;
        }

        // Line comment: `//`
        if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            spans.push(Span {
                start,
                end: i,
                class: TokenClass::Comment,
            });
            continue;
        }

        // Block comment: `/* ... */`
        if ch == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            spans.push(Span {
                start,
                end: i,
                class: TokenClass::Comment,
            });
            continue;
        }

        // Pascal comment: `{ ... }`
        if ch == '{' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != b'}' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            spans.push(Span {
                start,
                end: i,
                class: TokenClass::Comment,
            });
            continue;
        }

        // String: `"..."`
        if ch == '"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            spans.push(Span {
                start,
                end: i,
                class: TokenClass::String,
            });
            continue;
        }

        // Char: `'...'`
        if ch == '\'' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                } else if bytes[i] == b'\'' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            spans.push(Span {
                start,
                end: i,
                class: TokenClass::Char,
            });
            continue;
        }

        // Number: `123` or `3.14` or `3,14`
        if ch.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < bytes.len()
                && (bytes[i] == b'.' || bytes[i] == b',')
                && i + 1 < bytes.len()
                && bytes[i + 1].is_ascii_digit()
            {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            spans.push(Span {
                start,
                end: i,
                class: TokenClass::Number,
            });
            continue;
        }

        // Identifier or keyword
        if ch.is_alphabetic() || ch == '_' {
            let start = i;
            // Consume chars, allowing apostrophes and accented letters
            while i < bytes.len() {
                let c = source[i..].chars().next().unwrap();
                if c.is_alphanumeric() || c == '_' || c == '\'' {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            let word = &source[start..i];
            let norm = normalize(word);
            let class = if KEYWORDS.contains(&norm.as_str()) {
                TokenClass::Keyword
            } else if TYPES.contains(&norm.as_str()) {
                TokenClass::TypeKeyword
            } else if BUILTINS.contains(&norm.as_str()) {
                TokenClass::Builtin
            } else {
                TokenClass::Plain
            };
            spans.push(Span {
                start,
                end: i,
                class,
            });
            continue;
        }

        // Operator / punctuation
        let (mut len, class) = operator_len(bytes, i);
        if !ch.is_ascii() {
            len = ch.len_utf8();
        }
        spans.push(Span {
            start: i,
            end: i + len,
            class,
        });
        i += len;
    }

    spans
}

fn operator_len(bytes: &[u8], i: usize) -> (usize, TokenClass) {
    // Two-char operators first
    if i + 1 < bytes.len() {
        let two = &bytes[i..i + 2];
        match two {
            b"<-" | b"<=" | b">=" | b"<>" | b".." => {
                return (2, TokenClass::Operator);
            }
            _ => {}
        }
        // Multi-byte UTF-8 arrow `←` (U+2190, 3 bytes: e2 86 90)
        if i + 2 < bytes.len() && bytes[i] == 0xe2 && bytes[i + 1] == 0x86 && bytes[i + 2] == 0x90 {
            return (3, TokenClass::Operator);
        }
    }

    let ch = bytes[i];
    let class = match ch {
        b'+' | b'-' | b'*' | b'/' | b'=' | b'<' | b'>' => TokenClass::Operator,
        b'(' | b')' | b'[' | b']' | b',' | b':' | b';' | b'.' => TokenClass::Punctuation,
        _ => TokenClass::Plain,
    };
    (1, class)
}

fn color_for(class: TokenClass) -> Color32 {
    match class {
        TokenClass::Keyword => theme::SYN_KEYWORD,
        TokenClass::TypeKeyword => theme::SYN_TYPE,
        TokenClass::Builtin => theme::SYN_BUILTIN,
        TokenClass::String => theme::SYN_STRING,
        TokenClass::Char => theme::SYN_STRING,
        TokenClass::Number => theme::SYN_NUMBER,
        TokenClass::Comment => theme::SYN_COMMENT,
        TokenClass::Operator => theme::SYN_OPERATOR,
        TokenClass::Punctuation => theme::SYN_PUNCT,
        TokenClass::Plain => theme::SYN_PLAIN,
    }
}

/// Build an egui LayoutJob from the source and its highlighted spans.
pub fn layout_job(
    ui: &egui::Ui,
    source: &str,
    font: FontId,
    wrap_width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width;

    let spans = highlight(source);
    let mut cursor = 0;

    for span in &spans {
        if span.start > cursor {
            job.append(
                &source[cursor..span.start],
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: color_for(TokenClass::Plain),
                    ..Default::default()
                },
            );
        }
        let end = span.end.min(source.len());
        if span.start < end {
            job.append(
                &source[span.start..end],
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: color_for(span.class),
                    ..Default::default()
                },
            );
        }
        cursor = end.max(cursor);
    }

    if cursor < source.len() {
        job.append(
            &source[cursor..],
            0.0,
            TextFormat {
                font_id: font,
                color: color_for(TokenClass::Plain),
                ..Default::default()
            },
        );
    }

    let _ = ui;
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_ascii_symbols_terminate_on_char_boundaries() {
        let src = "x ← 1 € — « é » \u{a0}Réel";
        for s in highlight(src) {
            assert!(s.end > s.start);
            assert!(src.is_char_boundary(s.start) && src.is_char_boundary(s.end));
        }
    }

    fn classes(src: &str) -> Vec<(&str, TokenClass)> {
        highlight(src)
            .iter()
            .map(|s| (&src[s.start..s.end], s.class))
            .collect()
    }

    #[test]
    fn classifies_keywords_types_and_builtins_ignoring_case_and_accents() {
        let got = classes("ALGORITHME Réel racine DÉBUT");
        assert_eq!(got[0].1, TokenClass::Keyword);
        assert_eq!(got[1].1, TokenClass::TypeKeyword); // "Réel" -> reel
        assert_eq!(got[2].1, TokenClass::Builtin);
        assert_eq!(got[3].1, TokenClass::Keyword); // "DÉBUT" -> debut
    }

    #[test]
    fn strings_comments_and_numbers() {
        let got = classes("x <- 3,14 // fin\n\"a \\\" b\" { note } /* c */");
        let kinds: Vec<_> = got.iter().map(|g| g.1).collect();
        assert!(kinds.contains(&TokenClass::Number));
        assert_eq!(
            kinds.iter().filter(|k| **k == TokenClass::Comment).count(),
            3
        );
        let string = got.iter().find(|g| g.1 == TokenClass::String).unwrap();
        assert_eq!(string.0, "\"a \\\" b\""); // the escaped quote does not end it
        assert_eq!(
            got.iter().find(|g| g.1 == TokenClass::Number).unwrap().0,
            "3,14"
        );
    }

    #[test]
    fn unterminated_constructs_do_not_panic_and_stay_in_bounds() {
        for src in ["\"abc", "'a", "/* x", "{ x", "3,", "<", "←", "x ←"] {
            for s in highlight(src) {
                assert!(s.start < s.end && s.end <= src.len(), "{src:?} -> {s:?}");
            }
        }
    }

    #[test]
    fn spans_are_ordered_non_overlapping_and_on_char_boundaries() {
        // Deterministic pseudo-random strings built from awkward characters.
        let alphabet: Vec<char> = "aZé_ '\"{}/*<-=>.,0 9\n←€—日😀(".chars().collect();
        let mut seed = 0x2545_f491_u32;
        for _ in 0..500 {
            let mut src = String::new();
            for _ in 0..(seed % 40) {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                src.push(alphabet[(seed >> 16) as usize % alphabet.len()]);
            }
            let mut last_end = 0;
            for s in highlight(&src) {
                assert!(
                    s.start >= last_end && s.end > s.start && s.end <= src.len(),
                    "{src:?}"
                );
                assert!(
                    src.is_char_boundary(s.start) && src.is_char_boundary(s.end),
                    "{src:?}"
                );
                last_end = s.end;
            }
        }
    }
}
