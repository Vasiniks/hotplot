//! The flat form of a formula (flat.rs) as a function for the graphics card, and whether the card's numbers are good enough for it: they have only
//! 24 bits.
use crate::code::{Bin, Un};
use crate::flat::{Flat, Op, Plan, Root, UNTIL};
use crate::parse::Cmp;
use crate::rolled::Rolled;
use crate::tiles::Grid;
use std::fmt::Write;

/// A formula that takes more steps than this for one place is left to the processor. (Long ones are drawn strip by strip, so that nothing waits for them:
/// areas.rs.)
pub const MOST_WORK: f64 = 300_000.0;
/// so many steps are written for the card at most: with 9000 (a fractal of 1000 rounds) the compiler of Chrome brings the whole page down, 5400 still work
const LONGEST: usize = 4000;
/// an area is left to the processor if more than this share of the places would be wrong (`wrong`): only those near a border can be, so a few are many
pub const MOST_WRONG: f64 = 0.02;
/// ... and until the processor's picture is there, of places that are off by some pixels
pub const MOST_OFF: f64 = 0.1;

/// Where a formula can be cut in two: the one step that everything behind it needs of what is before it, and which steps hang on the number of the
/// element. Elements that only differ behind it, as in `f(x, y) > [1...50]`, need the first part once for all of them. None: nowhere.
pub fn cut(f: &Flat) -> Option<(u32, Vec<bool>)> {
    let [out] = f.outs[..] else { return None };
    let mut own = vec![false; f.ops.len()];
    let (mut before, mut deep, mut many) = (None, 0, 0);
    for (i, op) in f.ops.iter().enumerate() {
        match op {
            Op::Begin(_) => deep += 1,
            Op::End(_) => deep -= 1,
            Op::Var(k) => own[i] = *k >= 2,
            _ => op.parts(&mut |p| own[i] |= own[p as usize]),
        }
        if !own[i] {
            continue;
        }
        many += 1;
        // in a loop it is worked out with the rest
        if deep > 0 || many > 40 {
            return None;
        }
        let mut two = false;
        op.parts(&mut |p| if !own[p as usize] && !leaf(&f.ops[p as usize]) && before.replace(p).is_some_and(|b| b != p) { two = true });
        if two {
            return None;
        }
    }
    if f.loops.iter().flat_map(|l| &l.held).any(|h| own[h.0 as usize] || own[h.1 as usize]) || f.loops.iter().filter_map(|l| l.until).any(|u| own[u as usize]) {
        return None;
    }
    let at = if own[out as usize] { before? } else { out };
    (!is_test(f, at)).then_some((at, own))
}
/// read again wherever it is needed
fn leaf(op: &Op) -> bool {
    matches!(op, Op::Const(_) | Op::Given(_) | Op::Row(_, 0))
}
fn nothing(f: &Flat, r: u32) -> bool {
    matches!(f.ops.get(r as usize), Some(Op::Const(b)) if f64::from_bits(*b) == 0.0)
}
fn is_test(f: &Flat, r: u32) -> bool {
    matches!(f.ops[r as usize], Op::Test(..) | Op::And(..) | Op::Or(..))
}

/// functions of extra.rs that take so many numbers, and what they are called in formula.wgsl
pub const OF_EXTRA: &[(&str, u32, &str)] = &[
    ("sech", 1, "secant_h"), ("csch", 1, "cosecant_h"), ("coth", 1, "cotangent_h"), ("arcsinh", 1, "arcsinus_h"), ("arccosh", 1, "arccosinus_h"), ("arctanh", 1, "arctangent_h"),
    ("arcsech", 1, "arcsecant_h"), ("arccsch", 1, "arccosecant_h"), ("arccoth", 1, "arccotangent_h"), ("arcsec", 1, "arcsecant"), ("arccsc", 1, "arccosecant"), ("arccot", 1, "arccotangent"),
    ("erf", 1, "error"), ("factorial", 1, "factorial"), ("nCr", 2, "choices"), ("nPr", 2, "falling"), ("logbase", 2, "ln_to"), ("rtxsqpone", 1, "root_and_one"), ("rtxsqmone", 1, "root_less_one"),
    ("nthroot", 2, "nth_root"), ("real", 1, "same"), ("conj", 1, "same"), ("imag", 1, "nothing_of"), ("arg", 1, "turn_of"),
    (" sin", 1, "sine_deg"), (" cos", 1, "cosine_deg"), (" tan", 1, "tangent_deg"), (" cot", 1, "cotangent_deg"), (" sec", 1, "secant_deg"), (" csc", 1, "cosecant_deg"),
    ("normalpdf", 1, "bell"), ("tpdf", 2, "student_density"), ("chisqpdf", 2, "squares_density"), ("poissonpdf", 2, "poisson"), ("binompdf", 3, "binomial"), ("geopdf", 2, "geometric"),
];

/// a formula as functions of the card
pub struct Source {
    pub text: String,
    /// `common_part` gives the same for all elements
    pub shares: bool,
    /// it counts with numbers of two parts (twofold.rs)
    pub fine: bool,
}
/// The functions `common_part` of the place and `own` of what that gives, for a program that knows `number` and `area` (area.wgsl): one after the other
/// they are the formula. They read numbers that may change (`numbers`), so that they stay the same while a slider moves. None: something in it has
/// no counterpart on the card.
/// Three values are the parts of a colour (tint.rs): they go into `three_now`. None of them may end the others' way early.
pub fn source(f: &Flat) -> Option<Source> {
    let row = if f.outs.len() == 3 { None } else { f.leaves() };
    let row = row.as_ref();
    // rounds that are the same are written once
    let roll = Rolled::of(f, row);
    let roll = roll.as_ref();
    if f.ops.len() - roll.map_or(0, |r| r.saves()) > LONGEST || f.work() > MOST_WORK {
        return None;
    }
    let unread = row.map_or(vec![false; f.ops.len()], |l| crate::rolled::unread(f, l));
    let mut s = String::new();
    // where the lines of each step begin
    let mut lines: Vec<usize> = vec![];
    // how many rounds each open loop has gone through in all, outermost first
    let mut open: Vec<u32> = vec![];
    // a row of choices is left as soon as one is certain; then all of it is one part for `cut`
    for (i, op) in f.ops.iter().enumerate() {
        lines.push(s.len());
        if roll.is_some_and(|r| r.skips(i)) || unread[i] { continue }
        let inside = roll.filter(|r| r.holds(i));
        if let Some(r) = inside.filter(|r| r.from == i) { s.push_str(&r.begins()) }
        let op = &inside.map_or(*op, |r| op.renamed(|a| r.name(a)));
        if let Some(l) = row.filter(|l| i > l.ways[0].0 && i <= l.root) {
            if l.early.contains(&i) { continue }
            if l.is_way(i as u32) {
                if i == l.root {
                    let _ = writeln!(s, "c{i} = v{};\nbreak;\n}}\nlet v{i} = c{i};", l.rest);
                }
                continue;
            }
        }
        let y = match *op {
            Op::Given(_) if inside.is_some() => inside?.number(i, op, "number")?,
            Op::Const(_) | Op::Given(_) => leaf_of(op),
            Op::Var(k) => if k < 2 { format!("x{k}") } else { "area.element".into() },
            // tables stand behind the numbers: first where each begins
            Op::Row(_, 0) => leaf_of(op),
            Op::Row(t, level) => format!("number(b{t} + r{})", open[level as usize - 1]),
            Op::Pick(t, a) => format!("picked(b{t}, n{t}, v{a})"),
            Op::Un(op, a) => match op {
                Un::Neg => format!("-v{a}"),
                Un::Floor => format!("floor(v{a})"),
                Un::Ceil => format!("ceil(v{a})"),
                Un::Abs => format!("abs(v{a})"),
                Un::Exp => format!("exp(v{a})"),
                Un::Log => format!("(ln(v{a}) * 0.4342944819032518)"),
                Un::Csc => format!("quotient(1.0, sine(v{a}))"),
                Un::Sec => format!("quotient(1.0, cosine(v{a}))"),
                Un::Cot => format!("quotient(cosine(v{a}), sine(v{a}))"),
                Un::Fact => format!("factorial(v{a})"),
                op => format!("{}(v{a})", match op {
                    Un::Round => "nearest", Un::Sign => "direction", Un::Sqrt => "root", Un::Ln => "ln", Un::Sin => "sine", Un::Cos => "cosine", Un::Tan => "tangent",
                    Un::Arcsin => "arcsine", Un::Arccos => "arccosine", Un::Arctan => "angle", Un::Sinh => "sinus_h", Un::Cosh => "cosinus_h", _ => "tangent_h",
                }),
            },
            // A compiler for the card may take 0 times anything for 0, and a - a and a / a for 0 and 1, also where a is undefined
            Op::Bin(Bin::Mul, a, b) if nothing(f, a) || nothing(f, b) => format!("nothing_of(v{})", if nothing(f, a) { b } else { a }),
            Op::Bin(Bin::Div, a, b) if nothing(f, a) => format!("nothing_over(v{b})"),
            Op::Bin(Bin::Sub, a, b) if a == b => format!("nothing_of(v{a})"),
            Op::Bin(Bin::Div, a, b) if a == b => format!("(nothing_over(v{a}) + 1.0)"),
            Op::Bin(op, a, b) => match op {
                Bin::Add => format!("v{a} + v{b}"),
                Bin::Sub => format!("v{a} - v{b}"),
                Bin::Mul => format!("v{a} * v{b}"),
                Bin::Div => format!("quotient(v{a}, v{b})"),
                Bin::LogBase => format!("quotient(ln(v{a}), ln(v{b}))"),
                Bin::Min => format!("smaller(v{a}, v{b})"),
                Bin::Max => format!("larger(v{a}, v{b})"),
                Bin::Mod => format!("rest(v{a}, v{b})"),
                Bin::Arctan2 => format!("angle2(v{a}, v{b})"),
                Bin::Gcd => format!("divisor(v{a}, v{b})"),
                Bin::Lcm => format!("multiple(v{a}, v{b})"),
                Bin::RoundTo => format!("nearest_to(v{a}, v{b})"),
                _ => return None,
            },
            Op::Long(a, b) => format!("long(v{a}, v{b})"),
            Op::Whole(a, n) => {
                // by squares
                let (mut k, mut parts) = (n.unsigned_abs(), vec![]);
                let mut square = format!("v{a}");
                let mut nth = 0;
                while k > 0 {
                    if k % 2 == 1 {
                        parts.push(square.clone());
                    }
                    k /= 2;
                    if k > 0 {
                        let _ = writeln!(s, "let v{i}s{nth} = {square} * {square};");
                        square = format!("v{i}s{nth}");
                        nth += 1;
                    }
                }
                let y = if parts.is_empty() { "1.0".into() } else { parts.join(" * ") };
                if n < 0 { format!("quotient(1.0, {y})") } else { y }
            }
            Op::Power(a, b, Root::Even) => format!("power(v{a}, v{b})"),
            Op::Power(a, b, how) => format!("odd_root(v{a}, v{b}, {})", how == Root::Opposite),
            Op::Extra(k, n, all) => {
                let name = crate::extra::ALL[k as usize].name;
                let own = OF_EXTRA.iter().find(|e| e.0 == name && e.1 == n)?.2;
                format!("{own}({})", all[..n as usize].iter().map(|a| format!("v{a}")).collect::<Vec<_>>().join(", "))
            }
            Op::Round(l) => format!("f32(i{l})"),
            Op::Test(op, a, b) => match op {
                Cmp::Eq => format!("equal(v{a}, v{b})"),
                Cmp::Lt => format!("less(v{a}, v{b})"),
                Cmp::Gt => format!("less(v{b}, v{a})"),
                Cmp::Le => format!("most(v{a}, v{b})"),
                Cmp::Ge => format!("most(v{b}, v{a})"),
            },
            Op::And(a, b) => format!("v{a} && v{b}"),
            Op::Or(a, b) => format!("v{a} || v{b}"),
            Op::Choose(q, a, b) => format!("select(v{b}, v{a}, v{q})"),
            Op::Begin(l) => {
                let own = &f.loops[l as usize];
                for (k, h) in own.held.iter().enumerate() {
                    let _ = writeln!(s, "var h{l}_{k} = v{};", h.0);
                }
                // counts and widths stand behind the tables, each count for a round of the loops around it
                let outer = open.last().map_or("0".to_string(), |o| format!("r{o}"));
                let _ = match own.until {
                    None => writeln!(s, "let c{l} = i32(number(m{l} + {outer}));\nfor (var i{l} = 0; i{l} < c{l}; i{l}++) {{\nlet r{l} = {outer} * w{l} + i{l};"),
                    Some(u) => writeln!(s, "let c{l} = rounds(v{u});\nfor (var i{l} = 0; i{l} < c{l}; i{l}++) {{\nlet r{l} = {outer};"),
                };
                open.push(l);
                continue;
            }
            Op::Held(l, k) => {
                // of its loop as long as that goes on, and what is left of it afterwards
                let _ = writeln!(s, "let v{i} = h{l}_{k};");
                continue;
            }
            Op::End(l) => {
                let held = &f.loops[l as usize].held;
                for (k, h) in held.iter().enumerate() {
                    let _ = writeln!(s, "let e{l}_{k} = v{};", h.1);
                }
                for k in 0..held.len() {
                    let _ = writeln!(s, "h{l}_{k} = e{l}_{k};");
                }
                s.push_str("}\n");
                open.pop();
                if let Some(u) = f.loops[l as usize].until {
                    for k in 0..held.len() {
                        let _ = writeln!(s, "if (v{u} > {UNTIL:?}) {{ h{l}_{k} = nan(); }}");
                    }
                }
                // under the names it had inside
                for (n, o) in f.ops.iter().enumerate().take(i) {
                    if let Op::Held(m, k) = o {
                        if *m == l {
                            let _ = writeln!(s, "let v{n} = h{l}_{k};");
                        }
                    }
                }
                continue;
            }
        };
        let _ = writeln!(s, "let v{i} = {y};");
        if let Some(l) = row {
            if i == l.ways[0].0 {
                for &e in &l.early {
                    let _ = writeln!(s, "let v{e} = {};", leaf_of(&f.ops[e]));
                }
                let _ = writeln!(s, "var c{} = 0.0;\nloop {{", l.root);
            }
            s.push_str(&crate::rolled::ways(f, l, roll, i, "number", leaf_of));
        }
        if let Some(r) = inside.filter(|r| r.from + r.long == i + 1) { s.push_str(&r.ends()) }
    }
    // a complex value counts only if it is real
    let out = match f.outs[..] {
        [a] if !is_test(f, a) => format!("v{a}"),
        [a, b] => format!("select(nan(), v{a}, v{b} == 0.0)"),
        [a, b, c] => { let _ = writeln!(s, "three_now = vec3f(v{a}, v{b}, v{c});"); format!("v{a}") }
        _ => return None,
    };
    lines.push(s.len());
    // where things stand among the numbers: a function reads these once
    let mut head = String::new();
    let at = f.given.len();
    for t in 0..f.tables.len() {
        let _ = writeln!(head, "let b{t} = area.base + i32(number(area.base + {})); let n{t} = number(area.base + {});", at + 2 * t, at + 2 * t + 1);
    }
    let tables = head.clone();
    let at = at + 2 * f.tables.len();
    for l in 0..f.loops.len() {
        let _ = writeln!(head, "let m{l} = area.base + i32(number(area.base + {})); let w{l} = i32(number(area.base + {}));", at + 2 * l, at + 2 * l + 1);
    }
    // (a row of choices is one part)
    let cut = cut(f).filter(|(_, own)| !row.is_some_and(|l| own[l.ways[0].0..=l.root].contains(&true)));
    let (shared, own) = match &cut {
        None => (format!("{s}return {out};\n"), "return x;\n".to_string()),
        Some((at, own)) => {
            let of = |keep: &dyn Fn(usize) -> bool| (0..f.ops.len()).filter(|&i| keep(i))
                .map(|i| if leaf(&f.ops[i]) { format!("let v{i} = {};\n", leaf_of(&f.ops[i])) } else { s[lines[i]..lines[i + 1]].to_string() }).collect::<String>();
            // (of the numbers of the formula only those that are read there)
            let mut read = vec![false; f.ops.len()];
            f.ops.iter().enumerate().filter(|(i, _)| own[*i]).for_each(|(_, op)| op.parts(&mut |p| read[p as usize] = true));
            let behind = if own[f.outs[0] as usize] { of(&|i| own[i] || read[i] && leaf(&f.ops[i]) && i != *at as usize) } else { String::new() };
            (format!("{}return v{at};\n", (0..f.ops.len()).filter(|&i| !own[i]).map(|i| &s[lines[i]..lines[i + 1]]).collect::<String>()), format!("let v{at} = x;\n{tables}{behind}return {out};\n"))
        }
    };
    let text = format!("fn picked(start: i32, long: f32, at: f32) -> f32 {{\n    if (at >= 0.0 && at < long) {{ return number(start + i32(at)); }}\n    return nan();\n}}\nfn common_part(x0: f32, x1: f32) -> f32 {{\n{head}{shared}}}\nfn own(x: f32) -> f32 {{\n{own}}}\n");
    Some(Source { text, shares: cut.is_some(), fine: false })
}
fn leaf_of(op: &Op) -> String {
    match *op { Op::Const(b) => literal(f64::from_bits(b)), Op::Given(k) => format!("number(area.base + {k})"), Op::Row(t, _) => format!("number(b{t})"), _ => unreachable!() }
}
fn literal(x: f64) -> String {
    let y = x as f32;
    if y.is_nan() { "nan()".into() } else if y.is_infinite() { if y > 0.0 { "area.odd.y".into() } else { "-area.odd.y".into() } } else { format!("f32({y:?})") }
}
/// what they read
pub fn numbers(f: &Flat, out: &mut Vec<f32>) {
    let from = out.len();
    out.extend(f.given.iter().map(|x| *x as f32));
    let mut at = f.given.len() + 2 * f.tables.len() + 2 * f.loops.len();
    for t in &f.tables {
        out.extend([(at + t.from as usize) as f32, t.long as f32]);
    }
    at += f.rows.len();
    for l in &f.loops {
        out.extend([at as f32, l.width as f32]);
        at += l.counts.len();
    }
    out.extend(f.rows.iter().map(|x| *x as f32));
    f.loops.iter().for_each(|l| out.extend(l.counts.iter().map(|c| *c as f32)));
    debug_assert_eq!(out.len() - from, at);
}

/// How much of the paper the card would draw wrong, by a look at some places: there the formula is worked out as the card does it, every step
/// rounded to 24 bits, and in full. A place counts if a border may be near and would be off by more than a fraction of a pixel, or if one is
/// undefined and the other not. The second share counts only those that are off by some pixels: as long as the paper moves that is good enough.
/// `below`: what is below nothing is filled.
pub fn wrong(p: &Plan, k: usize, below: Option<bool>, grid: &Grid, size: [f64; 2], fine: bool) -> [f64; 2] {
    look(p, k, grid, size, fine).map_or_else(|all| all, |l| l.wrong(0.0, below))
}
/// `wrong` for many elements: those that only add something of their own are worked out once
pub struct Look { all: Result<Seen, [f64; 2]>, first: f64, own: crate::reader::Behind }
impl Look {
    pub fn new(p: &Plan, grid: &Grid, size: [f64; 2]) -> Option<Look> {
        let own = crate::reader::Behind::of(&p.flat)?;
        let first = own.adds(0);
        first.is_finite().then(|| Look { all: look(p, 0, grid, size, false), first, own })
    }
    pub fn wrong(&self, k: usize, below: Option<bool>) -> [f64; 2] {
        self.all.as_ref().map_or_else(|all| *all, |s| s.wrong(self.own.adds(k) - self.first, below))
    }
}
const OFF: [f64; 2] = [0.15, 4.0];
/// Places here are so near each other, or so far away, that 24 bits won't be enough for them soon: how far off they can be, in pixels, is a small part of
/// what is too much. By the time it is, the program with numbers of two parts can be there.
pub fn soon(grid: &Grid, size: [f64; 2]) -> bool {
    let (a, b) = (grid.at(0, 0), grid.at(size[0] as i32, size[1] as i32));
    (0..2).any(|k| !grid.log[k] && a[k].abs().max(b[k].abs()) * grid.unit[k] * f32::EPSILON as f64 > OFF[0] / 75.0)
}
/// what some places give, in full and as the card does it
struct Seen { places: usize, full: Vec<f64>, card: Vec<f64>, wide: usize, fine: [bool; 2] }
fn look(p: &Plan, k: usize, grid: &Grid, size: [f64; 2], twofold: bool) -> Result<Seen, [f64; 2]> {
    // the places themselves have only 24 bits, or 46
    let least = if twofold { 1.5e-14 } else { f32::EPSILON as f64 };
    let far = |k: usize, ends: [f64; 2]| if grid.log[k] { grid.unit[k] / std::f64::consts::LN_10 } else { ends[0].abs().max(ends[1].abs()) * grid.unit[k] } * least;
    let (a, b) = (grid.at(0, 0), grid.at(size[0] as i32, size[1] as i32));
    let fine = OFF.map(|off| (0..2).all(|k| far(k, [a[k], b[k]]) < off));
    if !fine[1] {
        return Err([1.0; 2]);
    }
    let at = spread(192, size);
    // a long formula is asked at fewer places: this is done between two pictures
    let work = p.work(&[&at.iter().take(16).map(|p| grid.between(p[0], p[1])[0]).collect::<Vec<_>>(), &at.iter().take(16).map(|p| grid.between(p[0], p[1])[1]).collect::<Vec<_>>(), &[k as f64; 16]], MOST_WORK);
    if work > MOST_WORK {
        return Err([1.0; 2]);
    }
    let places = (192.0 * 1500.0 / work).clamp(12.0, 192.0) as usize;
    let at = &at[..places];
    let all: Vec<[f64; 2]> = [[0.0, 0.0], [0.5, 0.0], [-0.5, 0.0], [0.0, 0.5], [0.0, -0.5]].iter().flat_map(|d| at.iter().map(move |p| grid.between(p[0] + d[0], p[1] + d[1]))).collect();
    let (xs, ys): (Vec<f64>, Vec<f64>) = all.iter().map(|p| (p[0], p[1])).unzip();
    let ks = vec![k as f64; xs.len()];
    let wide = p.flat.outs.len();
    let (mut full, mut card) = (vec![], vec![]);
    p.all(&mut p.desk(), &[&xs, &ys, &ks], &mut full);
    p.as_card(&[&xs[..places], &ys[..places], &ks[..places]], twofold, &mut card);
    Ok(Seen { places, full, card, wide, fine })
}
impl Seen {
    /// `more`: what this element adds to what was worked out
    fn wrong(&self, more: f64, below: Option<bool>) -> [f64; 2] {
        let Seen { places, full, card, wide, fine } = self;
        let (places, wide) = (*places, *wide);
        let value = |v: &[f64], n: usize| if wide == 2 && v[n * wide + 1] != 0.0 { f64::NAN } else { v[n * wide] + more };
        let mut bad = [0; 2];
        for n in 0..places {
            let (v, c) = (value(full, n), value(card, n) as f32 as f64);
            if v.is_nan() && c.is_nan() {
                continue;
            }
            let [right, left, over, under] = [1, 2, 3, 4].map(|d| value(full, n + d * places));
            // for a pixel
            let slope = (right - left).hypot(over - under);
            let slope = if slope.is_nan() { 0.0 } else { slope };
            if v.is_nan() || !c.is_finite() {
                // empty either way: nothing is filled where a number is too large for the card and on the wrong side
                let there = if v.is_nan() { c } else { v };
                // too large for the card, but on the side where it is, and so are the pixels around it
                if c.is_infinite() && [v, right, left, over, under].iter().all(|x| x.signum() == c.signum() && !x.is_nan()) { continue }
                let outside = |x: f64| below.is_some_and(|below| if below { x > 0.0 } else { x < 0.0 });
                let empty = outside(there) && (there.abs() > 40.0 * slope || [right, left, over, under].iter().all(|x| x.is_nan() || outside(*x)));
                bad.iter_mut().for_each(|b| *b += !empty as usize);
                continue;
            }
            // Within this pixel the value goes up and down by as much as it is away from the border, as at the edge of a fractal: there is no border
            // that could be in the wrong place.
            let (across, along) = ((right + left - 2.0 * v).abs(), (over + under - 2.0 * v).abs());
            let jumps = (right - v).abs() + (left - v).abs() + (over - v).abs() + (under - v).abs();
            if !jumps.is_finite() || across + along > 0.5 * slope && v.abs() <= 2.0 * jumps {
                continue;
            }
            // the card's own functions are a little worse than rounding
            let off = (c - v).abs() * 3.0;
            for (b, most) in bad.iter_mut().zip(OFF) {
                // nothing changes here: only the wrong side would be wrong
                *b += (off > most * slope && v.abs() <= off + 40.0 * slope) as usize;
            }
        }
        // one of a few says little
        let share = bad.map(|b| if places < 100 { b.saturating_sub(1) } else { b } as f64 / places as f64);
        [if fine[0] { share[0] } else { 1.0 }, share[1]]
    }
}
/// places on so much paper, spread evenly and never in rows
pub fn spread(n: usize, size: [f64; 2]) -> Vec<[f64; 2]> {
    (1..=n).map(|n| [(n as f64 * 0.7548776662466927).fract() * size[0], (n as f64 * 0.5698402909980532).fract() * size[1]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Graph;
    use crate::value::Ty;
    use serde_json::json;

    fn area(lines: &[&str], view: [f64; 4]) -> (Plan, Grid) {
        layers(lines, view, 1)
    }
    fn layers(lines: &[&str], view: [f64; 4], many: usize) -> (Plan, Grid) {
        let list: Vec<_> = lines.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect();
        let mut g = Graph::load(&json!({ "expressions": { "list": list }, "graph": { "viewport": {} } }), (1000.0, 600.0)).unwrap();
        let (n, _) = g.items[lines.len() - 1].curve.clone().unwrap_or_else(|| panic!("{lines:?} is no area: {:?}", g.says(lines.len() - 1).error)).parts[0];
        let params = g.defs[n as usize].params.clone().unwrap();
        let (code, _) = g.instance(n, &params, &[Ty::Num; 2], &[]).unwrap_or_else(|e| panic!("{}", e.text));
        let code = g.codes[code as usize].clone();
        g.begin_reading();
        let s = g.stretches(&[code], 2, many).unwrap();
        (Plan::new(s.flat), Grid { from: [view[0], view[3]], unit: [1000.0 / (view[1] - view[0]), 600.0 / (view[3] - view[2])], log: [false; 2], shaken: false })
    }
    /// near by the card is good enough, deep in it is not
    #[test]
    fn the_card_knows_when_it_is_wrong() {
        let sees = |lines: &[&str], v: [f64; 4]| { let (p, g) = area(lines, v); wrong(&p, 0, Some(true), &g, [1000.0, 600.0], false)[0] };
        let finer = |lines: &[&str], v: [f64; 4]| { let (p, g) = area(lines, v); crate::areas::check(&format!("{}{}", crate::twofold::TEXT, crate::twofold::source(&p.flat).unwrap().text)); wrong(&p, 0, Some(true), &g, [1000.0, 600.0], true)[0] };
        let home = [-10.0, 10.0, -6.0, 6.0];
        for l in [&["\\sin(x^2+y^2)<\\cos(xy)"][..], &["\\sin(20x)\\sin(20y)>0"], &["f(x,y)=\\frac{\\cos(x)}{\\sin(y)}+\\frac{\\sin(x)}{\\cos(x)}", "2f(x,y)<\\sin(x)"], &["\\operatorname{mod}(x,3)>\\operatorname{mod}(y,2)"], &["\\operatorname{gcd}(x,y)<2"], &["\\operatorname{lcm}(x,y)>\\operatorname{gcd}(x,6)"], &["\\sum_{n=1}^{30}\\frac{\\sin(nx)}{n}>y"]] {
            crate::areas::check(&source(&area(l, home).0.flat).unwrap().text);
            assert!(sees(l, home) < MOST_WRONG, "{l:?}: {}", sees(l, home));
        }
        let near = |x: f64, y: f64, w: f64| [x - w, x + w, y - 0.6 * w, y + 0.6 * w];
        assert!(sees(&["x^2+y^2<1"], near(0.6, 0.8, 1e-2)) < MOST_WRONG);
        assert!(sees(&["x^2+y^2<1"], near(0.6, 0.8, 1e-6)) > 0.5);
        // two large numbers whose difference counts
        assert!(sees(&["(x+100000)^2-100000^2<200000y"], home) > MOST_WRONG);
        // with two numbers for each it is good enough for longer, but not for ever
        assert!(finer(&["x^2+y^2<1"], near(0.6, 0.8, 1e-6)) < MOST_WRONG && finer(&["x^2+y^2<1"], near(0.6, 0.8, 1e-9)) < MOST_WRONG);
        assert!(finer(&["x^2+y^2<1"], near(0.6, 0.8, 1e-14)) > 0.5);
        assert!(finer(&["(x+100000)^2-100000^2<200000y"], home) < MOST_WRONG);
        for l in ["\\sin(x)\\cos(y)>\\tan(xy)", "\\ln(x)+e^{y}>\\sqrt{x}", "\\arctan(x,y)<\\arcsin(\\frac{x}{20})+\\arccos(\\frac{y}{20})", "x^{1.5}+x^{\\frac{1}{3}}>\\frac{\\operatorname{sinh}(y)}{\\tanh(x)}+\\operatorname{cosh}(y)", "\\operatorname{mod}(x,3)>\\left|y\\right|^{-2}",
            "\\sum_{n=1}^{12}\\frac{\\sin(nx)}{n}>[1,2,3][\\operatorname{floor}(y)]", "\\left\\{x<0:x^2-y^2,x+y^3\\right\\}>\\log(x)"] {
            assert!(finer(&[l], home) < MOST_WRONG, "{l}");
        }
        // whole numbers of up to 32 bits
        let far = [-1.5e8, 1.5e8, -9e7, 9e7];
        for l in ["\\operatorname{gcd}(x,y)<2", "\\operatorname{lcm}(x,12)>3\\left|y\\right|", "\\operatorname{round}(x,-2)>\\operatorname{round}(y,1)"] {
            assert!(finer(&[l], far) < MOST_WRONG, "{l}");
        }
        assert!(sees(&["\\operatorname{gcd}(x,y)<2"], far) > MOST_WRONG);
    }
    #[test]
    fn some_have_no_counterpart() {
        for l in ["\\operatorname{polyGamma}(1,x)>y", "\\operatorname{invNorm}(x)>y"] {
            assert!(source(&area(&[l], [0.0, 1.0, 0.0, 1.0]).0.flat).is_none(), "{l}");
        }
        assert!(source(&area(&["\\sum_{n=1}^{50000}\\sin(nx)>y"], [0.0, 1.0, 0.0, 1.0]).0.flat).is_none());
        // every function of the table is one of extra.rs and one of the card
        for (name, n, own) in OF_EXTRA {
            assert!(crate::extra::ALL.iter().any(|e| e.name == *name && e.least <= *n as usize && e.takes.len() >= *n as usize), "{name}");
            assert!(include_str!("formula.wgsl").contains(&format!("fn {own}(")), "{own}");
        }
        for l in ["\\operatorname{nCr}(x,6)>\\operatorname{erf}(y)", "\\sum_{n=1}^{x}\\cos(ny)>0", "x!>\\operatorname{round}(y,1)", "\\operatorname{sort}([x,y,xy])[2]>1"] {
            crate::areas::check(&source(&area(&[l], [0.0, 9.0, 0.0, 9.0]).0.flat).unwrap_or_else(|| panic!("{l}")).text);
        }
    }
    /// other numbers, the same program
    #[test]
    fn a_slider_leaves_the_program() {
        let of = |k: &str| { let (p, _) = area(&[&format!("k={k}"), "\\sum_{n=1}^{k}\\sin(nx+k)>[1...9][k]y"], [0.0, 1.0, 0.0, 1.0]); let mut n = vec![]; numbers(&p.flat, &mut n); (source(&p.flat).unwrap().text, n) };
        let (a, b) = (of("3"), of("5"));
        assert_eq!(a.0, b.0);
        assert_ne!(a.1, b.1);
    }
    /// layers of one formula need it once
    #[test]
    fn layers_share_a_formula() {
        let of = |l: &[&str]| { let s = source(&layers(l, [-2.0, 2.0, -1.0, 1.0], 4).0.flat).unwrap(); crate::areas::check(&s.text); s };
        for l in [&["\\sin(x)y>[1...9]"][..], &["x^2+y^2<[1,4,7,8]^2+1"], &["g(u,v,n)=\\{u^2+v^2>4:n,n=0:0,g(u^2-v^2+x,2uv+y,n-1)\\}", "g(0,0,20)>[1...19]"], &["\\sum_{n=1}^{30}\\sin(nx)+y>[1...4]"]] {
            let s = of(l);
            assert!(s.shares, "{l:?}: {}", s.text);
            let (first, own) = s.text.split_once("fn own").unwrap();
            assert!(!first.contains("area.element") && own.contains("area.element"), "{l:?}: {}", s.text);
        }
        for l in [&["x^2+y^2>[1...9]\\cdot x"][..], &["\\cos(x\\cdot[1...9])\\sin(y)>\\cos(y)"]] {
            let s = of(l);
            assert!(!s.shares, "{l:?}: {}", s.text);
        }
    }
    /// a point that is outside after three rounds of a fractal needs no more of them
    #[test]
    fn what_is_certain_is_left() {
        let g = "g(u,v,n)=\\{u^2+v^2>4:n,n=0:0,g(u^2-v^2+x,2uv+y,n-1)\\}";
        for (l, ways) in [(&[g, "g(0,0,30)>[1...19]"][..], 30), (&[g, "g(0,0,30)+5x>3.25+y"], 30), (&["\\{x<1:1,x<2:3,x<3:2.5,x<4:7,8\\}>y"], 4)] {
            let f = layers(l, [-2.0, 2.0, -1.0, 1.0], 4).0.flat;
            let row = f.leaves().unwrap_or_else(|| panic!("{l:?}: {:?}", f.ops));
            assert!((ways - 1..=ways).contains(&row.ways.len()), "{l:?}: {row:?}");
            let s = source(&f).unwrap();
            crate::areas::check(&s.text);
            // (rounds that are the same have theirs once, and one more behind them)
            let saved = Rolled::of(&f, Some(&row)).map_or(0, |r| r.steps.len() * (r.rounds - 1) - 1);
            assert_eq!(s.text.matches("break;").count() + saved, row.ways.len() + 1, "{}", s.text);
            // a circle is left at once, its middle never
            if ways == 30 {
                let p = Plan::new(f.clone());
                let of = |x: f64| p.work(&[&[x; 16], &[0.1; 16], &[0.0; 16]], 1e9);
                assert!(of(1.9) * 5.0 < f.work() && of(-0.2) > f.work() * 0.8, "{} {} {}", of(1.9), of(-0.2), f.work());
            }
            assert!(crate::reader::steps(&f).is_some(), "{l:?} {row:?} {:?}", f.outs);
        }
        assert_eq!(layers(&["\\{x<1:1,x<2:3,8\\}>y"], [-2.0, 2.0, -1.0, 1.0], 1).0.flat.leaves(), None);
    }
    /// rounds of a recursion are written once, and are what they were
    #[test]
    fn rounds_are_written_once() {
        let mandel = "g(u,v,n)=\\{u^2+v^2>4:n,n=0:0,g(u^2-v^2+x,2uv+y,n-1)\\}";
        for (l, ways) in [(&[mandel, "g(0,0,60)>10"][..], 1), (&[mandel, "g(0,0,60)>[1...9]"], 1), (&["g(u,v,n)=\\{n=0:u^2+v^2,g(u^2-v^2+x,2uv+y,n-1)\\}", "g(0,0,40)<4"], 0),
            (&["g(u,n)=\\{n=0:u,g(\\sin(u+nx)+y,n-1)\\}", "g(x,40)<0.3"], 0), (&["g(u,v,n)=\\{n=0:u,g(v+\\cos(ux),u,n-1)\\}", "g(x,y,60)<0.3"], 0)] {
            let f = layers(l, [-2.0, 2.0, -1.0, 1.0], 9).0.flat;
            let row = f.leaves();
            let r = Rolled::of(&f, row.as_ref()).unwrap_or_else(|| panic!("{l:?}: {:?}", f.ops));
            assert!(r.saves() * 2 > f.ops.len() && r.steps.len() == ways, "{l:?}: {r:?}");
            for k in 0..r.rounds { for i in r.from..r.from + r.long { assert_eq!(r.later(&f, i, k), f.ops[i + k * r.long], "{l:?}: step {i}, round {k}") } }
            let text = source(&f).unwrap().text;
            assert!(text.len() < 4000, "{l:?}: {text}");
            crate::areas::check(&text);
            crate::areas::check(&format!("{}{}", crate::twofold::TEXT, crate::twofold::source(&f).unwrap().text));
        }
        // these have none
        for l in ["\\sin(x^2+y^2)<\\cos(xy)", "\\sum_{n=1}^{90}\\sin(nx)>y"] {
            let f = layers(&[l], [-2.0, 2.0, -1.0, 1.0], 1).0.flat;
            assert_eq!(Rolled::of(&f, f.leaves().as_ref()), None, "{l}");
        }
    }
    /// what reader.wgsl makes of the steps, in full numbers; those it needs for the recursions below
    fn gone_through(steps: &[u32], f: &Flat, at: [f64; 3]) -> f64 {
        let given = &f.given;
        let mut r = [f64::NAN; 64];
        r[..3].copy_from_slice(&at);
        let (mut k, mut z) = (0usize, 0.0);
        let bits = |k: u32| f32::from_bits(steps[k as usize]) as f64;
        let yes = |q: bool| q as u8 as f64;
        for _ in 0..1_000_000 {
            let word = steps[k];
            k += 1;
            let (to, x, y) = ((word >> 12 & 63) as usize, r[(word >> 6 & 63) as usize], r[(word & 63) as usize]);
            r[to] = match word >> 18 {
                0 => return x,
                1 => return if y == 0.0 { x } else { f64::NAN },
                2 => bits(word & 4095), 3 => given[(word & 4095) as usize], 4 => x, 5 => x + y, 6 => x - y, 7 => x * y, 8 => x / y, 9 => -x, 10 => x.abs(), 11 => x.floor(), 12 => x.sqrt(), 13 => x.sin(), 14 => x.cos(),
                17 => x.powi(y as i32), 19 => x.hypot(y), 20 => yes(x < y), 21 => yes(x <= y), 22 => yes(x == y), 23 => x * y, 24 => x.max(y), 25 => { z = x; continue }, 26 => if z != 0.0 { x } else { y }, 28 | 29 => 0.0,
                33 => { let v = r[to] + 1.0; k = if v < y { steps[k] as usize } else { k + 1 }; v }
                36 => { let t = f.tables[(steps[k] as usize - given.len()) / 2]; k += 1; if x >= 0.0 && x < t.long as f64 { f.rows[t.from as usize + x as usize] } else { f64::NAN } }
                w @ (38 | 39) => { if (x == 0.0) == (w == 38) { k += 1; continue } k = steps[k] as usize; y }
                w @ (40 | 41) => { if (x == 0.0) == (w == 40) { k += 2; continue } let v = bits(steps[k]); k = steps[k + 1] as usize; v }
                42 => { let v = given[(steps[k] as i32 + steps[k + 1] as i32 * x as i32) as usize]; k += 2; v }
                w => panic!("{w}"),
            };
        }
        panic!("it goes on and on")
    }
    /// The general program reads the rounds of a recursion as one loop, and it gives what the formula gives; also where that would be too long otherwise.
    #[test]
    fn rounds_are_read_once() {
        let mandel = "g(u,v,n)=\\{u^2+v^2>4:n,n=0:0,g(u^2-v^2+x,2uv+y,n-1)\\}";
        for l in [&[mandel, "g(0,0,60)>10"][..], &[mandel, "g(0,0,300)>10"], &[mandel, "g(0,0,60)>[1...9]"], &["g(u,v,n)=\\{n=0:u^2+v^2,g(u^2-v^2+x,2uv+y,n-1)\\}", "g(0,0,40)<4"], &["g(u,n)=\\{n=0:u,g(\\sin(u+nx)+y,n-1)\\}", "g(x,40)<0.3"],
            &["g(u,n)=\\{n=0:u,g(\\sin(u+nx)+y,n-1)\\}", "xg(x,900)+y<0.3"], &["g(u,v,n)=\\{n=0:u,g(v+\\cos(ux),u,n-1)\\}", "g(x,y,60)<0.3"], &["a=2", "g(u,v,n)=\\{u^2+v^2>a+2:n+u,n=0:y,g(u^2-v^2+x,auv+y,n-1)\\}", "x+g(0,0,250)>10"],
            &["g(u,v,n)=\\{\\left|u\\right|>3:v,n=0:0,g(v,x-u+\\left|v\\right|y,n-1)\\}", "g(x,y,80)>1"]] {
            let f = layers(l, [-2.0, 2.0, -1.0, 1.0], 9).0.flat;
            let steps = crate::reader::steps(&f).unwrap_or_else(|| panic!("{l:?} isn't read"));
            assert!(steps.len() * 2 < f.ops.len(), "{l:?}: {} words for {} steps", steps.len(), f.ops.len());
            assert!(crate::reader::Steps::twofold(&f).is_some(), "{l:?}");
            let plan = crate::flat::Plan::new(f.clone());
            let (mut ends, mut kinds) = (0, std::collections::HashSet::new());
            for k in 0..600 {
                let at = [(k % 30) as f64 * 0.1303 - 2.0, (k / 30) as f64 * 0.1007 - 1.0, (k % 7) as f64];
                let mut out = vec![];
                plan.all(&mut plan.desk(), &[&at[..1], &at[1..2], &at[2..]], &mut out);
                let (a, b) = (out[0], gone_through(&steps, &f, at));
                // (numbers that are written in the formula have 24 bits there, and chaos makes much of little)
                ends += (a == b || a.is_nan() && b.is_nan() || (a - b).abs() <= 1e-6 * a.abs().max(1.0)) as u32;
                kinds.insert(a.to_bits());
            }
            assert!(ends >= 594 && kinds.len() > 1, "{l:?}: {ends} of 600 are the same, {} different values", kinds.len());
        }
    }
    #[test]
    fn places_in_a_row_are_those_of_the_grid() {
        for log in [[false; 2], [true, false], [true; 2]] {
            let g = Grid { from: [0.37, 12.9], unit: [173.3, 91.7], log, shaken: false };
            let (xs, ys) = (g.row(0, -40, 300), g.row(1, -7, 300));
            assert!((0..300).all(|k| xs[k as usize] == g.at(k - 40, 0)[0] && ys[k as usize] == g.at(0, k - 7)[1]), "{log:?}");
        }
    }
    /// pixels of exactly 38750 units: gcd(x, y) < 2 would be true nowhere, and it is true for 61 of 100 pairs of whole numbers
    #[test]
    fn whole_numbers_from_far_away() {
        let share = |shaken: bool| {
            let g = Grid { from: [0.0; 2], unit: [1.0 / 38750.0; 2], log: [false; 2], shaken };
            let (xs, ys) = (g.row(0, 5, 300), g.row(1, 5, 300));
            assert!(xs.iter().enumerate().all(|(k, x)| (x - g.at(k as i32 + 5, 0)[0]).abs() <= 30.0));
            xs.iter().flat_map(|x| ys.iter().map(move |y| (x.round() as i64, y.round() as i64))).filter(|&(x, y)| { let (mut a, mut b) = (x.abs(), y.abs()); while b > 0 { (a, b) = (b, a % b) } a < 2 }).count() as f64 / 90000.0
        };
        assert_eq!(share(false), 0.0);
        assert!((share(true) - 0.608).abs() < 0.03, "{}", share(true));
    }
    /// what the card draws is only worked out again when something it hangs on has changed
    #[test]
    fn steps_stay_until_something_changes() {
        let list: Vec<_> = ["a=1", "b=a+1", "f(u)=bu^2", "f(x)+f(y)>[1...3]", "c=5"].iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l })).collect();
        let state = json!({ "expressions": { "list": list }, "graph": { "viewport": {} } });
        let mut g = Graph::load(&state, (1000.0, 600.0)).unwrap();
        let value = |m: &crate::curves::Steps| { let mut out = vec![]; let p = m.maker.plan(0); p.all(&mut p.desk(), &[&[1.0], &[2.0], &[0.0]], &mut out); out[0] };
        let set = |g: &mut Graph, i: usize, x: f64| { let d = g.items[i].def.unwrap(); g.now += 1; g.set_value(d, crate::value::Val::Num(crate::num::float(x)), Ty::Num); };
        let m = g.steps(3, None).unwrap();
        assert_eq!((m.many, value(&m)), (3, 9.0));
        set(&mut g, 4, 7.0);
        let same = g.steps(3, Some(&m)).unwrap();
        assert!(std::sync::Arc::ptr_eq(&m.maker, &same.maker), "nothing it reads has changed");
        // through another definition, inside a function
        set(&mut g, 0, 2.0);
        let new = g.steps(3, Some(&same)).unwrap();
        assert_eq!(value(&new), 14.0);
        let mut other = Graph::load(&state, (1000.0, 600.0)).unwrap();
        assert_eq!(value(&other.steps(3, Some(&new)).unwrap()), 9.0, "another graph");
    }
    /// FRACTALS=file cargo test where_fractals_go -- --ignored --nocapture: whether the card gets each one, and why not
    #[test]
    #[ignore]
    fn where_fractals_go() {
        let all: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::env::var("FRACTALS").unwrap()).unwrap()).unwrap();
        for c in all.as_array().unwrap() {
            let list: Vec<_> = c["lines"].as_array().unwrap().iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#c74440" })).collect();
            let last = list.len() - 1;
            let mut said = format!("{:30}", c["name"].as_str().unwrap());
            for (name, v) in c["views"].as_object().unwrap() {
                let v: Vec<f64> = v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
                let state = json!({ "version": 11, "expressions": { "list": list }, "graph": { "complex": c["complex"], "viewport": { "xmin": v[0], "xmax": v[1], "ymin": v[2], "ymax": v[3] } } });
                let mut g = Graph::load(&state, (1000.0, 600.0)).unwrap();
                if g.items[last].curve.is_none() {
                    said += "no curve";
                    break;
                }
                let begin = std::time::Instant::now();
                let Some(crate::curves::Steps { maker: m, many, .. }) = g.steps(last, None) else {
                    said += "no steps";
                    break;
                };
                let (made, p) = (begin.elapsed().as_secs_f64() * 1e3, m.plan(0));
                if std::env::var("SOURCE").is_ok() {
                    println!("{:?}\n{}", p.flat, source(&p.flat).map_or(String::new(), |s| s.text));
                }
                if name == "home" {
                    said += &format!("{many:3} areas {:6} steps, work {:7.0}, made in {made:6.1} ms, card {:5}", p.flat.ops.len(), p.flat.work(), source(&p.flat).is_some());
                }
                let grid = Grid { from: [v[0], v[3]], unit: [1000.0 / (v[1] - v[0]), 600.0 / (v[3] - v[2])], log: [false; 2], shaken: false };
                let below = matches!(g.items[last].curve.as_ref().unwrap().parts[0].1, Cmp::Lt | Cmp::Le);
                let [exact, near] = wrong(p, 0, Some(below), &grid, [1000.0, 600.0], false).map(|w| w * 100.0);
                said += &format!(" | {name} {exact:5.1}% {near:5.1}%");
            }
            println!("{said}");
        }
    }
}
