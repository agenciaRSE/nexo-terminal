//! Validation shared by every value that reaches the mailbox.
use crate::mail::{Error, Result, check};
use crate::win;

pub const MAX_TEXT: usize = 8192;

fn unsafe_char(c: char) -> bool {
    matches!(c, '\0'..='\x08' | '\x0b'..='\x1f' | '\x7f'..='\u{9f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}
fn valid(value: &str, size: usize, multiline: bool) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= size
        && !value.chars().any(|c| {
            unsafe_char(c) || (!multiline && matches!(c, '\t' | '\n' | '\u{2028}' | '\u{2029}'))
        })
}
fn bounded(value: &str, field: &str, size: usize, multiline: bool) -> Result<()> {
    check(
        valid(value, size, multiline),
        "INVALID",
        format!("Valor inválido para {field}. Máximo {size} caracteres sin controles."),
    )
}
pub fn string<'a>(value: &'a str, field: &str, size: usize) -> Result<&'a str> {
    bounded(value, field, size, false).map(|()| value)
}
pub fn body(value: &str) -> Result<String> {
    let value = value.replace("\r\n", "\n");
    bounded(&value, "mensaje", MAX_TEXT, true)?;
    public(&value)?;
    Ok(value)
}

fn token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}
pub fn is_token(value: &str) -> bool {
    value.len() == 34 && value.starts_with("p_") && value.bytes().all(token_char)
}
/// A private handle must never travel inside public text.
pub fn public(value: &str) -> Result<()> {
    let leaked = value
        .as_bytes()
        .windows(34)
        .any(|w| w.starts_with(b"p_") && w.iter().copied().all(token_char));
    check(
        !leaked,
        "INVALID",
        "No compartas identificadores privados de Puente. Usa el @id público.",
    )
}
pub fn is_address(value: &str) -> bool {
    value.len() == 15
        && value.starts_with('@')
        && value[1..]
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
pub fn label(value: &str, field: &str) -> Result<String> {
    let name = win::nfc(string(value, field, 63)?.trim());
    let ok = name.starts_with(word)
        && name.chars().count() <= 63
        && name
            .chars()
            .all(|c| word(c) || matches!(c, ' ' | '.' | '-'));
    check(
        ok,
        "INVALID",
        format!("{field} debe empezar por una letra, número o guion bajo."),
    )?;
    public(&name)?;
    Ok(name)
}
pub fn room(value: &str) -> Result<String> {
    let name = win::nfc(string(value, "sala", 80)?);
    let ok = name.starts_with(word)
        && name.chars().count() <= 80
        && name.chars().all(|c| word(c) || matches!(c, '.' | '-'));
    check(
        ok,
        "INVALID",
        "Usa letras, números, punto, guion o guion bajo para la sala.",
    )?;
    public(&name)?;
    Ok(format!("#{}", fold(&name)))
}
/// Case folding for the letters where it differs from plain lowercase in practice.
pub fn fold(value: &str) -> String {
    value.to_lowercase().replace('ß', "ss").replace('ς', "σ")
}

/// A project-relative path or an agreed label, with one spelling per resource.
pub fn resource(raw: &str) -> Result<String> {
    let value = string(raw, "recurso", 512)?.trim().replace('\\', "/");
    public(&value)?;
    let bytes = value.as_bytes();
    let drive = bytes.len() > 1 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let mut parts: Vec<&str> = vec![];
    let mut outside = value.starts_with('/') || drive;
    for part in value.split('/') {
        match part {
            "" | "." => {}
            ".." => outside |= parts.pop().is_none(),
            _ => parts.push(part),
        }
    }
    let first = parts.first().map_or(&[][..], |p| p.as_bytes());
    outside |= first.len() > 1 && first[0].is_ascii_alphabetic() && first[1] == b':';
    if outside || parts.is_empty() {
        return Err(Error::new(
            "INVALID",
            "Usa una ruta relativa al proyecto o una etiqueta.",
        ));
    }
    Ok(fold(&parts.join("/")))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resources_have_one_spelling_and_stay_inside_the_project() {
        for (raw, key) in [
            (r"Src\App.ts", "src/app.ts"),
            ("./src//a/../App.ts", "src/app.ts"),
            ("menú principal", "menú principal"),
        ] {
            assert_eq!(resource(raw).unwrap(), key);
        }
        for raw in [
            "..",
            "a/../..",
            "/etc",
            r"C:\x",
            ".",
            "",
            "a/../C:/x",
            "a\nb",
        ] {
            assert!(resource(raw).is_err(), "{raw}");
        }
    }
    #[test]
    fn private_handles_and_controls_are_rejected() {
        let handle = format!("p_{}", "a".repeat(32));
        assert!(is_token(&handle) && !is_token(&handle[1..]));
        assert!(body(&format!("usa {handle}.")).is_err());
        assert!(body("uno\r\ndos\ttres").is_ok_and(|t| t == "uno\ndos\ttres"));
        assert!(body("a\u{202e}b").is_err() && body("  ").is_err());
        assert!(body(&"ñ".repeat(MAX_TEXT)).is_ok() && body(&"ñ".repeat(MAX_TEXT + 1)).is_err());
        assert!(label("n\u{303}u api-2", "nombre").is_ok_and(|n| n == "ñu api-2"));
        assert!(label("-api", "nombre").is_err() && room("dos salas").is_err());
        assert!(is_address("@0123456789abcd") && !is_address("@0123456789abcg"));
    }
}
