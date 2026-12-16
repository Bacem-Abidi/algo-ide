//! ariadne error reports, rendered to a string (with ANSI colours) instead of
//! being printed to stderr like the interpreter's own CLI does. The layout is
//! the same as `atsharp::diagnostics`.

use ariadne::{Color, Config, IndexType, Label, Report, ReportKind, Source};
use atsharp::checker::SemanticError;
use atsharp::diagnostics::offset_of;
use atsharp::error::{LexError, ParseError};
use atsharp::interpreter::RuntimeError;

/// Extend the span to the whole identifier starting at `offset`.
fn identifier_span(source: &str, offset: usize) -> std::ops::Range<usize> {
    let mut end = offset;
    while end < source.len() {
        let ch = source[end..].chars().next().unwrap_or('\0');
        if ch.is_alphanumeric() || ch == '_' || ch == '\'' {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    if end == offset {
        offset..offset.saturating_add(1)
    } else {
        offset..end
    }
}

fn report(
    source: &str,
    filename: &str,
    code: &str,
    message: &str,
    label: &str,
    (line, column): (usize, usize),
) -> String {
    let offset = offset_of(source, line, column).unwrap_or(0);
    let span = identifier_span(source, offset);

    let mut out = Vec::new();
    let _ = Report::build(ReportKind::Error, (filename, span.clone()))
        .with_config(
            Config::default()
                .with_index_type(IndexType::Byte)
                .with_color(true),
        )
        .with_code(code)
        .with_message(message)
        .with_label(
            Label::new((filename, span))
                .with_message(label)
                .with_color(Color::Red),
        )
        .with_note(format!("à la ligne {}, colonne {}", line, column))
        .finish()
        .write((filename, Source::from(source)), &mut out);
    String::from_utf8_lossy(&out).into_owned()
}

pub fn lex_errors(source: &str, filename: &str, errors: &[LexError]) -> String {
    errors
        .iter()
        .map(|err| {
            let (line, col, msg) = match err {
                LexError::UnexpectedChar(c, l, col) => {
                    (*l, *col, format!("caractère inattendu `{c}`"))
                }
                LexError::UnterminatedString(l, col) => {
                    (*l, *col, "chaîne non terminée".to_string())
                }
                LexError::InvalidNumber(s, l, col) => (*l, *col, format!("nombre invalide `{s}`")),
                LexError::UnterminatedComment(l, col) => {
                    (*l, *col, "commentaire non terminé".to_string())
                }
            };
            report(
                source,
                filename,
                "L001",
                &format!("erreur lexicale : {msg}"),
                "ici",
                (line, col),
            )
        })
        .collect()
}

pub fn parse_error(source: &str, filename: &str, err: &ParseError) -> String {
    report(
        source,
        filename,
        "P001",
        &format!("erreur syntaxique : {}", err.message),
        "ici",
        (err.line, err.column),
    )
}

pub fn semantic_errors(source: &str, filename: &str, errors: &[SemanticError]) -> String {
    let plural = if errors.len() > 1 { "s" } else { "" };
    let mut out = format!(
        "\x1b[31m✗ {} erreur{plural} sémantique{plural} détectée{plural}\x1b[0m\n\n",
        errors.len()
    );
    for err in errors {
        out.push_str(&report(
            source,
            filename,
            "S001",
            &err.message,
            &err.message,
            (err.line, err.column),
        ));
    }
    out
}

pub fn runtime_error(source: &str, filename: &str, err: &RuntimeError) -> String {
    report(
        source,
        filename,
        "R001",
        &format!("erreur d'exécution : {}", err.message),
        &err.message,
        (err.line, err.column),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_report_matches_cli_layout() {
        let src = "ALGORITHME T\nDEBUT\n    y <- 5\nFIN T\n";
        let err = SemanticError {
            message: "variable `y` non déclarée".into(),
            line: 3,
            column: 5,
        };
        let text = semantic_errors(src, "bad.algo", &[err]);
        for needle in [
            "1 erreur sémantique détectée",
            "S001",
            "bad.algo:3:5",
            "y <- 5",
            "à la ligne 3, colonne 5",
        ] {
            assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
        }
    }
}
