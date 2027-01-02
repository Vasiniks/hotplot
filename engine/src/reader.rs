//! A formula as a row of numbers that one program of the card reads (reader.wgsl). It is slower than a program of its own (shade.rs), but that has to be
//! made first, which takes a card's driver longer than Desmos needs for its whole picture.
use crate::code::{Bin, Un};
use crate::flat::{Flat, Leaves, Op, Root, UNTIL};
use crate::parse::Cmp;
use crate::rolled::Rolled;

/// about how much longer a step takes than in a program of its own
pub const SLOWER: f64 = 8.0;
/// Steps come one after the other, each in about 170 nanoseconds, however few pixels there are. A formula that goes through more of them for a place
/// isn't read: its picture would stand still for some milliseconds.
pub const LONG: f64 = 20_000.0;
/// ... and for more than so many in all layers, borders are only guessed from the numbers beside them, until the formula has a program of its own:
/// each is worked out up to 22 times to find them
pub const GUESSED: f64 = 3_000.0;
/// numbers of the formula and steps are named by so many bits
pub const MOST: usize = 4096;
/// the place and the element, and all that is worked out: in the 64 of the program
const ROOM: usize = 64;

/// functions that are asked for less often, by their number
const RARER: &[&str] = &[
    "ceil(x)", "nearest(x)", "direction(x)", "ln(x) * 0.4342944819032518", "tangent(x)", "arcsine(x)", "arccosine(x)", "angle(x)", "sinus_h(x)", "cosinus_h(x)", "tangent_h(x)",
    "quotient(1.0, sine(x))", "quotient(1.0, cosine(x))", "quotient(cosine(x), sine(x))", "factorial(x)", "quotient(ln(x), ln(y))", "smaller(x, y)", "larger(x, y)", "rest(x, y)", "angle2(x, y)",
    "divisor(x, y)", "multiple(x, y)", "nearest_to(x, y)", "odd_root(x, y, false)", "odd_root(x, y, true)",
];
fn rarer(what: &str) -> u32 {
    RARER.iter().position(|r| *r == what).unwrap() as u32
}
/// the program's own text
pub fn text() -> String {
    let own = crate::shade::OF_EXTRA.iter().map(|e| format!("{}({})", e.2, ["x", "x, y", "x, y, z"][e.1 as usize - 1]));
    let cases = RARER.iter().map(|r| r.to_string()).chain(own).enumerate().map(|(k, y)| format!("        case {k}: {{ return {y}; }}")).collect::<Vec<_>>().join("\n");
    include_str!("reader.wgsl").replace("@RARER@", &cases).replace("@UNTIL@", &format!("{UNTIL:?}"))
}

/// ... of the one for numbers of two parts, behind formula.wgsl and twofold.wgsl
pub fn text_twofold() -> String {
    include_str!("reader2.wgsl").replace("@UNTIL@", &format!("{UNTIL:?}"))
}

/// where a number is while the steps are gone through
struct Rooms { free: Vec<u32>, of: Vec<Option<u32>>, last: Vec<usize> }
impl Rooms {
    fn take(&mut self, k: usize) -> Option<u32> {
        let r = self.free.pop()?;
        self.of[k] = Some(r);
        Some(r)
    }
    fn leave(&mut self, now: usize) {
        for k in 0..self.of.len() {
            if self.last[k] <= now {
                if let Some(r) = self.of[k].take_if(|r| *r > 2) { self.free.push(r) }
            }
        }
    }
}

/// The steps of a formula, and whether they give the same for all elements: what an element adds to that is worked out before (`Behind`).
pub struct Steps { pub all: Vec<u32>, pub shares: bool }
impl Steps {
    pub fn of(f: &Flat) -> Option<Steps> {
        if let Some((at, _)) = behind(f) {
            let first = Flat { ops: f.ops[..=at as usize].to_vec(), outs: vec![at], areas: vec![], ..f.clone() };
            if let Some(all) = steps(&first) { return Some(Steps { all, shares: true }) }
        }
        steps(f).map(|all| Steps { all, shares: false })
    }
    /// ... for reader2.wgsl
    pub fn twofold(f: &Flat) -> Option<Steps> {
        steps_of(f, true).map(|all| Steps { all, shares: false })
    }
}
/// For elements that only add something of their own to a number they share, as in `f(x, y) > [1...50]`: which number that is, and with which sign.
fn behind(f: &Flat) -> Option<(u32, f64)> {
    let (at, own) = crate::shade::cut(f)?;
    let out = f.outs[0];
    if out == at { return Some((at, 1.0)) }
    let Op::Bin(o, a, b) = f.ops[out as usize] else { return None };
    // the other one must not hang on it
    let free = |r: u32| { let mut open = vec![r]; while let Some(r) = open.pop() { if r == at { return false } if own[r as usize] { f.ops[r as usize].parts(&mut |p| open.push(p)) } else if !f.is_leaf(r) { return false } } true };
    match o {
        Bin::Add if a == at && free(b) || b == at && free(a) => Some((at, 1.0)),
        Bin::Sub if a == at && free(b) => Some((at, 1.0)),
        Bin::Sub if b == at && free(a) => Some((at, -1.0)),
        _ => None,
    }
}
/// what each element does with the number they share
#[derive(Clone)]
pub struct Behind { sign: f64, adds: Option<std::sync::Arc<crate::flat::Plan>> }
impl Behind {
    pub fn of(f: &Flat) -> Option<Behind> {
        let (at, sign) = behind(f)?;
        let (_, own) = crate::shade::cut(f)?;
        if f.outs[0] == at { return Some(Behind { sign, adds: None }) }
        // the shared number is 0 here
        let mut to = vec![0u32; f.ops.len()];
        let mut ops = vec![Op::Const(0f64.to_bits())];
        for (i, op) in f.ops.iter().enumerate() {
            if i != at as usize && (own[i] || f.is_leaf(i as u32)) {
                to[i] = ops.len() as u32;
                ops.push(op.renamed(|r| to[r as usize]));
            }
        }
        let f = Flat { ops, outs: vec![to[f.outs[0] as usize]], loops: vec![], areas: vec![], ..f.clone() };
        Some(Behind { sign, adds: Some(std::sync::Arc::new(crate::flat::Plan::new(f))) })
    }
    /// times what, plus what
    pub fn at(&self, element: usize) -> [f32; 2] {
        [self.sign as f32, self.adds(element) as f32]
    }
    pub fn adds(&self, element: usize) -> f64 {
        let mut out = vec![0.0];
        if let Some(p) = &self.adds { out.clear(); p.all(&mut p.desk(), &[&[0.0], &[0.0], &[element as f64]], &mut out) }
        out[0]
    }
}

/// The steps, and behind them the numbers that are written in the formula. None: it is too long, or there is something in it that the program can't do.
pub fn steps(f: &Flat) -> Option<Vec<u32>> {
    steps_of(f, false)
}
fn steps_of(f: &Flat, twofold: bool) -> Option<Vec<u32>> {
    let row = f.leaves();
    // (each round of a recursion is the same: one is enough)
    Rolled::of(f, row.as_ref()).and_then(|r| steps_with(f, twofold, row.as_ref(), Some(&r))).or_else(|| steps_with(f, twofold, row.as_ref(), None))
}
fn steps_with(f: &Flat, twofold: bool, row: Option<&Leaves>, roll: Option<&Rolled>) -> Option<Vec<u32>> {
    let many = f.ops.len();
    if many - roll.map_or(0, |r| r.saves()) > MOST / 2 || f.given.len() + 2 * (f.tables.len() + f.loops.len()) >= MOST {
        return None;
    }
    // Names of what needs a room: the steps, then for each loop its rounds, which one it is, which of all, and what it carries.
    let mut names = many;
    let mut own: Vec<[usize; 4]> = vec![];
    for l in &f.loops {
        own.push([names, names + 1, names + 2, names + 3]);
        names += 3 + l.held.len();
    }
    // ... and for rounds that are written once: which one it is, how many there are, and what goes from one to the next
    let rounds = names;
    names += roll.map_or(0, |r| 2 + r.carried.len());
    let skips = |i: usize| roll.is_some_and(|r| r.skips(i));
    // where they end
    let once = roll.map_or(usize::MAX, |r| r.from + r.long);
    // where each loop is, and how the others lie around it
    let mut place = vec![(0, 0); f.loops.len()];
    let mut around: Vec<Vec<usize>> = vec![vec![]; f.loops.len()];
    let mut inside: Vec<Option<usize>> = vec![None; many];
    let mut open: Vec<usize> = vec![];
    for (i, op) in f.ops.iter().enumerate() {
        match op {
            // (both are read as what they are to the loops around them)
            Op::Begin(l) => { around[*l as usize] = open.clone(); place[*l as usize].0 = i; inside[i] = open.last().copied(); open.push(*l as usize); continue }
            Op::End(l) => { place[*l as usize].1 = i; open.pop(); }
            _ => {}
        }
        inside[i] = open.last().copied();
    }
    // loops around a step, outermost first
    let loops = |i: usize| inside[i].map_or(vec![], |l| { let mut a = around[l].clone(); a.push(l); a });
    let name = |k: u32| match f.ops[k as usize] {
        Op::Held(l, h) => own[l as usize][3] + h as usize,
        _ => k as usize,
    };
    // ... as step `at` reads it: of the round before, or of the last one
    let name_at = |k: u32, at: usize| {
        let Some(r) = roll else { return name(k) };
        let of = if r.holds(at) && r.moves.contains(&k) { k } else if at >= r.end() && r.after.contains(&k) { k - (r.long * r.rounds) as u32 } else { return name(k) };
        rounds + 2 + r.carried.iter().position(|c| *c == of).unwrap()
    };
    let leaf = |k: usize| f.is_leaf(k as u32);
    // where a name gets its number: numbers of the formula before all loops
    let made = |k: usize| if k >= rounds { roll.unwrap().from } else if k < many {
        if row.is_some_and(|r| r.early.contains(&k)) { row.unwrap().ways[0].0 } else if leaf(k) { loops(k).first().map_or(k, |l| place[*l].0) } else { k }
    } else { place[own.iter().rposition(|o| o[0] <= k).unwrap()].0 };
    let mut last = vec![0; names];
    let read = |last: &mut Vec<usize>, k: usize, at: usize| {
        // what comes from outside of a loop is needed again in its next round
        let from = made(k);
        let until = loops(at).iter().map(|l| place[*l]).find(|p| p.0 >= from).map_or(at, |p| p.1.max(at));
        let until = match roll { Some(r) if r.holds(at) && (k >= rounds || k < r.from) => until.max(once), _ => until };
        last[k] = last[k].max(until);
    };
    for (i, op) in f.ops.iter().enumerate() {
        if skips(i) { continue }
        if let Some(r) = row {
            for (_, q, _, sure) in r.ways.iter().filter(|w| w.0 == i) {
                for r in [Some(q), Some(sure).filter(|s| !f.is_leaf(**s))].into_iter().flatten() {
                    let k = name_at(*r, i);
                    read(&mut last, k, i);
                    last[k] = last[k].max(i + 1);
                }
            }
            if i == r.root { read(&mut last, name_at(r.rest, i), i) }
            if r.is_way(i as u32) { continue }
        }
        op.parts(&mut |p| read(&mut last, name_at(p, i), i));
        match op {
            Op::Row(_, level) if *level > 0 => read(&mut last, own[loops(i)[*level as usize - 1]][2], i),
            Op::Round(l) => read(&mut last, own[*l as usize][1], i),
            Op::Begin(l) => {
                let it = &f.loops[*l as usize];
                it.held.iter().for_each(|h| read(&mut last, name_at(h.0, i), i));
                if let Some(u) = it.until { let u = name_at(u, i); read(&mut last, u, i); let end = place[*l as usize].1; last[u] = last[u].max(end) }
                if let Some(o) = around[*l as usize].last() { read(&mut last, own[*o][2], i) }
            }
            Op::End(l) => {
                let it = &f.loops[*l as usize];
                it.held.iter().for_each(|h| read(&mut last, name_at(h.1, i), i));
                (own[*l as usize][0]..own[*l as usize][3] + it.held.len()).for_each(|k| last[k] = last[k].max(i));
            }
            _ => {}
        }
    }
    f.outs.iter().for_each(|&o| last[name_at(o, many)] = many);
    if let Some(r) = roll {
        for (k, c) in r.carried.iter().enumerate() {
            read(&mut last, name(*c), r.from);
            let next = *c as usize + r.long;
            for k in [next, rounds + 2 + k] { last[k] = last[k].max(once) }
        }
        (rounds..rounds + 2).for_each(|k| last[k] = once);
    }

    let mut out: Vec<u32> = vec![];
    // which words name a number of `written`
    let (mut written, mut names_one): (Vec<u64>, Vec<usize>) = (vec![], vec![]);
    let word = |op: u32, to: u32, a: u32, b: u32| (op << 18) | (to << 12) | (a << 6) | b;
    let named = |op: u32, to: u32, k: usize| (op << 18) | (to << 12) | k as u32;
    let mut rooms = Rooms { free: (3..ROOM as u32).rev().collect(), of: vec![None; names], last };
    let (tables, counts) = (f.given.len(), f.given.len() + 2 * f.tables.len());
    // always nothing: which round of all the first loop counts from
    let mut nothing: Option<u32> = None;
    let mut open: Vec<usize> = vec![];
    let mut tops = vec![(0, 0); f.loops.len()];
    let number = |out: &mut Vec<u32>, written: &mut Vec<u64>, names_one: &mut Vec<usize>, to: u32, bits: u64| {
        let k = written.iter().position(|w| *w == bits).unwrap_or_else(|| { written.push(bits); written.len() - 1 });
        names_one.push(out.len());
        out.push(named(2, to, k));
    };
    // what comes out of the row of choices, and the words that say where it ends
    let (mut chosen, mut ends): (Option<u32>, Vec<usize>) = (None, vec![]);
    let mut top = 0;
    for (i, op) in f.ops.iter().enumerate() {
        for (nth, (before, q, not, sure)) in row.iter().flat_map(|r| r.ways.iter().enumerate()).filter(|w| w.1.0 + 1 == i && !skips(w.1.0)) {
            let step = roll.filter(|r| r.holds(*before)).and_then(|r| r.steps.iter().find(|s| s.0 == nth)).map_or(0, |s| s.1);
            let to = match chosen { Some(c) => c, None => { let c = rooms.free.pop()?; chosen = Some(c); c } };
            let (q, late) = (rooms.of[name_at(*q, *before)]?, *not as u32);
            match f.ops[*sure as usize] {
                Op::Const(bits) => {
                    let k = written.iter().position(|w| *w == bits).unwrap_or_else(|| { written.push(bits); written.len() - 1 });
                    names_one.push(out.len() + 1);
                    out.extend([word(40 + late, to, q, 0), k as u32, 0]);
                }
                Op::Given(g) if step != 0 => out.extend([word(42, to, rooms.of[rounds]?, 0), g, step as u32, word(38 + late, to, q, to), 0]),
                Op::Given(g) => out.extend([named(3, to, g as usize), word(38 + late, to, q, to), 0]),
                Op::Row(..) => return None,
                _ => out.extend([word(38 + late, to, q, rooms.of[name_at(*sure, *before)]?), 0]),
            }
            ends.push(out.len() - 1);
        }
        if let Some(r) = roll.filter(|r| i == r.from) {
            // (what stands right before them may be read here for the last time)
            for (k, c) in r.carried.iter().enumerate() {
                let from = rooms.of[name(*c)]?;
                let to = rooms.take(rounds + 2 + k)?;
                out.push(word(4, to, from, 0));
            }
            let (now, all) = (rooms.take(rounds)?, rooms.take(rounds + 1)?);
            number(&mut out, &mut written, &mut names_one, now, 0);
            number(&mut out, &mut written, &mut names_one, all, (r.rounds as f64).to_bits());
            top = out.len() as u32;
        }
        if let Some(r) = roll.filter(|_| i == once) {
            for (k, c) in r.carried.iter().enumerate() {
                out.push(word(4, rooms.of[rounds + 2 + k]?, rooms.of[*c as usize + r.long]?, 0));
            }
            out.extend([word(33, rooms.of[rounds]?, 0, rooms.of[rounds + 1]?), top]);
            rooms.leave(i);
        }
        if skips(i) { continue }
        if let Some(r) = row.filter(|r| i > r.ways[0].0 && r.is_way(i as u32)) {
            if i == r.root {
                let from = rooms.of[name_at(r.rest, i)]?;
                out.push(word(4, chosen?, from, 0));
                ends.iter().for_each(|&k| out[k] = out.len() as u32);
                rooms.of[i] = chosen;
            }
            rooms.leave(i);
            continue;
        }
        // numbers of the formula that are read in this loop, before it
        let first = if matches!(op, Op::Begin(_)) && open.is_empty() { let Op::Begin(l) = op else { unreachable!() }; i..place[*l as usize].1 } else if open.is_empty() && leaf(i) { i..i + 1 } else { 0..0 };
        let early = row.filter(|r| i == r.ways[0].0).map_or(vec![], |r| r.early.clone());
        for k in first.filter(|k| leaf(*k)).chain(early) {
            if rooms.last[k] == 0 || rooms.of[k].is_some() { continue }
            let to = rooms.take(k)?;
            match f.ops[k] {
                Op::Const(bits) => number(&mut out, &mut written, &mut names_one, to, bits),
                Op::Given(g) if roll.is_some_and(|r| r.numbers.iter().any(|n| n.0 == k && n.1 != 0)) => {
                    let step = roll.unwrap().numbers.iter().find(|n| n.0 == k).unwrap().1;
                    out.extend([word(42, to, rooms.of[rounds]?, 0), g, step as u32]);
                }
                Op::Given(g) => out.push(named(3, to, g as usize)),
                Op::Row(t, _) => {
                    let none = match nothing { Some(n) => n, None => { let n = rooms.free.pop()?; number(&mut out, &mut written, &mut names_one, n, 0); nothing = Some(n); n } };
                    out.extend([word(35, to, none, 0), (tables + 2 * t as usize) as u32]);
                }
                _ => unreachable!(),
            }
        }
        if leaf(i) {
            continue;
        }
        let at = |rooms: &Rooms, k: u32| rooms.of[name_at(k, i)];
        match *op {
            Op::Var(k) => { rooms.of[i] = Some(k.min(2)); continue }
            Op::Held(..) => continue,
            Op::Begin(l) => {
                let l = l as usize;
                let it = &f.loops[l];
                let outer = match open.last() {
                    Some(o) => rooms.of[own[*o][2]]?,
                    None => match nothing { Some(n) => n, None => { let n = rooms.free.pop()?; number(&mut out, &mut written, &mut names_one, n, 0); nothing = Some(n); n } },
                };
                let zero = match nothing { Some(n) => n, None => return None };
                for (k, h) in it.held.iter().enumerate() {
                    let from = at(&rooms, h.0)?;
                    let to = rooms.take(own[l][3] + k)?;
                    out.push(word(4, to, from, 0));
                }
                let (c, n, all) = (rooms.take(own[l][0])?, rooms.take(own[l][1])?, rooms.take(own[l][2])?);
                match it.until {
                    None => out.extend([word(30, c, outer, 0), (counts + 2 * l) as u32]),
                    Some(u) => out.extend([word(31, c, at(&rooms, u)?, 0), word(4, all, outer, 0)]),
                }
                out.push(word(4, n, zero, 0));
                tops[l].0 = out.len() + 1;
                out.extend([word(32, 0, n, c), 0]);
                tops[l].1 = out.len();
                if it.until.is_none() { out.extend([word(34, all, outer, n), (counts + 2 * l + 1) as u32]) }
                open.push(l);
                rooms.leave(i);
                continue;
            }
            Op::End(l) => {
                let l = l as usize;
                let it = &f.loops[l];
                let to: Vec<u32> = (0..it.held.len()).map(|k| rooms.of[own[l][3] + k]).collect::<Option<_>>()?;
                let mut from: Vec<u32> = it.held.iter().map(|h| at(&rooms, h.1)).collect::<Option<_>>()?;
                // one that another needs as it was
                let mut lent = vec![];
                for k in 0..to.len() {
                    if from[k] != to[k] && to[..k].contains(&from[k]) {
                        let spare = rooms.free.pop()?;
                        out.push(word(4, spare, from[k], 0));
                        from[k] = spare;
                        lent.push(spare);
                    }
                }
                (0..to.len()).filter(|&k| from[k] != to[k]).for_each(|k| out.push(word(4, to[k], from[k], 0)));
                rooms.free.extend(lent);
                out.extend([word(33, rooms.of[own[l][1]]?, 0, rooms.of[own[l][0]]?), tops[l].1 as u32]);
                out[tops[l].0] = out.len() as u32;
                if let Some(u) = it.until {
                    let u = at(&rooms, u)?;
                    to.iter().for_each(|h| out.push(word(37, *h, u, 0)));
                }
                open.pop();
                rooms.leave(i);
                continue;
            }
            _ => {}
        }
        if rooms.last[i] == 0 {
            // nobody reads it
            continue;
        }
        let zero = |k: u32| matches!(f.ops[k as usize], Op::Const(b) if f64::from_bits(b) == 0.0);
        // (its operation, or 63 and which of the rarer ones; what it reads; the third)
        let (code, kind, a, b, third) = match *op {
            Op::Row(t, level) => { let r = rooms.of[own[open[level as usize - 1]][2]]?; let to = { rooms.leave(i); rooms.take(i)? }; out.extend([word(35, to, r, 0), (tables + 2 * t as usize) as u32]); continue }
            Op::Pick(t, a) => { let a = at(&rooms, a)?; rooms.leave(i); let to = rooms.take(i)?; out.extend([word(36, to, a, 0), (tables + 2 * t as usize) as u32]); continue }
            Op::Round(l) => (4, 0, rooms.of[own[l as usize][1]]?, 0, None),
            Op::Un(u, a) => {
                let (code, kind) = match u {
                    Un::Neg => (9, 0), Un::Abs => (10, 0), Un::Floor => (11, 0), Un::Sqrt => (12, 0), Un::Sin => (13, 0), Un::Cos => (14, 0), Un::Exp => (15, 0), Un::Ln => (16, 0),
                    u => (63, rarer(match u {
                        Un::Ceil => "ceil(x)", Un::Round => "nearest(x)", Un::Sign => "direction(x)", Un::Log => "ln(x) * 0.4342944819032518", Un::Tan => "tangent(x)", Un::Arcsin => "arcsine(x)",
                        Un::Arccos => "arccosine(x)", Un::Arctan => "angle(x)", Un::Sinh => "sinus_h(x)", Un::Cosh => "cosinus_h(x)", Un::Tanh => "tangent_h(x)", Un::Csc => "quotient(1.0, sine(x))",
                        Un::Sec => "quotient(1.0, cosine(x))", Un::Cot => "quotient(cosine(x), sine(x))", _ => "factorial(x)",
                    })),
                };
                (code, kind, at(&rooms, a)?, 0, None)
            }
            Op::Bin(Bin::Mul, a, b) if zero(a) || zero(b) => (28, 0, at(&rooms, if zero(a) { b } else { a })?, 0, None),
            Op::Bin(Bin::Div, a, b) if zero(a) => (29, 0, at(&rooms, b)?, 0, None),
            Op::Bin(o, a, b) => {
                let (code, kind) = match o {
                    Bin::Add => (5, 0), Bin::Sub => (6, 0), Bin::Mul => (7, 0), Bin::Div => (8, 0),
                    o => (63, rarer(match o {
                        Bin::LogBase => "quotient(ln(x), ln(y))", Bin::Min => "smaller(x, y)", Bin::Max => "larger(x, y)", Bin::Mod => "rest(x, y)", Bin::Arctan2 => "angle2(x, y)",
                        Bin::Gcd => "divisor(x, y)", Bin::Lcm => "multiple(x, y)", Bin::RoundTo => "nearest_to(x, y)", _ => return None,
                    })),
                };
                (code, kind, at(&rooms, a)?, at(&rooms, b)?, None)
            }
            Op::Long(a, b) => (19, 0, at(&rooms, a)?, at(&rooms, b)?, None),
            Op::Whole(a, 2) => (7, 0, at(&rooms, a)?, at(&rooms, a)?, None),
            Op::Whole(a, n) => {
                let a = at(&rooms, a)?;
                let k = rooms.free.pop()?;
                number(&mut out, &mut written, &mut names_one, k, (n as f64).to_bits());
                rooms.leave(i);
                let to = rooms.take(i)?;
                out.push(word(if n < 0 { 18 } else { 17 }, to, a, k));
                rooms.free.push(k);
                continue;
            }
            Op::Power(a, b, Root::Even) => (27, 0, at(&rooms, a)?, at(&rooms, b)?, None),
            Op::Power(a, b, how) => (63, rarer(if how == Root::Opposite { "odd_root(x, y, true)" } else { "odd_root(x, y, false)" }), at(&rooms, a)?, at(&rooms, b)?, None),
            Op::Extra(k, n, all) => {
                let called = crate::extra::ALL[k as usize].name;
                let k = crate::shade::OF_EXTRA.iter().position(|e| e.0 == called && e.1 == n)?;
                let of = |j: usize| if j < n as usize { at(&rooms, all[j]) } else { Some(0) };
                (63, (RARER.len() + k) as u32, of(0)?, of(1)?, if n > 2 { Some(of(2)?) } else { None })
            }
            Op::Test(o, a, b) => {
                let (a, b) = (at(&rooms, a)?, at(&rooms, b)?);
                match o { Cmp::Eq => (22, 0, a, b, None), Cmp::Lt => (20, 0, a, b, None), Cmp::Gt => (20, 0, b, a, None), Cmp::Le => (21, 0, a, b, None), Cmp::Ge => (21, 0, b, a, None) }
            }
            Op::And(a, b) => (23, 0, at(&rooms, a)?, at(&rooms, b)?, None),
            Op::Or(a, b) => (24, 0, at(&rooms, a)?, at(&rooms, b)?, None),
            Op::Choose(q, a, b) => (26, 0, at(&rooms, a)?, at(&rooms, b)?, Some(at(&rooms, q)?)),
            _ => return None,
        };
        rooms.leave(i);
        let to = rooms.take(i)?;
        if let Some(z) = third { out.push(word(25, 0, z, 0)) }
        out.push(word(code, to, a, b));
        if code == 63 { out.push(kind) }
    }
    let is_test = |r: u32| matches!(f.ops[r as usize], Op::Test(..) | Op::And(..) | Op::Or(..));
    match f.outs[..] {
        [a] if !is_test(a) => out.push(word(0, 0, rooms.of[name_at(a, many)]?, 0)),
        [a, b] => out.push(word(1, 0, rooms.of[name_at(a, many)]?, rooms.of[name_at(b, many)]?)),
        _ => return None,
    }
    let behind = out.len();
    if behind + written.len() > MOST {
        return None;
    }
    if twofold {
        if behind + 2 * written.len() > MOST {
            return None;
        }
        // (its number is what the word ends with)
        names_one.iter().for_each(|&k| out[k] += behind as u32 + (out[k] & (MOST as u32 - 1)));
        out.extend(written.iter().flat_map(|b| crate::twofold::parts(f64::from_bits(*b)).map(f32::to_bits)));
        return Some(out);
    }
    names_one.iter().for_each(|&k| out[k] += behind as u32);
    out.extend(written.iter().map(|b| (f64::from_bits(*b) as f32).to_bits()));
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_program_is_right() {
        crate::areas::check(&super::text());
    }
}
