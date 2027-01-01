//! A formula as a function for the graphics card that counts with numbers of two parts (twofold.wgsl): about 47 bits instead of 24, for places far from
//! the origin, deep in a fractal, or where a formula makes much of a small difference. Each step takes several times as long as in shade.rs, so it is
//! only taken where that isn't good enough.
use crate::code::{Bin, Un};
use crate::flat::{Flat, Op, Root, UNTIL};
use crate::parse::Cmp;
use crate::rolled::Rolled;
use crate::shade::Source;
use std::fmt::Write;

/// about how much longer a step takes than in f32
pub const SLOWER: f64 = 10.0;
/// so many steps are written at most: each is a call with some dozens of the card's own steps
const LONGEST: usize = 700;

/// the functions' own text
pub const TEXT: &str = include_str!("twofold.wgsl");

/// without what only areas in the plane need; `beyond` is something else behind solid.wgsl
pub fn functions() -> String { TEXT.split("fn own(").next().unwrap().replace("beyond(", "beyond_all(") }

/// a number as two parts
pub fn parts(x: f64) -> [f32; 2] {
    let h = x as f32;
    [h, if h.is_finite() { (x - h as f64) as f32 } else { 0.0 }]
}
/// What is left of a number in such a pair. `rough`: it comes from a function that isn't exact to the last bits.
pub fn rounded(x: f64, rough: bool) -> f64 {
    // the card takes very small ones for nothing
    let small = |x: f32| if x.is_subnormal() { 0.0 } else { x as f64 };
    let [h, l] = parts(x);
    let y = small(h) + small(l);
    let most = if rough { 8193.0 } else { 129.0 } * y;
    let y = most - (most - y);
    if h.is_finite() { y } else { h as f64 }
}
/// whether a step is one of the functions for which that is so
pub fn rough(op: &Op) -> bool {
    match op {
        Op::Un(u, _) => !matches!(u, Un::Neg | Un::Floor | Un::Ceil | Un::Round | Un::Abs | Un::Sign | Un::Sqrt),
        Op::Bin(b, ..) => matches!(b, Bin::LogBase | Bin::Arctan2),
        Op::Power(..) => true,
        _ => false,
    }
}

fn leaf(op: &Op) -> Option<String> {
    Some(match *op { Op::Const(b) => literal(f64::from_bits(b)), Op::Given(k) => format!("number2(area.base + {k})"), Op::Row(t, 0) => format!("number2(b{t})"), _ => return None })
}
fn literal(x: f64) -> String {
    let [h, l] = parts(x);
    if h.is_nan() { "none()".into() } else if h.is_infinite() { if h > 0.0 { "single(area.odd.y)".into() } else { "single(-area.odd.y)".into() } } else { format!("vec2f(f32({h:?}), f32({l:?}))") }
}

/// None: it is too long, or something in it has no counterpart
pub fn source(f: &Flat) -> Option<Source> {
    let row = if f.outs.len() == 3 { None } else { f.leaves() };
    let row = row.as_ref();
    let roll = Rolled::of(f, row);
    let roll = roll.as_ref();
    if f.ops.len() - roll.map_or(0, |r| r.saves()) > LONGEST || f.work() > crate::shade::MOST_WORK {
        return None;
    }
    let nothing = |r: u32| matches!(f.ops.get(r as usize), Some(Op::Const(b)) if f64::from_bits(*b) == 0.0);
    let is_test = |r: u32| matches!(f.ops[r as usize], Op::Test(..) | Op::And(..) | Op::Or(..));
    let unread = row.map_or(vec![false; f.ops.len()], |l| crate::rolled::unread(f, l));
    let mut s = String::new();
    let mut open: Vec<u32> = vec![];
    for (i, op) in f.ops.iter().enumerate() {
        if roll.is_some_and(|r| r.skips(i)) || unread[i] { continue }
        // (as in shade.rs)
        if let Some(l) = row.filter(|l| i > l.ways[0].0 && i <= l.root) {
            if l.early.contains(&i) { continue }
            if l.is_way(i as u32) {
                if i == l.root {
                    let _ = writeln!(s, "c{i} = v{};\nbreak;\n}}\nlet v{i} = c{i};", l.rest);
                }
                continue;
            }
        }
        let inside = roll.filter(|r| r.holds(i));
        if let Some(r) = inside.filter(|r| r.from == i) { s.push_str(&r.begins()) }
        let op = &inside.map_or(*op, |r| op.renamed(|a| r.name(a)));
        let y = match *op {
            Op::Given(_) if inside.is_some() => inside?.number(i, op, "number2")?,
            Op::Const(_) | Op::Given(_) | Op::Row(_, 0) => leaf(op)?,
            Op::Var(k) => if k < 2 { format!("x{k}") } else { "single(area.element)".into() },
            Op::Row(t, level) => format!("number2(b{t} + r{})", open[level as usize - 1]),
            Op::Pick(t, a) => format!("picked2(b{t}, n{t}, v{a})"),
            Op::Un(op, a) => match op {
                Un::Neg => format!("-v{a}"),
                Un::Csc => format!("over(single(1.0), sine2(v{a}))"),
                Un::Sec => format!("over(single(1.0), cosine2(v{a}))"),
                Un::Fact => return None,
                op => format!("{}(v{a})", match op {
                    Un::Floor => "below2", Un::Ceil => "above2", Un::Round => "nearest2", Un::Abs => "abs2", Un::Sign => "direction2", Un::Sqrt => "root2", Un::Exp => "exp_2", Un::Ln => "ln2",
                    Un::Log => "log2_ten", Un::Sin => "sine2", Un::Cos => "cosine2", Un::Tan => "tangent2", Un::Cot => "cotangent2", Un::Arcsin => "arcsine2", Un::Arccos => "arccosine2",
                    Un::Arctan => "angle_2", Un::Sinh => "sinus_h2", Un::Cosh => "cosinus_h2", _ => "tangent_h2",
                }),
            },
            // (as in shade.rs)
            Op::Bin(Bin::Mul, a, b) if nothing(a) || nothing(b) => format!("nothing_of2(v{})", if nothing(a) { b } else { a }),
            Op::Bin(Bin::Div, a, b) if nothing(a) => format!("nothing_over2(v{b})"),
            Op::Bin(Bin::Sub, a, b) if a == b => format!("nothing_of2(v{a})"),
            Op::Bin(Bin::Div, a, b) if a == b => format!("(nothing_over2(v{a}) + vec2f(1.0, 0.0))"),
            Op::Bin(Bin::Mod, a, b) if matches!(f.ops[b as usize], Op::Const(b) if f64::from_bits(b) == 1.0) => format!("part_of_one2(v{a})"),
            Op::Bin(Bin::LogBase, a, b) => format!("over(ln2(v{a}), ln2(v{b}))"),
            Op::Bin(op, a, b) => format!("{}(v{a}, v{b})", match op {
                Bin::Add => "plus", Bin::Sub => "minus", Bin::Mul => "times", Bin::Div => "over", Bin::Min => "smaller2", Bin::Max => "larger2", Bin::Mod => "rest2", Bin::Arctan2 => "angle22",
                Bin::Gcd => "divisor2", Bin::Lcm => "multiple2", Bin::RoundTo => "nearest_to2",
                _ => return None,
            }),
            Op::Long(a, b) => format!("long2(v{a}, v{b})"),
            Op::Whole(a, n) => {
                let (mut k, mut y, mut square, mut nth) = (n.unsigned_abs(), None::<String>, format!("v{a}"), 0);
                while k > 0 {
                    if k % 2 == 1 {
                        y = Some(y.map_or(square.clone(), |y| format!("times({y}, {square})")));
                    }
                    k /= 2;
                    if k > 0 {
                        let _ = writeln!(s, "let v{i}s{nth} = times({square}, {square});");
                        square = format!("v{i}s{nth}");
                        nth += 1;
                    }
                }
                let y = y.unwrap_or("single(1.0)".into());
                if n < 0 { format!("over(single(1.0), {y})") } else { y }
            }
            Op::Power(a, b, Root::Even) => format!("power2(v{a}, v{b})"),
            Op::Power(a, b, how) => format!("odd_root2(v{a}, v{b}, {})", how == Root::Opposite),
            Op::Extra(..) => return None,
            Op::Round(l) => format!("single(f32(i{l}))"),
            Op::Test(op, a, b) => match op {
                Cmp::Eq => format!("equal2(v{a}, v{b})"),
                Cmp::Lt => format!("less2(v{a}, v{b})"),
                Cmp::Gt => format!("less2(v{b}, v{a})"),
                Cmp::Le => format!("most2(v{a}, v{b})"),
                Cmp::Ge => format!("most2(v{b}, v{a})"),
            },
            Op::And(a, b) => format!("v{a} && v{b}"),
            Op::Or(a, b) => format!("v{a} || v{b}"),
            Op::Choose(q, a, b) => format!("select(v{b}, v{a}, v{q})"),
            Op::Begin(l) => {
                let own = &f.loops[l as usize];
                for (k, h) in own.held.iter().enumerate() {
                    let _ = writeln!(s, "var h{l}_{k} = v{};", h.0);
                }
                let outer = open.last().map_or("0".to_string(), |o| format!("r{o}"));
                let _ = match own.until {
                    None => writeln!(s, "let c{l} = i32(number(m{l} + {outer}));\nfor (var i{l} = 0; i{l} < c{l}; i{l}++) {{\nlet r{l} = {outer} * w{l} + i{l};"),
                    Some(u) => writeln!(s, "let c{l} = rounds(above2(v{u}).x);\nfor (var i{l} = 0; i{l} < c{l}; i{l}++) {{\nlet r{l} = {outer};"),
                };
                open.push(l);
                continue;
            }
            Op::Held(l, k) => {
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
                        let _ = writeln!(s, "if (v{u}.x > {UNTIL:?}) {{ h{l}_{k} = none(); }}");
                    }
                }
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
                    let _ = writeln!(s, "let v{e} = {};", leaf(&f.ops[e])?);
                }
                let _ = writeln!(s, "var c{} = single(0.0);\nloop {{", l.root);
            }
            s.push_str(&crate::rolled::ways(f, l, roll, i, "number2", |op| leaf(op).unwrap_or_default()));
        }
        if let Some(r) = inside.filter(|r| r.from + r.long == i + 1) { s.push_str(&r.ends()) }
    }
    let out = match f.outs[..] {
        [a] if !is_test(a) => format!("v{a}.x"),
        [a, b] => format!("select(nan(), v{a}.x, v{b}.x == 0.0)"),
        [a, b, c] => { let _ = writeln!(s, "three_now = vec3f(v{a}.x, v{b}.x, v{c}.x);"); format!("v{a}.x") }
        _ => return None,
    };
    let mut head = String::new();
    let at = f.given.len();
    for t in 0..f.tables.len() {
        let _ = writeln!(head, "let b{t} = area.base + i32(number(area.base + {})); let n{t} = number(area.base + {});", at + 2 * t, at + 2 * t + 1);
    }
    let at = at + 2 * f.tables.len();
    for l in 0..f.loops.len() {
        let _ = writeln!(head, "let m{l} = area.base + i32(number(area.base + {})); let w{l} = i32(number(area.base + {}));", at + 2 * l, at + 2 * l + 1);
    }
    Some(Source { text: format!("fn fine(x0: vec2f, x1: vec2f) -> f32 {{\n{head}{s}return {out};\n}}\n"), shares: false, fine: true })
}
