//! A picture that was chosen: its handles, and what moving one of them writes. The rules, watched in Desmos, stand in docs/engine/paper.md.
use crate::frame::{short, What};
use crate::graph::{names_in_order, Graph, Kind};
use crate::num::{Num, ZERO};
use crate::parse::{Ast, Name, Op};
use crate::print::{latex, literal_or_float};
use crate::value::Val;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// A handle: to the side and up from the middle, -1, 0 or 1 each, on a picture that is neither mirrored nor turned
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grip {
    pub item: usize,
    pub side: [f64; 2],
}

/// how large the dot of a handle is; the disc around it three times as large
pub const DOT: f64 = 4.6;

/// a formula that became another one: of which item, under which key of its JSON
pub type Rewritten = (usize, &'static str, String);

/// The name a dragged number writes. It is that name itself (true), or a multiple of it with something added.
pub type Mover = (Name, bool);

/// what a number that is dragged writes
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// itself: it stands there as it was typed
    Typed,
    Name(Mover),
    Fixed,
}

const SIZES: [&str; 2] = ["width", "height"];
/// Desmos finds the two sides of a corner to this part of a pixel along the diagonal
const FINE: f64 = 0.14;

/// a number of digits, and not pi
pub fn is_typed(a: &Ast) -> bool {
    use std::f64::consts::{E, PI, TAU};
    match a {
        Ast::Num(n) => ![PI, E, TAU].contains(&n.v()) && n.v().is_finite(),
        Ast::Neg(a) => matches!(**a, Ast::Num(_)) && is_typed(a),
        _ => false,
    }
}

impl Graph {
    /// the topmost picture at a place that isn't one of those `without`
    pub fn picture_at(&mut self, x: f64, y: f64, without: &[usize]) -> Option<usize> {
        self.order().into_iter().rev().filter(|i| !without.contains(i)).find(|&i| {
            self.show(i);
            matches!(self.shown[i].as_ref().map(|s| &s.what), Some(What::Pictures(places, mask)) if places.iter().any(|p| crate::frame::covers(p, mask.of(p.index), x, y)))
        })
    }

    /// The handles of a picture and where they are, in the order they are drawn. One that is made of lists has none.
    pub fn grips(&mut self, i: usize) -> Vec<(Grip, [f64; 2])> {
        if self.items.get(i).is_none_or(|e| e.kind != Kind::Image) {
            return vec![];
        }
        self.show(i);
        let Some(What::Pictures(places, _)) = self.shown[i].as_ref().map(|s| &s.what) else { return vec![] };
        let p = places[0];
        if self.items[i].parts.iter().any(|&(part, d)| part != "click" && self.defs[d as usize].ty.is_list()) {
            return vec![];
        }
        let (center, sizes) = self.ways(i);
        let [across, up] = sizes.map(|w| w != Way::Fixed);
        let (s, c) = p.angle.sin_cos();
        let mut all = vec![];
        for x in [-1.0, 0.0, 1.0] {
            for y in [-1.0, 0.0, 1.0] {
                if match (x != 0.0, y != 0.0) { (false, false) => center != [Way::Fixed; 2], (a, b) => (!a || across) && (!b || up) } {
                    let (u, v) = (x * p.width / 2.0, y * p.height / 2.0);
                    all.push((Grip { item: i, side: [x, y] }, [p.x + u * c - v * s, p.y + u * s + v * c]));
                }
            }
        }
        all
    }

    /// What the two coordinates of the middle write, and the two sizes. A name moves one thing only: x before y, the middle before the sizes.
    fn ways(&self, i: usize) -> ([Way; 2], [Way; 2]) {
        let mut taken = vec![];
        let center = match self.part(i, "center") {
            Some(d) => self.point_ways(d, &mut taken),
            None => [Way::Typed; 2],
        };
        let sizes = SIZES.map(|s| match self.part(i, s) {
            Some(d) => match self.defs[d as usize].ast.clone() { Some(a) => self.way(&a, &mut taken), None => Way::Fixed },
            None => Way::Typed,
        });
        (center, sizes)
    }
    /// (A name of a point has none here: that point is taken hold of itself, if it is shown.)
    fn point_ways(&self, d: Name, taken: &mut Vec<Name>) -> [Way; 2] {
        match self.defs[d as usize].ast.as_deref() {
            Some(Ast::Group(l)) if l.len() == 2 => self.both_ways(l, [true; 2], taken),
            _ => [Way::Fixed; 2],
        }
    }
    /// The two coordinates of a point; `may`: which of them may change. One number can't obey both: when the second coordinate hangs on what the
    /// first one changes, or the other way round, the second stays.
    pub fn both_ways(&self, l: &[Ast], may: [bool; 2], taken: &mut Vec<Name>) -> [Way; 2] {
        let x = if may[0] { self.way(&l[0], taken) } else { Way::Fixed };
        let y = if may[1] { self.way(&l[1], &mut taken.clone()) } else { Way::Fixed };
        let hangs = |a: &Ast, w: Way| matches!(w, Way::Name(m) if self.reads(a, vec![], m.0, &mut HashSet::new()));
        if y != Way::Fixed && (hangs(&l[1], x) || x != Way::Fixed && hangs(&l[0], y)) {
            return [x, Way::Fixed];
        }
        if let Way::Name(m) = y { taken.push(m.0) }
        [x, y]
    }
    pub fn way(&self, a: &Ast, taken: &mut Vec<Name>) -> Way {
        if is_typed(a) {
            return Way::Typed;
        }
        match self.mover(a, taken) {
            Some(m) => { taken.push(m.0); Way::Name(m) }
            None => Way::Fixed,
        }
    }
    /// The number that a drag changes: of all in the formula the last one it is a multiple of, with something added.
    pub fn mover(&self, a: &Ast, taken: &[Name]) -> Option<Mover> {
        if let Ast::Name(n) = a {
            return (self.plain_number(*n) && !taken.contains(n)).then_some((*n, true));
        }
        let mut names = vec![];
        names_in_order(a, &mut vec![], &mut |n| if !names.contains(&n) { names.push(n) });
        names.into_iter().rev().find(|n| self.plain_number(*n) && !taken.contains(n) && self.straight(a, *n, &mut HashMap::new()) == Some(true)).map(|n| (n, false))
    }
    /// Some(false): n isn't in it; Some(true): it grows by the same wherever n is; None: neither. `known`: the same of other definitions
    fn straight(&self, a: &Ast, n: Name, known: &mut HashMap<Name, Option<bool>>) -> Option<bool> {
        let mut of = |a: &Ast| self.straight(a, n, known);
        match a {
            Ast::Num(_) => Some(false),
            Ast::Name(m) if *m == n => Some(true),
            Ast::Name(m) => {
                let d = self.defs.get(*m as usize)?;
                if d.fixed || d.item == usize::MAX || self.plain_number(*m) {
                    return Some(false);
                }
                if d.params.is_some() {
                    return None;
                }
                if let Some(k) = known.get(m) {
                    return *k;
                }
                // (one that hangs on itself: neither)
                known.insert(*m, None);
                let k = self.straight(d.ast.as_deref()?, n, known);
                known.insert(*m, k);
                k
            }
            Ast::Neg(a) => of(a),
            Ast::Group(l) if l.len() == 1 => of(&l[0]),
            Ast::Op(op, a, b) => match (op, of(a)?, of(b)?) {
                (Op::Add | Op::Sub, a, b) => Some(a || b),
                (Op::Mul | Op::Beside, true, true) => None,
                (Op::Mul | Op::Beside, a, b) => Some(a || b),
                (Op::Div, a, false) => Some(a),
                (Op::Pow, a, false) if !a || matches!(**b, Ast::Num(k) if k.v() == 1.0) => Some(a),
                (Op::Of, false, false) => Some(false),
                _ => None,
            },
            Ast::When(cases, other) => {
                let mut any = false;
                for (when, then) in cases {
                    if of(when)? {
                        return None;
                    }
                    any |= match then { Some(a) => of(a)?, None => false };
                }
                Some(match other { Some(a) => of(a)?, None => false } || any)
            }
            Ast::Compare(l, _) => l.iter().map(&mut of).collect::<Option<Vec<_>>>().filter(|l| !l.contains(&true)).map(|_| false),
            // whatever else it is: fine as long as n has no part in it
            a => (!self.reads(a, vec![], n, &mut HashSet::new())).then_some(false),
        }
    }
    /// does a formula hang on n, itself or through others?
    fn reads(&self, a: &Ast, mut bound: Vec<Name>, n: Name, seen: &mut HashSet<Name>) -> bool {
        let mut names = vec![];
        names_in_order(a, &mut bound, &mut |m| names.push(m));
        names.into_iter().any(|m| {
            m == n || seen.insert(m) && self.defs.get(m as usize).filter(|d| !d.fixed).is_some_and(|d| d.ast.as_deref().is_some_and(|a| self.reads(a, d.params.clone().unwrap_or_default(), n, seen)))
        })
    }

    /// the value `n` needs so that what is asked becomes `to`, as short as `near` allows and as its slider takes it
    pub fn solve(&mut self, (n, itself): Mover, to: f64, near: f64, ask: impl Fn(&mut Graph) -> Option<f64>) -> Option<Num> {
        if itself {
            return to.is_finite().then(|| self.fitting(n, short(to, near)));
        }
        self.fresh(n);
        let old = self.defs[n as usize].val.clone();
        let was = old.num().v();
        let before = ask(self)?;
        self.write(vec![(n, Val::Num(literal_or_float(was + 1.0)))]);
        let after = ask(self);
        self.write(vec![(n, old)]);
        let grows = after? - before;
        let v = was + (to - before) / grows;
        v.is_finite().then(|| self.fitting(n, short(v, near / grows.abs())))
    }

    /// A handle goes to a place of the plane. What was typed there and stands otherwise now is given back, for the document; names are written.
    pub fn pull(&mut self, grip: Grip, to: [f64; 2]) -> Vec<Rewritten> {
        let i = grip.item;
        self.show(i);
        let Some(What::Pictures(places, _)) = self.shown.get(i).and_then(|s| s.as_ref()).map(|s| &s.what) else { return vec![] };
        let p = places[0];
        let half = self.half_pixel();
        let (center, sizes) = self.ways(i);
        if grip.side == [0.0; 2] {
            return self.put_point(i, "center", center, to, |g| match g.part_value(i, "center") {
                Some(Val::Point(p)) => Some(p.map(|n| n.v())),
                _ => None,
            });
        }
        let (mut names, mut typed) = (vec![], vec![]);
        let (s, c) = p.angle.sin_cos();
        let (dx, dy) = (to[0] - p.x, to[1] - p.y);
        // from the middle to the handle, along the sides of the picture
        let at = [(dx * c + dy * s) * grip.side[0], (dy * c - dx * s) * grip.side[1]];
        let was = [p.width, p.height];
        let (new, near) = if grip.side[0] != 0.0 && grip.side[1] != 0.0 {
            // a corner stays on its diagonal
            let long = was[0].hypot(was[1]);
            if long == 0.0 {
                return vec![];
            }
            let along = 2.0 * (at[0] * was[0] + at[1] * was[1]) / long;
            // there is no way back for a corner that is in the middle
            if (0..2).any(|k| (along * was[k] / long).abs() < half[k]) {
                return vec![];
            }
            ([0, 1].map(|k| Some(along * was[k] / long)), [0, 1].map(|k| 2.0 * half[k] * FINE * was[k].abs() / long))
        } else {
            ([0, 1].map(|k| (grip.side[k] != 0.0).then_some(2.0 * at[k])), [(c, s), (s, c)].map(|(x, y)| 2.0 * (half[0] * x.abs() + half[1] * y.abs())))
        };
        for k in 0..2 {
            let Some(v) = new[k] else { continue };
            match sizes[k] {
                Way::Typed => typed.push((i, SIZES[k], latex(&Val::Num(literal_or_float(short(v, near[k])))))),
                Way::Name(n) => names.extend(self.solve(n, v, near[k], |g| g.part_value(i, SIZES[k]).map(|v| v.num().v())).map(|v| (n.0, Val::Num(v)))),
                Way::Fixed => {}
            }
        }
        if !names.is_empty() {
            self.write(names);
        }
        for (i, key, text) in &typed {
            self.type_in(*i, key, text);
        }
        typed
    }
    /// a point goes elsewhere, each coordinate its own way; `key`: where its formula stands in the item
    pub fn put_point(&mut self, i: usize, key: &'static str, ways: [Way; 2], to: [f64; 2], ask: impl Fn(&mut Graph) -> Option<[f64; 2]>) -> Vec<Rewritten> {
        let half = self.half_pixel();
        let (mut names, mut now) = (vec![], [None; 2]);
        for k in 0..2 {
            match ways[k] {
                Way::Typed => now[k] = Some(literal_or_float(short(to[k], half[k]))),
                Way::Name(n) => names.extend(self.solve(n, to[k], half[k], |g| ask(g).map(|p| p[k])).map(|v| (n.0, Val::Num(v)))),
                Way::Fixed => {}
            }
        }
        if !names.is_empty() {
            self.write(names);
        }
        if now == [None; 2] {
            return vec![];
        }
        let text = match self.items[i].json[key].as_str() { Some(l) => with_numbers(l, now), None => Some(latex(&Val::Point(now.map(|n| n.unwrap_or(ZERO))))) };
        let Some(text) = text else { return vec![] };
        self.type_in(i, key, &text);
        vec![(i, key, text)]
    }
    pub fn half_pixel(&self) -> [f64; 2] {
        [(self.viewport[1] - self.viewport[0]) / self.size.0 / 2.0, (self.viewport[3] - self.viewport[2]) / self.size.1 / 2.0]
    }
    /// an item says something else at this key, and all that hangs on it follows
    pub fn type_in(&mut self, i: usize, key: &'static str, text: &str) {
        self.now += 1;
        self.items[i].json[key] = text.into();
        let d = if key == "latex" { self.items[i].def } else { self.part(i, key) };
        let Some(d) = d else {
            let id = self.items[i].id.clone();
            self.writing = format!("id{id}{}", crate::chance::part(key, &id));
            let d = self.add_formula(&format!("item {id} {key}"), text, i);
            self.items[i].parts.push((key, d));
            self.shown[i] = None;
            return;
        };
        let body = if key == "latex" { self.names.head(text).map_or(text, |h| h.2) } else { text };
        self.writing = format!("id{}{}", self.items[i].id, if key == "latex" { String::new() } else { crate::chance::part(key, &self.items[i].id) });
        if let Ok(a) = self.read(body) {
            self.grow();
            self.defs[d as usize].ast = Some(Rc::new(a));
            self.compiled.retain(|k, _| k.0 != d);
            self.renew(d);
        }
    }
}

/// \left(1,b\right) with other numbers in it; what isn't changed stays as it was written
pub fn with_numbers(latex: &str, now: [Option<Num>; 2]) -> Option<String> {
    let open = latex.find('(')? + 1;
    let (mut deep, mut comma, mut end) = (0, None, None);
    for (k, c) in latex.char_indices().skip_while(|p| p.0 < open) {
        match c {
            ')' if deep == 0 => { end = Some(k); break }
            '(' | '[' | '{' => deep += 1,
            ')' | ']' | '}' => deep -= 1,
            ',' if deep == 0 => comma = Some(k),
            _ => {}
        }
    }
    let (comma, end) = (comma?, end?);
    let end = if latex[..end].ends_with("\\right") { end - 6 } else { end };
    let text = |n: Option<Num>, old: &str| n.map_or(old.to_string(), |n| crate::print::latex(&Val::Num(n)));
    Some(format!("{}{},{}{}", &latex[..open], text(now[0], &latex[open..comma]), text(now[1], &latex[comma + 1..end]), &latex[end..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::num::literal;

    #[test]
    fn numbers_in_a_point() {
        let n = |s| Some(literal(s));
        assert_eq!(with_numbers("\\left(1,2\\right)", [n("1.5"), n("-2")]).unwrap(), "\\left(1.5,-2\\right)");
        assert_eq!(with_numbers("P=(f(a,b),2)", [None, n("3")]).unwrap(), "P=(f(a,b),3)");
        assert_eq!(with_numbers("\\left(1,\\frac{a}{2}\\right)", [n("0"), None]).unwrap(), "\\left(0,\\frac{a}{2}\\right)");
    }
}
