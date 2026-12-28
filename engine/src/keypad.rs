//! The keypad on the screen, as that of Desmos: its pages, where every button is, how it looks and what it types (tools/keypad.mjs).
use crate::field::{Field, Key, Mods, Said};
use crate::glyphs::{self, Face, Glyphs, Icon, Ink, Mark, Shape};
use crate::maths;
use crate::scene::Vertex;

type Rect = [f32; 4];
type Color = [f32; 4];

/// what a button types into the field
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Types {
    /// letters and signs, as from the keyboard
    Text(&'static str),
    /// as from the keyboard, then out of the power
    Power(&'static str),
    /// the name of a function and its opening bracket
    Function(&'static str),
    /// `Field::command`, then an opening bracket
    Open(&'static str),
    /// the logarithm, with the cursor in its index
    Log,
    /// `Field::command`
    Command(&'static str),
    Key(Pressed),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pressed {
    Left,
    Right,
    Back,
    Enter,
}
impl Types {
    /// does it; what the field says to it is meant as from the keyboard
    pub fn into(self, f: &mut Field) -> Said {
        let none = Mods::default();
        match self {
            Types::Text(t) => f.key(Key::Text(t.into()), none),
            Types::Function(name) => {
                f.key(Key::Text(name.into()), none);
                f.key(Key::Text("(".into()), none)
            }
            Types::Open(c) => {
                f.command(c);
                f.key(Key::Text("(".into()), none)
            }
            Types::Log => {
                Types::Open("\\log").into(f);
                f.key(Key::Left, none);
                f.command("_")
            }
            Types::Power(t) => {
                let said = f.key(Key::Text(t.into()), none);
                f.key(Key::Right, none);
                said
            }
            Types::Command(c) => f.command(c),
            Types::Key(k) => f.key(match k { Pressed::Left => Key::Left, Pressed::Right => Key::Right, Pressed::Back => Key::Back, Pressed::Enter => Key::Enter }, none),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    Types(Types),
    Page(Page),
    Functions,
    /// the sound of a curve: there is none
    Nothing,
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Page {
    #[default]
    Main,
    Letters,
    Capitals,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Shows {
    Maths(&'static str),
    Drawn(&'static [Piece]),
    Plain(&'static str),
    Icon(Icon, f32),
    /// two signs, of which this one is typed: the other one is pale; how much smaller and higher the second is
    Either(char, char, bool),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Look {
    Light,
    Dark,
    Blue,
    /// in the list of functions
    Small,
}
#[derive(Clone, PartialEq, Debug)]
struct Button {
    at: Rect,
    look: Look,
    shows: Shows,
    does: Does,
    /// what it is called, for a hint or a reader of the screen
    name: &'static str,
}

use Does::{Page as To, Types as Do};
use Shows::{Drawn, Either, Maths, Plain};
use Types::{Command, Open, Power, Text};

const LEFT: Does = Do(Types::Key(Pressed::Left));
const RIGHT: Does = Do(Types::Key(Pressed::Right));
const BACK: Does = Do(Types::Key(Pressed::Back));
const ENTER: Does = Do(Types::Key(Pressed::Enter));

/// The formulas on the buttons whose powers and roots Desmos sets smaller than in the list: letters and signs beside the middle of the button
#[derive(Clone, Copy, PartialEq, Debug)]
enum Piece {
    Letter(char, Face, f32, f32, f32),
    /// x, y, w, h; the line above what is in it is 4 long
    Root(f32, f32, f32, f32),
    /// x, y, w
    Line(f32, f32, f32),
}
use Face::{Maths as M, Slanted as S, Upright as U};
use Piece::{Letter as L, Line, Root};
const SQUARED: &[Piece] = &[L('a', S, 18.216, -8.4, 7.31), L('2', M, 14.5728, 0.84, -0.55)];
const POWER: &[Piece] = &[L('a', S, 18.216, -8.21, 7.31), L('b', S, 14.5728, 0.9, -0.55)];
const INDEX: &[Piece] = &[L('a', S, 18.216, -7.48, 3.02), L('b', S, 11.6582, 1.63, 7.3)];
const ABSOLUTE: &[Piece] = &[L('|', M, 18.216, -8.21, 4.89), L('a', S, 18.216, -4.55, 4.89), L('|', M, 18.216, 4.55, 4.89)];
const ROOT: &[Piece] = &[Root(-11.1, -9.11, 17.3, 16.5)];
const LOG: &[Piece] = &[L('l', U, 14.5728, -12.84, 1.92), L('o', U, 14.5728, -8.77, 1.92), L('g', U, 14.5728, -1.48, 1.92), L('a', S, 9.3266, 5.82, 6.75)];
const SLOPE: &[Piece] = &[L('d', S, 13.1155, -3.29, -4.91), L('d', S, 13.1155, -6.2, 10.5), L('x', S, 13.1155, 0.37, 10.5), Line(-7.49, -1.8, 14.98)];
const PRIME: &[Piece] = &[L('f', S, 14.5728, -4.35, 3.7), L('′', M, 14.5728, 2.62, 3.7)];
const INTEGRAL: &[Piece] = &[L('∫', M, 23.3165, -4.06, 5.34)];
const SUM: &[Piece] = &[L('∑', M, 23.3165, -9.68, 5.34)];
const PRODUCT: &[Piece] = &[L('∏', M, 23.3165, -9.41, 5.34)];
const NTH_ROOT: &[Piece] = &[L('n', S, 11.6582, -7.54, -2.45), Root(-8.7, -5.14, 13.84, 13.41)];
const TRANSPOSE: &[Piece] = &[L('A', S, 14.5728, -7.7, 5.45), L('T', S, 11.6582, 1.21, -1.03)];
const INVERSE_SIN: &[Piece] = &[L('s', U, 14.5728, -17.27, 5.45), L('i', U, 14.5728, -11.6, 5.45), L('n', U, 14.5728, -7.55, 5.45), L('−', M, 11.6582, -0.24, -1.03), L('1', M, 11.6582, 8.91, -1.03)];
const INVERSE_COS: &[Piece] = &[L('c', U, 14.5728, -18.47, 5.45), L('o', U, 14.5728, -12.0, 5.45), L('s', U, 14.5728, -4.71, 5.45), L('−', M, 11.6582, 0.98, -1.03), L('1', M, 11.6582, 10.13, -1.03)];
const INVERSE_TAN: &[Piece] = &[L('t', U, 14.5728, -17.67, 5.45), L('a', U, 14.5728, -13.61, 5.45), L('n', U, 14.5728, -7.14, 5.45), L('−', M, 11.6582, 0.17, -1.03), L('1', M, 11.6582, 9.32, -1.03)];
const INVERSE_CSC: &[Piece] = &[L('c', U, 14.5728, -18.06, 5.45), L('s', U, 14.5728, -11.59, 5.45), L('c', U, 14.5728, -5.92, 5.45), L('−', M, 11.6582, 0.57, -1.03), L('1', M, 11.6582, 9.72, -1.03)];
const INVERSE_SEC: &[Piece] = &[L('s', U, 14.5728, -18.06, 5.45), L('e', U, 14.5728, -12.39, 5.45), L('c', U, 14.5728, -5.92, 5.45), L('−', M, 11.6582, 0.57, -1.03), L('1', M, 11.6582, 9.72, -1.03)];
const INVERSE_COT: &[Piece] = &[L('c', U, 14.5728, -17.67, 5.45), L('o', U, 14.5728, -11.19, 5.45), L('t', U, 14.5728, -3.91, 5.45), L('−', M, 11.6582, 0.17, -1.03), L('1', M, 11.6582, 9.32, -1.03)];

/// The first page: four rows of eleven columns, two of them half gaps. Column, row, columns wide.
type Cell = (f32, usize, f32, Look, Shows, Does, &'static str);
const MAIN: &[Cell] = &[
    (0.0, 0, 1.0, Look::Light, Maths("x"), Do(Text("x")), "x"),
    (1.0, 0, 1.0, Look::Light, Maths("y"), Do(Text("y")), "y"),
    (2.0, 0, 1.0, Look::Light, Drawn(SQUARED), Do(Power("^2")), "Squared"),
    (3.0, 0, 1.0, Look::Light, Drawn(POWER), Do(Text("^")), "Superscript"),
    (4.5, 0, 1.0, Look::Dark, Maths("7"), Do(Text("7")), "7"),
    (5.5, 0, 1.0, Look::Dark, Maths("8"), Do(Text("8")), "8"),
    (6.5, 0, 1.0, Look::Dark, Maths("9"), Do(Text("9")), "9"),
    (7.5, 0, 1.0, Look::Light, Maths("\\div"), Do(Text("/")), "Divide"),
    (9.0, 0, 2.0, Look::Dark, Plain("functions"), Does::Functions, "Functions"),
    (0.0, 1, 1.0, Look::Light, Maths("("), Do(Text("(")), "Left Parenthesis"),
    (1.0, 1, 1.0, Look::Light, Maths(")"), Do(Text(")")), "Right Parenthesis"),
    (2.0, 1, 1.0, Look::Light, Maths("<"), Do(Text("<")), "<"),
    (3.0, 1, 1.0, Look::Light, Maths(">"), Do(Text(">")), ">"),
    (4.5, 1, 1.0, Look::Dark, Maths("4"), Do(Text("4")), "4"),
    (5.5, 1, 1.0, Look::Dark, Maths("5"), Do(Text("5")), "5"),
    (6.5, 1, 1.0, Look::Dark, Maths("6"), Do(Text("6")), "6"),
    (7.5, 1, 1.0, Look::Light, Maths("\\times"), Do(Text("*")), "Times"),
    (9.0, 1, 1.0, Look::Dark, Shows::Icon(Icon::ArrowLeft, 17.424), LEFT, "Left Arrow"),
    (10.0, 1, 1.0, Look::Dark, Shows::Icon(Icon::ArrowRight, 17.424), RIGHT, "Right Arrow"),
    (0.0, 2, 1.0, Look::Light, Drawn(ABSOLUTE), Do(Text("|")), "Absolute Value"),
    (1.0, 2, 1.0, Look::Light, Maths(","), Do(Text(",")), ","),
    (2.0, 2, 1.0, Look::Light, Maths("\\le"), Do(Command("\\le")), "<="),
    (3.0, 2, 1.0, Look::Light, Maths("\\ge"), Do(Command("\\ge")), ">="),
    (4.5, 2, 1.0, Look::Dark, Maths("1"), Do(Text("1")), "1"),
    (5.5, 2, 1.0, Look::Dark, Maths("2"), Do(Text("2")), "2"),
    (6.5, 2, 1.0, Look::Dark, Maths("3"), Do(Text("3")), "3"),
    (7.5, 2, 1.0, Look::Light, Maths("-"), Do(Text("-")), "Minus"),
    (9.5, 2, 1.5, Look::Dark, Shows::Icon(Icon::Backspace, 17.424), BACK, "Backspace"),
    (0.0, 3, 1.0, Look::Dark, Plain("A B C"), To(Page::Letters), "Toggle Letters"),
    (1.0, 3, 1.0, Look::Dark, Shows::Icon(Icon::Volume, 15.84), Does::Nothing, "Toggle Audio Trace"),
    (2.0, 3, 1.0, Look::Light, Drawn(ROOT), Do(Command("\\sqrt")), "Square Root"),
    (3.0, 3, 1.0, Look::Light, Maths("\\pi"), Do(Command("\\pi")), "Pi"),
    (4.5, 3, 1.0, Look::Dark, Maths("0"), Do(Text("0")), "0"),
    (5.5, 3, 1.0, Look::Dark, Maths("."), Do(Text(".")), "Decimal"),
    (6.5, 3, 1.0, Look::Light, Maths("="), Do(Text("=")), "="),
    (7.5, 3, 1.0, Look::Light, Maths("+"), Do(Text("+")), "Plus"),
    (9.0, 3, 2.0, Look::Blue, Shows::Icon(Icon::Enter, 22.176), ENTER, "Enter"),
];
/// three rows of letters, small ones and capitals; the last of the second row is Greek
const ROWS: [[&[&str]; 3]; 2] = [
    [&["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"], &["a", "s", "d", "f", "g", "h", "j", "k", "l"], &["z", "x", "c", "v", "b", "n", "m"]],
    [&["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"], &["A", "S", "D", "F", "G", "H", "J", "K", "L"], &["Z", "X", "C", "V", "B", "N", "M"]],
];
/// their last row: the pairs of signs, with shift the second one
const PAIRS: [(char, char, [&str; 2]); 5] = [('!', '′', ["!", "'"]), ('[', ']', ["[", "]"]), ('{', '}', ["{", "}"]), ('~', '%', ["~", "%"]), (':', ';', [":", ";"])];

/// The list of functions. A name alone types itself and opens a bracket.
type Function = (&'static str, Option<(Shows, Types)>, &'static str);
const fn f(word: &'static str, name: &'static str) -> Function {
    (word, None, name)
}
const fn own(shows: Shows, types: Types, name: &'static str) -> Function {
    ("", Some((shows, types)), name)
}
const FUNCTIONS: &[(&str, &[Function])] = &[
    ("Trig Functions", &[f("sin", "Sine"), f("cos", "Cosine"), f("tan", "Tangent"), f("csc", "Cosecant"), f("sec", "Secant"), f("cot", "Cotangent")]),
    ("Inverse Trig Functions", &[
        own(Drawn(INVERSE_SIN), Open("\\sin^{-1}"), "Inverse Sine"),
        own(Drawn(INVERSE_COS), Open("\\cos^{-1}"), "Inverse Cosine"),
        own(Drawn(INVERSE_TAN), Open("\\tan^{-1}"), "Inverse Tangent"),
        own(Drawn(INVERSE_CSC), Open("\\csc^{-1}"), "Inverse Cosecant"),
        own(Drawn(INVERSE_SEC), Open("\\sec^{-1}"), "Inverse Secant"),
        own(Drawn(INVERSE_COT), Open("\\cot^{-1}"), "Inverse Cotangent"),
    ]),
    ("Statistics", &[
        f("mean", "Mean"), f("median", "Median"), f("min", "min"), f("max", "max"), f("quartile", "Quartile"), f("quantile", "Quantile"), f("stdev", "Standard Deviation"),
        f("stdevp", "Standard Deviation of Population"), f("var", "var"), f("varp", "varp"), f("cov", "Co Variance"), f("covp", "Population Co Variance"), f("mad", "mad"),
        f("corr", "Correlation"), f("spearman", "Spearman Rank Correlation"), f("stats", "Summary statistics"), f("count", "count"), f("total", "total"),
    ]),
    ("List Operations", &[f("repeat", "repeat"), f("join", "join"), f("sort", "sort"), f("shuffle", "shuffle"), f("unique", "unique"), f("for", "for")]),
    ("Visualizations", &[f("histogram", "Histogram"), f("dotplot", "Dot Plot"), f("boxplot", "Box Plot")]),
    ("Probability Distributions", &[
        f("normaldist", "Normal Distribution"), f("tdist", "Student-t Distribution"), f("chisqdist", "Chi-Square Distribution"), f("uniformdist", "Uniform Distribution"),
        f("binomialdist", "Binomial Distribution"), f("poissondist", "Poisson Distribution"), f("geodist", "Geometric Distribution"), f("discretedist", "Discrete Distribution"),
        f("pdf", "Probability Density Function"), f("cdf", "Probability Density Function"), f("inversecdf", "Inverse CDF function"), f("random", "Random Number"),
    ]),
    ("Inference", &[
        f("ztest", "Z Test"), f("ttest", "T Test"), f("zproptest", "Z Test of Proportions"), f("chisqtest", "Chi-Square Test"), f("chisqgof", "Chi-Square Goodness of Fit Test"), f("null", "null"),
        own(Maths("p"), Text("p"), "p"), f("pleft", "P Left"), f("pright", "P Right"), f("score", "score"), f("dof", "Degrees of Freedom"), f("stderr", "Standard Error"),
        f("conf", "Confidence Level"), f("lower", "lower"), f("upper", "upper"), f("estimate", "estimate"),
    ]),
    ("Calculus", &[
        f("exp", "exp"), f("ln", "Natural Log"), f("log", "Log"), own(Drawn(LOG), Types::Log, "Log A"), own(Drawn(SLOPE), Command("\\frac{d}{dx}"), "ddx"),
        own(Drawn(PRIME), Text("'"), "Function derivative"), own(Drawn(INTEGRAL), Command("\\int"), "Integral"), own(Drawn(SUM), Text("sum"), "Sum"), own(Drawn(PRODUCT), Text("prod"), "Product"),
    ]),
    ("Hyperbolic Trig Functions", &[
        f("sinh", "Hyperbolic Sine"), f("cosh", "Hyperbolic Cosine"), f("tanh", "Hyperbolic Tangent"), f("csch", "Hyperbolic Cosecant"), f("sech", "Hyperbolic Cosecant"),
        f("coth", "Hyperbolic Cotangent"),
    ]),
    ("Geometry", &[f("polygon", "Polygon"), f("distance", "Distance"), f("midpoint", "Midpoint")]),
    ("Custom Colors", &[f("rgb", "rgb"), f("hsv", "hsv"), f("okhsv", "okhsv"), f("oklab", "oklab"), f("oklch", "oklch")]),
    ("Number Theory", &[
        f("lcm", "lcm"), f("gcd", "gcd"), f("mod", "mod"), f("ceil", "Ceiling"), f("floor", "Floor"), f("round", "Round"), f("sign", "sign"),
        own(Drawn(NTH_ROOT), Command("\\nthroot"), "Nth Root"), f("nPr", "nPr"), f("nCr", "nCr"),
    ]),
    ("Matrices", &[
        f("det", "Determinant"), f("trace", "Trace"), f("rref", "Reduced row echelon form"), f("rank", "Rank"), f("rows", "Rows"), f("columns", "Columns"),
        own(Drawn(TRANSPOSE), Power("^T"), "Transpose"), own(Shows::Icon(Icon::Matrix, 22.0), Command("\\matrix"), "Matrix"), own(Maths("\\#"), Text("#"), "#"), own(Maths(";"), Text(";"), ";"),
    ]),
    ("Advanced", &[
        own(Maths("\\to"), Command("\\to"), "Set Value To"), f("tone", "Tone"), own(Maths("\\operatorname{with}"), Text("with"), "Substitute With"),
        own(Maths("\\operatorname{and}"), Text("and"), "and"), own(Maths("\\operatorname{or}"), Text("or"), "or"), own(Maths("\\degree"), Command("\\degree"), "Degrees"),
    ]),
];

/// how high the keys are, with the line above them
pub const HIGH: f32 = 169.0;
/// as wide as they get
const WIDE: f32 = 835.0;
/// the size of its formulas, and of those in the list of functions
const MATHS: f32 = 18.216;
const SMALL: f32 = 14.5728;
/// the list of functions: its room inside, at most, and how high all of it is
const LIST: [f32; 2] = [310.0, 344.0];
/// a third of its inside, as Desmos rounds it
const COLUMN: f32 = 292.0 * 0.333;

#[derive(Clone, Default, Debug)]
pub struct Keypad {
    /// wanted: it is seen while a formula is typed into, else only its tab
    pub open: bool,
    pub page: Page,
    /// the list of functions is shown, moved up so far
    pub functions: bool,
    pub scroll: f32,
}
/// what a press on it means for the window
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    /// type this into the field
    Types(Types),
    /// it opened, closed or turned a page: draw it again. Opened without a field in use, the first formula is to be typed into
    Turned,
    /// on it, but nothing happens
    Kept,
}

const fn grey(g: u8, a: f32) -> Color {
    let v = g as f32 / 255.0;
    [v, v, v, a]
}
const BLACK: Color = [0.0, 0.0, 0.0, 1.0];

fn within([x, y, w, h]: Rect, (px, py): (f32, f32)) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

impl Keypad {
    /// Where the keys are in a window so large, when they are shown: from there down
    fn top(high: f32) -> f32 {
        high - HIGH
    }
    /// The tab that brings it or takes it away. `shown`: the keys are there
    pub fn tab(wide: f32, high: f32, shown: bool) -> Rect {
        // a narrow window has none
        if wide < 450.0 {
            return [0.0; 4];
        }
        if shown { [-1.0, Self::top(high) - 40.0, 90.0, 42.0] } else { [5.0, high - 47.0, 78.0, 42.0] }
    }
    /// the box around the list of functions, without its line
    fn list(wide: f32, high: f32) -> Rect {
        let pad = wide.min(WIDE);
        let right = ((wide + pad) / 2.0 - 3.0).min(wide - 5.0);
        let bottom = Self::top(high) - 7.0;
        let h = LIST[1].min(bottom - 7.0).max(0.0);
        [right - LIST[0], bottom - h, LIST[0], h]
    }

    /// the buttons beside the upper left corner of the keys, for keys so wide
    fn buttons(&self, wide: f32) -> Vec<Button> {
        let inner = wide - 6.0;
        let place = |from: f32, row: usize, w: f32| [3.0 + inner * from + 2.0, 6.0 + 40.0 * row as f32, inner * w - 4.0, 36.0];
        let c = 1.0 / 11.0;
        if self.page == Page::Main {
            return MAIN.iter().map(|&(x, row, w, look, shows, does, name)| Button { at: place(x * c, row, w * c), look, shows, does, name }).collect();
        }
        let up = self.page == Page::Capitals;
        let mut out = vec![];
        let mut add = |from: f32, row: usize, w: f32, look, shows, does, name| out.push(Button { at: place(from, row, w), look, shows, does, name });
        for (row, letters) in ROWS[up as usize].iter().enumerate() {
            let from = if row == 2 { 0.15 } else { 0.0 };
            for (k, l) in letters.iter().enumerate() {
                add(from + 0.1 * k as f32, row, 0.1, Look::Light, Maths(l), Do(Text(l)), l);
            }
        }
        let (greek, name) = if up { ("\\tau", "Tau") } else { ("\\theta", "Theta") };
        add(0.9, 1, 0.1, Look::Light, Maths(greek), Do(Command(greek)), name);
        add(0.0, 2, 1.5 * c, Look::Dark, Shows::Icon(Icon::Shift, 15.84), To(if up { Page::Letters } else { Page::Capitals }), "Shift");
        add(1.0 - 1.5 * c, 2, 1.5 * c, Look::Dark, Shows::Icon(Icon::Backspace, 17.424), BACK, "Backspace");
        add(0.0, 3, 2.0 * c, Look::Dark, Plain("1 2 3"), To(Page::Main), "Toggle Numbers");
        let script = if up { (Drawn(POWER), Do(Text("^")), "Superscript") } else { (Drawn(INDEX), Do(Text("_")), "Subscript") };
        add(0.2, 3, 0.1, Look::Light, script.0, script.1, script.2);
        for (k, (a, b, types)) in PAIRS.into_iter().enumerate() {
            let t = types[up as usize];
            add(0.3 + 0.1 * k as f32, 3, 0.1, Look::Light, Either(a, b, up), Do(Text(t)), t);
        }
        add(1.0 - 2.0 * c, 3, 2.0 * c, Look::Blue, Shows::Icon(Icon::Enter, 22.176), ENTER, "Enter");
        out
    }
    /// the titles (where they stand, and how far they stay in sight) and buttons of the list of functions beside its upper left corner, and how high all is
    fn functions() -> (Vec<(f32, f32, &'static str)>, Vec<Button>, f32) {
        let (mut heads, mut buttons, mut y) = (vec![], vec![], 9.0);
        for (title, all) in FUNCTIONS {
            heads.push((y + 1.0, y + 1.0 + 42.0 * (all.len().div_ceil(3) - 1) as f32, *title));
            for (k, (word, special, name)) in all.iter().enumerate() {
                let at = [11.0 + COLUMN * (k % 3) as f32, y + 28.0 + 42.0 * (k / 3) as f32, COLUMN - 4.0, 38.0];
                let (shows, types) = special.unwrap_or((Maths(word), Types::Function(word)));
                buttons.push(Button { at, look: Look::Small, shows, does: Do(types), name });
            }
            y += 43.0 + 42.0 * all.len().div_ceil(3) as f32;
        }
        (heads, buttons, y - 9.0)
    }
    fn farthest(room: f32) -> f32 {
        (Self::functions().2 - room).max(0.0)
    }

    /// Is this place (of a window so wide and high) on the keypad? `shown`: the keys are there, because it is open and a formula is typed into.
    pub fn has(&self, x: f32, y: f32, wide: f32, high: f32, shown: bool) -> bool {
        within(Self::tab(wide, high, shown), (x, y)) || shown && (y >= Self::top(high) || self.functions && within(Self::list(wide, high), (x, y)))
    }
    /// The button below a place, its box in the window
    fn below(&self, x: f32, y: f32, wide: f32, high: f32) -> Option<Button> {
        if self.functions {
            let [lx, ly, _, lh] = Self::list(wide, high);
            if within(Self::list(wide, high), (x, y)) {
                let scroll = self.scroll.min(Self::farthest(lh));
                let (heads, buttons, _) = Self::functions();
                if heads.iter().any(|h| within([lx, ly + h.0.max(scroll.min(h.1)) - scroll, LIST[0], 25.0], (x, y))) {
                    return None;
                }
                return buttons.into_iter().map(|mut b| { b.at[0] += lx; b.at[1] += ly - scroll; b }).find(|b| within(b.at, (x, y)));
            }
        }
        let pad = wide.min(WIDE);
        self.buttons(pad).into_iter().map(|mut b| { b.at[0] += (wide - pad) / 2.0; b.at[1] += Self::top(high); b }).find(|b| within(b.at, (x, y)))
    }
    /// what it is called at this place
    pub fn name(&self, x: f32, y: f32, wide: f32, high: f32, shown: bool) -> Option<&'static str> {
        if within(Self::tab(wide, high, shown), (x, y)) {
            return Some(if shown { "Hide Keypad" } else { "Show Keypad" });
        }
        shown.then(|| self.below(x, y, wide, high)).flatten().map(|b| b.name)
    }
    /// where the button of that name is
    pub fn place(&self, name: &str, wide: f32, high: f32, shown: bool) -> Option<Rect> {
        if name == if shown { "Hide Keypad" } else { "Show Keypad" } {
            return Some(Self::tab(wide, high, shown));
        }
        if !shown {
            return None;
        }
        if self.functions {
            let [x, y, _, h] = Self::list(wide, high);
            let up = self.scroll.min(Self::farthest(h));
            if let Some(b) = Self::functions().1.into_iter().find(|b| b.name == name) {
                return Some([x + b.at[0], y + b.at[1] - up, b.at[2], b.at[3]]);
            }
        }
        let pad = wide.min(WIDE);
        self.buttons(pad).into_iter().find(|b| b.name == name).map(|b| [b.at[0] + (wide - pad) / 2.0, b.at[1] + Self::top(high), b.at[2], b.at[3]])
    }
    /// The mouse went down there. None: not on the keypad; then the list of functions is closed, and the press is for what lies there.
    pub fn press(&mut self, x: f32, y: f32, wide: f32, high: f32, shown: bool) -> Option<Hit> {
        if within(Self::tab(wide, high, shown), (x, y)) {
            self.open = !shown;
            self.functions = false;
            return Some(Hit::Turned);
        }
        if !self.has(x, y, wide, high, shown) {
            self.functions = false;
            return None;
        }
        let Some(b) = self.below(x, y, wide, high) else { return Some(Hit::Kept) };
        Some(match b.does {
            Do(t) => {
                self.functions = false;
                Hit::Types(t)
            }
            To(p) => { self.page = p; self.functions = false; Hit::Turned }
            Does::Functions => { self.functions = !self.functions; self.scroll = 0.0; Hit::Turned }
            Does::Nothing => Hit::Kept,
        })
    }
    /// The wheel was turned over the list of functions: whether it was
    pub fn wheel(&mut self, x: f32, y: f32, by: f32, wide: f32, high: f32, shown: bool) -> bool {
        let list = Self::list(wide, high);
        let on = shown && self.functions && within(list, (x, y));
        if on {
            self.scroll = (self.scroll + by).clamp(0.0, Self::farthest(list[3]));
        }
        on
    }

    // ------------------------------------------------------------ the picture

    /// All of it for a window so large, in the order it is drawn. `mouse`: where it is, and whether it is held down
    pub fn draw(&self, g: &mut Glyphs, wide: f32, high: f32, shown: bool, mouse: Option<(f32, f32, bool)>) -> Picture {
        let mut p = Picture::default();
        let out = &mut p.marks;
        let tab = Self::tab(wide, high, shown);
        let top = Self::top(high);
        let on = |at: Rect| mouse.filter(|m| within(at, (m.0, m.1))).map(|m| m.2);
        let dark = grey(0, 0.7);
        if shown {
            shadow(out, [tab[0], tab[1] - 1.0, tab[2], tab[3]], 5.0, 3.0, grey(0, 0.1));
            round(out, tab, [5.0, 5.0, 0.0, 0.0], 0.0, grey(240, 1.0));
            round(out, tab, [5.0, 5.0, 0.0, 0.0], 1.0, grey(0, 0.1));
            shadow(out, [0.0, top - 1.0, wide, HIGH], 0.0, 3.0, grey(0, 0.1));
            flat(out, [0.0, top, wide, HIGH], grey(240, 1.0));
            flat(out, [tab[0] + tab[2] - 1.0, top, wide, 1.0], grey(0, 0.1));
        } else {
            shadow(out, tab, 5.0, 5.0, grey(0, 0.1));
            round(out, tab, [5.0; 4], 0.0, grey(if on(tab) == Some(true) { 232 } else { 237 }, 1.0));
            round(out, tab, [5.0; 4], 1.0, grey(0, 0.1));
        }
        let there = out.len();
        sign(out, Icon::Keyboard, 28.0, 34.0, tab[1] + 19.0, dark);
        sign(out, if shown { Icon::CaretDown } else { Icon::CaretUp }, 12.0, 62.0, tab[1] + 21.0, dark);
        if tab[2] == 0.0 {
            out.drain(there..);
        }
        if !shown {
            return p;
        }
        let pad = wide.min(WIDE);
        let list = Self::list(wide, high);
        let covered = self.functions && mouse.is_some_and(|m| within(list, (m.0, m.1)));
        for mut b in self.buttons(pad) {
            b.at[0] += (wide - pad) / 2.0;
            b.at[1] += top;
            let state = if covered { None } else { on(b.at) };
            let state = if b.does == Does::Functions && self.functions { state.or(Some(false)) } else { state };
            button(g, out, &b, state);
        }
        if self.functions {
            p.room = list;
            let [x, y, w, h] = list;
            let around = [x - 1.0, y - 1.0, w + 2.0, h + 2.0];
            shadow(out, [around[0], around[1] + 5.0, around[2], around[3]], 6.0, 10.0, grey(0, 0.2));
            round(out, around, [6.0; 4], 0.0, grey(255, 1.0));
            round(out, around, [6.0; 4], 1.0, grey(187, 1.0));
            // its arrow, pointing at the middle of the button
            let middle = (wide - pad) / 2.0 + 3.0 + (pad - 6.0) * 10.0 / 11.0;
            for k in 0..12 {
                let k = k as f32;
                flat(out, [middle - 12.0 + k, y + h + k, 24.0 - 2.0 * k, 1.0], grey(255, 1.0));
                flat(out, [middle - 12.0 + k, y + h + 1.0 + k, 1.0, 1.0], grey(187, 1.0));
                flat(out, [middle + 11.0 - k, y + h + 1.0 + k, 1.0, 1.0], grey(187, 1.0));
            }
            let out = &mut p.inside;
            let scroll = self.scroll.min(Self::farthest(h)).round();
            let (heads, buttons, _) = Self::functions();
            let seen = |t: f32, b: f32| b > scroll && t < scroll + h;
            for mut b in buttons {
                if seen(b.at[1], b.at[1] + b.at[3]) {
                    b.at[0] += x;
                    b.at[1] += y - scroll;
                    button(g, out, &b, if covered { on(b.at) } else { None });
                }
            }
            // the title of what is scrolled through stays at the top
            for (t, last, title) in heads {
                let t = t.max(scroll.min(last));
                if seen(t, t + 25.0) {
                    flat(out, [x + 9.0, y + t - scroll, 292.0, 25.0], grey(255, 1.0));
                    plain(g, out, &title.to_uppercase(), 13.2, grey(102, 1.0), x + 14.0, y + t - scroll + 5.0 + foot(15.0, 13.2));
                }
            }
        }
        p
    }
}

/// what is drawn of the keypad
#[derive(Default)]
pub struct Picture {
    marks: Vec<Mark>,
    /// in the list of functions, and cut to its room
    inside: Vec<Mark>,
    room: Rect,
}
impl Picture {
    /// as `Glyphs::put`: `s` pixels of the screen for one of ours, the window's corner at (x, y)
    pub fn put(&self, g: &mut Glyphs, s: f32, x: f32, y: f32, out: &mut Vec<Vertex>) {
        g.put(&self.marks, s, x, y, out);
        let from = out.len();
        g.put(&self.inside, s, x, y, out);
        let [l, t, w, h] = self.room;
        glyphs::cut(out, from, [x + l * s, y + t * s, x + (l + w) * s, y + (t + h) * s].map(f32::round));
    }
}

fn flat(out: &mut Vec<Mark>, [x, y, w, h]: Rect, color: Color) {
    out.push(Mark { x, y, ink: Ink::Box { w, h }, color });
}
fn round(out: &mut Vec<Mark>, [x, y, w, h]: Rect, r: [f32; 4], line: f32, color: Color) {
    out.push(Mark { x, y, ink: Ink::Round { w, h, r, line }, color });
}
fn shadow(out: &mut Vec<Mark>, [x, y, w, h]: Rect, r: f32, blur: f32, color: Color) {
    out.push(Mark { x, y, ink: Ink::Shadow { w, h, r, blur }, color });
}
fn sign(out: &mut Vec<Mark>, icon: Icon, size: f32, x: f32, y: f32, color: Color) {
    out.push(Mark { x, y, ink: Ink::Sign { icon, size }, color });
}
/// where the foot of plain letters stands in a line so high
fn foot(high: f32, size: f32) -> f32 {
    (high - 1.1175 * size) / 2.0 + 0.9053 * size
}
fn plain(g: &mut Glyphs, out: &mut Vec<Mark>, text: &str, size: f32, color: Color, mut x: f32, y: f32) {
    for c in text.chars() {
        out.push(Mark { x, y, ink: Ink::Letter { face: Face::Plain, c, size, tall: 1.0 }, color });
        x += g.wide(Face::Plain, c, size);
    }
}

/// `state`: the mouse is on it, held down or not
fn button(g: &mut Glyphs, out: &mut Vec<Mark>, b: &Button, state: Option<bool>) {
    let state = if b.does == Does::Nothing { None } else { state };
    let first = out.len();
    let [x, y, w, h] = b.at;
    // from above to below, the line around it, its corners
    let (from, to, line, r) = match (b.look, state) {
        (Look::Light, None) => (grey(255, 1.0), grey(250, 1.0), grey(216, 1.0), 2.0),
        (Look::Light, Some(false)) => (grey(245, 1.0), grey(245, 1.0), grey(216, 1.0), 2.0),
        (Look::Light, Some(true)) => (grey(235, 1.0), grey(235, 1.0), grey(207, 1.0), 2.0),
        (Look::Dark, None) => (grey(0, 0.13), grey(0, 0.16), grey(187, 1.0), 2.0),
        (Look::Dark, Some(false)) => (grey(0, 0.16), grey(0, 0.16), grey(187, 1.0), 2.0),
        (Look::Dark, Some(true)) => (grey(0, 0.19), grey(0, 0.19), grey(187, 1.0), 2.0),
        (Look::Blue, _) => {
            let c = match state { None => [47.0, 114.0, 220.0], Some(false) => [42.0, 103.0, 198.0], Some(true) => [38.0, 91.0, 176.0] };
            let c = [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0, 1.0];
            (c, c, [0.0; 4], 3.0)
        }
        (Look::Small, None) => (grey(246, 1.0), grey(240, 1.0), grey(0, 0.1), 3.0),
        (Look::Small, Some(false)) => (grey(237, 1.0), grey(237, 1.0), grey(0, 0.13), 3.0),
        (Look::Small, Some(true)) => (grey(224, 1.0), grey(224, 1.0), grey(0, 0.15), 3.0),
    };
    let steps = if from == to { 1 } else { 6 };
    if steps == 1 {
        round(out, b.at, [r; 4], 0.0, from);
    } else {
        for k in 0..steps {
            let t = (k as f32 + 0.5) / steps as f32;
            let c = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t);
            let (t, u) = ((h * k as f32 / steps as f32).round(), (h * (k + 1) as f32 / steps as f32).round());
            let corners = [if k == 0 { r } else { 0.0 }, if k == 0 { r } else { 0.0 }, if k == steps - 1 { r } else { 0.0 }, if k == steps - 1 { r } else { 0.0 }];
            round(out, [x, y + t, w, u - t], corners, 0.0, c);
        }
    }
    if line[3] > 0.0 {
        round(out, b.at, [r; 4], 1.0, line);
    }
    let ink = if b.look == Look::Blue { grey(255, 1.0) } else { BLACK };
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    match b.shows {
        Shows::Icon(icon, size) => sign(out, icon, size, cx, cy, ink),
        Plain(text) => {
            // shorter and smaller on narrow keys
            let (text, size) = match text {
                "A B C" if w < 50.0 => ("ABC", if w < 32.0 { 12.672 } else if w < 39.0 { 14.256 } else { 15.84 }),
                "functions" if w < 76.7 => ("funcs", 15.84),
                _ => (text, 15.84),
            };
            let wide = g.width(Face::Plain, text, size);
            plain(g, out, text, size, ink, cx - wide / 2.0, y + (h - 18.0) / 2.0 + foot(18.0, size));
        }
        Maths(latex) => {
            let size = if b.look == Look::Small { SMALL } else { MATHS };
            let set = maths::set(g, &maths::read(&named(latex)), size, ink, f32::MAX, 0);
            let (l, t) = (cx - set.end / 2.0, cy - set.height / 2.0);
            out.extend(set.marks.into_iter().map(|m| Mark { x: m.x + l, y: m.y + t, ..m }));
        }
        Drawn(pieces) => {
            for p in pieces {
                let mut put = |x: f32, y: f32, ink_: Ink| out.push(Mark { x: cx + x, y: cy + y, ink: ink_, color: ink });
                match *p {
                    L(c, face, size, x, y) => put(x, y, Ink::Letter { face, c, size, tall: 1.0 }),
                    Root(x, y, w, h) => {
                        put(x, y, Ink::Stretched { shape: Shape::Root, w, h });
                        put(x + 0.948 * w, y, Ink::Box { w: 4.0, h: 1.0 });
                    }
                    Line(x, y, w) => put(x, y, Ink::Box { w, h: 1.0 }),
                }
            }
        }
        Either(a, c, second) => {
            // the second one is smaller or higher in some
            let (small, up) = match c { '%' => (13.662, 6.0), ';' => (MATHS, 6.0), _ => (MATHS, 0.0) };
            let (wa, wc) = (g.wide(Face::Maths, a, MATHS), g.wide(Face::Maths, c, small));
            let left = cx - (wa + 3.0 + wc) / 2.0;
            let pale = grey(0, 0.47);
            let line = y + h / 2.0 + 5.4;
            let mut letter = |x, y, c, size, color| out.push(Mark { x, y, ink: Ink::Letter { face: Face::Maths, c, size, tall: 1.0 }, color });
            letter(left, line, a, MATHS, if second { pale } else { ink });
            letter(left + wa + 3.0, line - up, c, small, if second { ink } else { pale });
        }
    }
    if b.does == Does::Nothing {
        out[first..].iter_mut().for_each(|m| m.color[3] *= 0.5);
    }
}
/// words such as `mean` stand upright
fn named(latex: &str) -> String {
    if latex.len() > 1 && latex.chars().all(|c| c.is_ascii_alphabetic()) { format!("\\operatorname{{{latex}}}") } else { latex.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::tests::shown;
    use serde_json::Value as Json;

    /// Every button is where Desmos has it, in its look, and types the same (tests/keypad.json)
    #[test]
    fn as_in_desmos() {
        let all: Json = serde_json::from_str(&std::fs::read_to_string("tests/keypad.json").unwrap()).unwrap();
        let mut bad = vec![];
        for (page, name) in [(Page::Main, "main"), (Page::Letters, "letters"), (Page::Capitals, "capitals"), (Page::Main, "functions")] {
            let theirs = all[name]["buttons"].as_array().unwrap();
            let pad = Keypad { page, ..Default::default() };
            let (heads, functions, _) = Keypad::functions();
            let mine = if name == "functions" { functions } else { pad.buttons(835.0) };
            for (h, t) in heads.iter().zip(all["functions"]["heads"].as_array().unwrap()) {
                assert_eq!((h.0, h.2), (t[0][1].as_f64().unwrap() as f32, t[1].as_str().unwrap()));
            }
            assert_eq!(mine.len(), theirs.len(), "{name}");
            for t in theirs {
                let at: Vec<f32> = t["box"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
                let Some(m) = mine.iter().find(|m| m.at.iter().zip(&at).all(|(a, b)| (a - b).abs() < 0.1)) else { bad.push(format!("{name}: nothing at {at:?} for {}", t["name"])); continue };
                let look = match m.look { Look::Light => "light-on-gray", Look::Dark => "dark-on-gray", Look::Blue => "blue", Look::Small => "light-gray" };
                if look != t["look"] {
                    bad.push(format!("{name} {}: {look} not {}", t["name"], t["look"]));
                }
                let words = &t["words"];
                if let (Maths(l), Some(w)) = (m.shows, words[2].as_f64()) {
                    let set = maths::set(&mut Glyphs::new(), &maths::read(&named(l)), if m.look == Look::Small { SMALL } else { MATHS }, BLACK, f32::MAX, 0);
                    let (w, h) = (w as f32, words[3].as_f64().unwrap() as f32);
                    if (set.end - w).abs() > 0.6 || (set.height - h).abs() > 0.6 {
                        bad.push(format!("{name} {l}: {} x {} not {w} x {h}", set.end, set.height));
                    }
                }
                let (Do(types), Some(gives)) = (m.does, t["gives"].as_array()) else { continue };
                for (k, want) in gives.iter().enumerate() {
                    let want = want.as_str().unwrap();
                    let mut f = Field::new("abc");
                    f.key(Key::Left, Mods::default());
                    if k == 1 {
                        f.key(Key::Left, Mods { shift: true, ..Default::default() });
                    }
                    let said = types.into(&mut f);
                    if if want.starts_with("away") { said != Said::Enter } else { shown(&f) != want } {
                        bad.push(format!("{name} {}: {} {said:?} not {want}", t["name"], shown(&f)));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }

    /// `KEYPAD=folder cargo test --release keypads_picture -- --ignored` puts its pictures there
    #[test]
    #[ignore]
    fn keypads_picture() {
        let folder = std::env::var("KEYPAD").unwrap();
        let (mut gpu, _) = pollster::block_on(crate::gpu::Gpu::new(&wgpu::Instance::default(), None)).unwrap();
        for (name, shown, page, functions, scroll, mouse) in [
            ("closed", false, Page::Main, false, 0.0, None), ("main", true, Page::Main, false, 0.0, None), ("letters", true, Page::Letters, false, 0.0, None),
            ("capitals", true, Page::Capitals, false, 0.0, None), ("functions", true, Page::Main, true, 0.0, None), ("further", true, Page::Main, true, 1290.0, Some((900.0, 420.0, false))),
        ] {
            let pad = Keypad { open: shown, page, functions, scroll };
            let mut g = Glyphs::new();
            let mut side = crate::panel::Side { changed: true, ..Default::default() };
            pad.draw(&mut g, 1280.0, 800.0, shown, mouse).put(&mut g, 1.0, 0.0, 0.0, &mut side.vertices);
            side.indices = (0..side.vertices.len() as u32 / 4).flat_map(|k| [0, 1, 2, 0, 2, 3].map(|i| 4 * k + i)).collect();
            side.patches = std::mem::take(&mut g.patches);
            let data = gpu.picture_of(&mut Default::default(), Some(&mut side), 1280, 800);
            image::save_buffer(format!("{folder}/{name}.png"), &data, 1280, 800, image::ColorType::Rgba8).unwrap();
        }
    }

    /// pressed at a place in the window
    #[test]
    fn presses() {
        let mut k = Keypad::default();
        assert_eq!(k.press(30.0, 780.0, 1280.0, 800.0, false), Some(Hit::Turned));
        assert!(k.open);
        assert_eq!(k.press(700.0, 300.0, 1280.0, 800.0, true), None);
        assert_eq!(k.press(260.0, 655.0, 1280.0, 800.0, true), Some(Hit::Types(Text("x"))));
        assert_eq!(k.press(100.0, 655.0, 1280.0, 800.0, true), Some(Hit::Kept));
        assert_eq!(k.press(260.0, 775.0, 1280.0, 800.0, true), Some(Hit::Turned));
        assert_eq!((k.page, k.press(260.0, 655.0, 1280.0, 800.0, true)), (Page::Letters, Some(Hit::Types(Text("q")))));
        k.press(260.0, 775.0, 1280.0, 800.0, true);
        k.press(980.0, 655.0, 1280.0, 800.0, true);
        assert!(k.functions && k.wheel(900.0, 400.0, 1e5, 1280.0, 800.0, true));
        assert_eq!(k.scroll, 2324.0 - 344.0);
        // a title lies over the buttons
        k.scroll = 1300.0;
        assert_eq!(k.press(800.0, 290.0, 1280.0, 800.0, true), Some(Hit::Kept));
        k.scroll = 1980.0;
        assert_eq!(k.press(900.0, 600.0, 1280.0, 800.0, true), Some(Hit::Types(Text("or"))));
        assert!(!k.functions);
        assert_eq!(k.press(30.0, 610.0, 1280.0, 800.0, true), Some(Hit::Turned));
        assert!(!k.open);
    }
}
