//! Greek letters and the signs of LaTeX: \phi is φ, \le is <=, \sin is sin.
//!
//! A Greek letter can start a name or be one, like any other letter. Desmos itself only reads \phi, so the graph has that.
//! π, τ, θ and ∞ alone are what they are in Desmos: pi, tau, theta, infinity.
use serde_json::Value;

#[rustfmt::skip]
pub const GREEK: [(&str, char); 40] = [
    ("alpha", 'α'), ("beta", 'β'), ("gamma", 'γ'), ("delta", 'δ'), ("epsilon", 'ε'), ("varepsilon", 'ϵ'), ("zeta", 'ζ'), ("eta", 'η'), ("theta", 'θ'),
    ("vartheta", 'ϑ'), ("iota", 'ι'), ("kappa", 'κ'), ("lambda", 'λ'), ("mu", 'μ'), ("nu", 'ν'), ("xi", 'ξ'), ("pi", 'π'), ("varpi", 'ϖ'), ("rho", 'ρ'),
    ("varrho", 'ϱ'), ("sigma", 'σ'), ("varsigma", 'ς'), ("tau", 'τ'), ("upsilon", 'υ'), ("phi", 'φ'), ("varphi", 'ϕ'), ("chi", 'χ'), ("psi", 'ψ'),
    ("omega", 'ω'), ("Gamma", 'Γ'), ("Delta", 'Δ'), ("Theta", 'Θ'), ("Lambda", 'Λ'), ("Xi", 'Ξ'), ("Pi", 'Π'), ("Sigma", 'Σ'), ("Upsilon", 'Υ'),
    ("Phi", 'Φ'), ("Psi", 'Ψ'), ("Omega", 'Ω'),
];
#[rustfmt::skip]
pub const SIGNS: [(&str, &str); 12] = [("cdot", "*"), ("times", "*"), ("div", "/"), ("le", "<="), ("leq", "<="), ("ge", ">="), ("geq", ">="),
    ("ne", "!="), ("neq", "!="), ("to", "->"), ("rightarrow", "->"), ("infty", "infinity")];
/// signs that can be typed as they are
#[rustfmt::skip]
pub const TYPED: [(char, &str); 9] = [('≤', "<="), ('≥', ">="), ('≠', "!="), ('→', "->"), ('·', "*"), ('×', "*"), ('÷', "/"), ('−', "-"), ('∞', "infinity")];
/// what a letter by itself is in Desmos
pub const ALONE: [(&str, &str); 4] = [("π", "pi"), ("τ", "tau"), ("θ", "theta"), ("∞", "infinity")];
const WORDS_OF_DESMOS: [&str; 3] = ["pi", "tau", "theta"];
const NOT_FORMULA: [&str; 9] = ["text", "title", "name", "label", "id", "folderId", "color", "image_url", "type"];

/// \token{12}, an object of a construction (Desmos Geometry), is ȶ_{12} between reading and writing
pub const OBJECT: char = 'ȶ';

/// what a name can start with, for the [ ] of a regular expression
pub fn letters() -> String {
    "A-Za-z".chars().chain(GREEK.iter().map(|(_, letter)| *letter)).collect()
}

/// can a name start with it?
pub fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || !c.is_ascii() && GREEK.iter().any(|&(_, g)| g == c)
}

/// can a name of a graph start with it?
pub fn is_in_graph(c: char) -> bool {
    is_letter(c) || c == OBJECT
}

fn swapped(latex: &str, from: &str, to: &str) -> String {
    let (mut out, mut rest) = (String::with_capacity(latex.len()), latex);
    while let Some(at) = rest.find(from) {
        let after = &rest[at + from.len()..];
        let size = after.bytes().take_while(u8::is_ascii_digit).count();
        out.push_str(&rest[..at]);
        if size > 0 && after[size..].starts_with('}') {
            out.push_str(to);
            out.push_str(&after[..=size]);
            rest = &after[size + 1..];
        } else {
            out.push_str(from);
            rest = after;
        }
    }
    out + rest
}

/// \token{12} -> ȶ_{12}
pub fn read_objects(latex: &str) -> String {
    swapped(latex, "\\token{", "ȶ_{")
}

/// ȶ_{12} -> \token{12}
pub fn write_objects(latex: &str) -> String {
    swapped(latex, "ȶ_{", "\\token{")
}

/// \phi_{max} -> φ_{max}, in a formula of Desmos
pub fn read_greek(latex: &str) -> String {
    let latex = &*if latex.contains("\\token") { std::borrow::Cow::Owned(read_objects(latex)) } else { std::borrow::Cow::Borrowed(latex) };
    let (mut out, mut rest) = (String::with_capacity(latex.len()), latex);
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let size = 1 + rest[1..].bytes().take_while(u8::is_ascii_alphabetic).count();
        let after = rest[size..].trim_start_matches(crate::python::is_space);
        let letter = GREEK.iter().find(|(word, _)| *word == &rest[1..size]);
        match letter {
            Some((word, letter)) if after.starts_with('_') || !WORDS_OF_DESMOS.contains(word) => {
                out.push(*letter);
                rest = after;
            }
            _ => {
                out.push_str(&rest[..size]);
                rest = &rest[size..];
            }
        }
    }
    out + rest
}

/// φ_{max} -> \phi_{max}
pub fn write_greek(latex: &str) -> String {
    let latex = &*if latex.contains(OBJECT) { std::borrow::Cow::Owned(write_objects(latex)) } else { std::borrow::Cow::Borrowed(latex) };
    let (mut out, mut letters) = (String::with_capacity(latex.len()), latex.chars().peekable());
    while let Some(c) = letters.next() {
        match GREEK.iter().find(|&&(_, g)| g == c) {
            Some((word, _)) if !c.is_ascii() => {
                out.push('\\');
                out.push_str(word);
                if letters.peek().is_some_and(char::is_ascii_alphabetic) {
                    out.push(' ');
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// does a text at this place of a graph hold a formula?
pub fn is_formula(key: &str) -> bool {
    !NOT_FORMULA.contains(&key)
}

/// a graph with every formula in Desmos's own letters; texts stay. key: where in the graph this stands
pub fn for_desmos(x: Value, key: &str) -> Value {
    match x {
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| {
            let v = for_desmos(v, &k);
            (k, v)
        }).collect()),
        Value::Array(xs) => Value::Array(xs.into_iter().map(|v| for_desmos(v, key)).collect()),
        Value::String(s) if !s.is_ascii() && !NOT_FORMULA.contains(&key) => Value::String(write_greek(&s)),
        x => x,
    }
}
