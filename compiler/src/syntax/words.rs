//! The words of the language, and those of other languages with what to write instead.
use crate::fragile::is_fragile;

/// options that go from here to there: `parametricDomain: 0 to 2pi`
pub const RANGES: [&str; 7] = ["domain", "parametricDomain", "polarDomain", "parametricDomain3Du", "parametricDomain3Dv", "parametricDomain3Dr", "parametricDomain3Dphi"];

/// the functions of Desmos (sorted, as all of these)
#[rustfmt::skip]
pub const BUILTINS: [&str; 110] = [
    "abs", "angle", "arc", "arccos", "arccosh", "arccot", "arccsc", "arcsec", "arcsin", "arcsinh", "arctan", "arctanh", "area", "arg", "binomialdist",
    "boxplot", "cdf", "ceil", "center", "circle", "conj", "corr", "cos", "cosh", "cot", "coterminal", "coth", "count", "cov", "covp", "csc", "csch",
    "dilate", "directedangle", "distance", "dotplot", "end", "erf", "exp", "floor", "gcd", "histogram", "hsv", "imag", "intersection", "inversecdf",
    "join", "lab", "lcm", "length", "line", "ln", "log", "mad", "max", "mean", "median", "midpoint", "min", "mod", "nCr", "nPr", "normaldist",
    "okhsv", "oklab", "oklch", "pdf", "perimeter", "poissondist", "polygon", "quantile", "quartile", "radius", "random", "ray", "real", "reflect",
    "repeat", "rgb", "rotate", "round", "sec", "sech", "segment", "segments", "shuffle", "sign", "sin", "sinh", "sort", "spearman", "sqrt", "start",
    "stats", "stdev", "stdevp", "tan", "tanh", "tdist", "tone", "total", "translate", "triangle", "uniformdist", "unique", "unit", "var", "varp",
    "vector", "vertices",
];
/// functions of Desmos, too, but no reserved words: what a program itself calls so comes first (load.rs, given_back)
#[rustfmt::skip]
pub const YIELDS: [&str; 39] = [
    "anglebisector", "angles", "arccoth", "arccsch", "arcsech", "chisqdist", "chisqgof", "chisqtest", "columns", "conf", "derivative", "det",
    "directedangles", "discretedist", "dof", "estimate", "geodist", "glider", "lower", "nthroot", "null", "parallel", "perpendicular", "pleft", "pright",
    "rank", "rows", "rref", "score", "sphere", "stderr", "supplement", "trace", "transpose", "tscore", "ttest", "upper", "zproptest", "ztest",
];
/// values Desmos has a word for
#[rustfmt::skip]
pub const WORDS: [&str; 8] = [
    "dt", "height", "index", "infinity", "pi", "tau", "theta", "width",
];
#[rustfmt::skip]
pub const SYNTAX: [&str; 31] = [
    "action", "and", "draw", "else", "enum", "every", "fcn", "folder", "for", "if", "image", "in", "include", "json", "latex", "layers", "match",
    "no", "not", "or", "raw", "record", "sequence", "table", "test", "then", "to", "var", "when", "with", "yes",
];
/// may stand in front of a name
#[rustfmt::skip]
pub const TYPES: [&str; 14] = [
    "action", "color", "colors", "list", "matrix", "num", "number", "numbers", "part", "point", "points", "quote", "shape", "shapes",
];
/// types as they were called until 2026-12-28: read, and `tidy` writes the new ones
pub fn today(word: &str) -> Option<&'static str> {
    match word {
        "number" => Some("num"),
        "numbers" | "points" | "colors" | "shapes" => Some("list"),
        _ => None,
    }
}
/// what is read as well, but `check --strict` asks for what is written today
pub fn old_sign(sign: &str) -> Option<&'static str> {
    Some(match sign {
        "##" => "write quote \"text\", not ##",
        "\"" => "write quote in front of a text of its own",
        "\\n" => "break the line in the text itself, without \\n",
        "\\" => "leave out the \\: a line goes on inside of brackets, or when the next one starts with a sign",
        "#" => "nobody sees a comment in Desmos: write quote \"text\" on a line of its own, or leave it out",
        _ => return None,
    })
}
/// stands for a line break in a text until its indentation is known
pub const MARK: char = '\u{e000}';
/// stands for an empty row of a text
pub const EMPTY: char = '\u{e001}';
pub const SUMS: [&str; 3] = ["integral", "product", "sum"];
/// functions of the language that Desmos hasn't, with the number of values they take
pub const OWN: [&str; 1] = ["clamp"];
/// Desmos's own
pub const COLORS: [(&str, &str); 6] = [("red", "#c74440"), ("blue", "#2d70b3"), ("green", "#388c46"), ("purple", "#6042a6"), ("orange", "#fa7e19"), ("black", "#000000")];
/// how wide a line may get
pub const WIDE: usize = 116;
pub const STEP: usize = 4;

/// how other languages say it
#[rustfmt::skip]
pub const NOT_HERE: [(&str, &str); 7] = [
    ("&&", "write `and` instead of &&"),
    ("||", "write `or` instead of ||"),
    ("!", "write `not` instead of !"),
    ("{", "blocks have no { }: indent the lines under it by four spaces"),
    ("}", "blocks have no { }: indentation shows where they end"),
    ("_", "a name has no _ (only one after its first letter, as in U_All): write moneyLeft for money_left"),
    ("%", "write mod(a, b) instead of a % b"),
];
#[rustfmt::skip]
const OTHER_WORDS: [(&str, &str); 17] = [
    ("int", "write num NAME = ..."),
    ("float", "write num NAME = ..."),
    ("double", "write num NAME = ..."),
    ("bool", "write var NAME = no (or yes)"),
    ("boolean", "write var NAME = no (or yes)"),
    ("mat", "write matrix NAME = [1, 2; 3, 4]"),
    ("Matrix", "write matrix NAME = [1, 2; 3, 4]"),
    ("string", "there are no texts as values: a text stands in a label or a title"),
    ("str", "there are no texts as values: a text stands in a label or a title"),
    ("let", "write the type in front: num NAME = ..., or var NAME = ... if actions change it"),
    ("const", "write the type in front: num NAME = ..., or var NAME = ... if actions change it"),
    ("def", "write fcn NAME(a, b) = ..."),
    ("function", "write fcn NAME(a, b) = ..."),
    ("func", "write fcn NAME(a, b) = ..."),
    ("fn", "write fcn NAME(a, b) = ..."),
    ("class", "write part NAME(a, b) with its lines under it"),
    ("return", "leave out return: the last line of a function is its value"),
];

fn among(word: &str, sorted: &[&str]) -> bool {
    sorted.binary_search(&word).is_ok()
}

pub fn is_builtin(word: &str) -> bool {
    among(word, &BUILTINS)
}

pub fn yields(word: &str) -> bool {
    among(word, &YIELDS)
}

pub fn is_syntax(word: &str) -> bool {
    among(word, &SYNTAX)
}

pub fn is_type(word: &str) -> bool {
    among(word, &TYPES)
}

pub fn is_sum(word: &str) -> bool {
    among(word, &SUMS)
}

/// a word that can't be a name
pub fn is_reserved(word: &str) -> bool {
    is_builtin(word) || among(word, &WORDS) || is_syntax(word) || is_sum(word)
}

/// pi, dt, yes ...: a value with a word
pub fn value_word(word: &str) -> Option<&'static str> {
    WORDS.iter().chain(&["yes", "no"]).find(|w| **w == word).copied()
}

/// a function Desmos calculates with, or the language itself, that a definition of the same name takes the place of
pub fn gives_way(word: &str) -> bool {
    is_fragile(word) || OWN.contains(&word) || yields(word)
}

pub fn other_word(word: &str) -> Option<&'static str> {
    OTHER_WORDS.iter().find(|(w, _)| *w == word).map(|(_, say)| *say)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_are_sorted() {
        for list in [&BUILTINS[..], &YIELDS, &WORDS, &SYNTAX, &TYPES, &SUMS] {
            assert!(list.is_sorted());
        }
    }
}
