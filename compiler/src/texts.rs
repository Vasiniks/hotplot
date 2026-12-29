//! Names inside of texts: `${name}` in labels and in json, `$name` and `$[name]` in notes.
use crate::syntax::name_in_braces;

/// a text with every `${name}` replaced; None: it stays. with_index: also `${n_ame}`
pub fn in_braces(text: &str, with_index: bool, f: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let new: Result<String, std::convert::Infallible> = try_in_braces(text, with_index, &mut |n| Ok(f(n)));
    match new {
        Ok(new) => new,
    }
}

/// `${` and `$\\{` in a formula of Desmos, where `${name}` is a name: one backslash more, and (`from_braces`) one less
pub fn to_braces(text: &str) -> String {
    between_braces(text, |slashes| format!("$\\{slashes}{{"))
}

pub fn from_braces(text: &str) -> String {
    between_braces(text, |slashes| format!("${}{{", slashes.strip_prefix('\\').unwrap_or(slashes)))
}

fn between_braces(text: &str, f: impl Fn(&str) -> String) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('$') {
        out += &rest[..at];
        rest = &rest[at + 1..];
        let after = rest.trim_start_matches('\\');
        if let Some(end) = after.strip_prefix('{') {
            out += &f(&rest[..rest.len() - after.len()]);
            rest = end;
        } else {
            out.push('$');
        }
    }
    out + rest
}

/// `in_braces` with an f that can fail
pub fn try_in_braces<E>(text: &str, with_index: bool, f: &mut dyn FnMut(&str) -> Result<Option<String>, E>) -> Result<String, E> {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find("${") {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (size, new) = match name_in_braces(rest).filter(|(_, name)| with_index || !name.contains('_')) {
            Some((size, name)) => (size, f(name)?),
            None => (2, None),
        };
        out.push_str(new.as_deref().unwrap_or(&rest[..size]));
        rest = &rest[size..];
    }
    Ok(out + rest)
}

/// a note with every `$name` and `$[name]` replaced by f(all of it, the name); None: it stays
pub fn in_note(text: &str, f: &mut dyn FnMut(&str, &str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let inside = rest[1..].strip_prefix('[').unwrap_or(&rest[1..]);
        let brackets = inside.len() < rest.len() - 1;
        let name = &inside[..inside.bytes().take_while(u8::is_ascii_alphanumeric).count()];
        let whole = name.len() + if brackets { 3 } else { 1 };
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) || brackets && !inside[name.len()..].starts_with(']') {
            out.push('$');
            rest = &rest[1..];
            continue;
        }
        out.push_str(&f(&rest[..whole], name).unwrap_or_else(|| rest[..whole].into()));
        rest = &rest[whole..];
    }
    out + rest
}
