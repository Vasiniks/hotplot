//! A recursion is written out step by step (flat.rs): 200 rounds of a fractal are 200 times the same few steps, and a driver compiles each of them. Here
//! such rounds are found again, so that they can be written for the card as one loop.
use crate::flat::{Flat, Leaves, Op, Ref};

/// so many steps a round has at most, and so many have to be saved
const LONGEST: usize = 512;
const LEAST: usize = 48;
/// what goes from round to round has the name it has before the loop, that much further
pub const FAR: u32 = 1_000_000;

/// Steps `from..from + long` are one round, and there are `rounds` of them.
#[derive(Debug, PartialEq)]
pub struct Rolled {
    pub from: usize,
    pub long: usize,
    pub rounds: usize,
    /// steps of the round before the first that a round reads from the one before it
    pub moves: Vec<u32>,
    /// ... with those of which the last one is read after the loop
    pub carried: Vec<u32>,
    /// the steps that are read then
    pub after: Vec<u32>,
    /// for each way out in the first round: how much further the number that it gives stands in the next
    pub steps: Vec<(usize, i32)>,
    /// the same for the numbers that a round reads
    pub numbers: Vec<(usize, i32)>,
}
impl Rolled {
    pub fn end(&self) -> usize { self.from + self.long * self.rounds }
    /// steps that are written once
    pub fn saves(&self) -> usize { self.long * (self.rounds - 1) }
    /// a step as it is written in the loop
    pub fn name(&self, r: Ref) -> Ref { if self.moves.contains(&r) { r + FAR } else { r } }

    /// `row`: choices that are left as soon as one is certain
    pub fn of(f: &Flat, row: Option<&Leaves>) -> Option<Rolled> {
        let many = f.ops.len();
        if many < 2 * LEAST { return None }
        let mut deep = 0;
        // steps that are no part of a round: loops, and what is written elsewhere
        let out: Vec<bool> = f.ops.iter().enumerate().map(|(i, op)| {
            match op { Op::Begin(_) => deep += 1, Op::End(_) => { deep -= 1; return true } _ => {} }
            deep > 0 || f.is_leaf(i as u32) && !matches!(op, Op::Given(_)) || row.is_some_and(|l| i <= l.ways[0].0 || i > l.ways[0].0 && i <= l.root && (l.early.contains(&i) || l.is_way(i as u32)))
        }).collect();
        // the same step a round later
        let same = |i: usize, long: usize| {
            let j = i + long;
            if j >= many || out[i] || out[j] { return false }
            if let (Op::Given(_), Op::Given(_)) = (f.ops[i], f.ops[j]) { return true }
            let (mut a, mut b) = ([0; 3], [0; 3]);
            let (mut n, mut m) = (0, 0);
            f.ops[i].parts(&mut |r| { a[n] = r; n += 1 });
            f.ops[j].parts(&mut |r| { b[m] = r; m += 1 });
            n == m && f.ops[i].renamed(|_| 0) == f.ops[j].renamed(|_| 0) && (0..n).all(|k| a[k] == b[k] || a[k] + long as u32 == b[k])
        };
        [many / 2, many / 3, many / 4, many * 2 / 3].into_iter().find_map(|at| (1..=LONGEST.min(many / 4)).filter(|&long| same(at, long)).find_map(|long| {
            let first = (0..at).rev().take_while(|&i| same(i, long)).last().unwrap_or(at);
            let last = (at..many).take_while(|&i| same(i, long)).last()?;
            if last - first < 2 * long { return None }
            // where a round begins best: there the least goes from one to the next
            (first.max(long)..(first.max(long) + long).min(last)).filter_map(|from| Rolled::at(f, row, from, long, (last + 1 + long - from) / long)).min_by_key(|r| (r.carried.len(), r.from))
        }))
    }
    fn at(f: &Flat, row: Option<&Leaves>, from: usize, long: usize, rounds: usize) -> Option<Rolled> {
        if rounds < 4 || long * (rounds - 1) < LEAST { return None }
        let end = from + long * rounds;
        let (mut moves, mut fixed) = (vec![], vec![]);
        let mut fine = true;
        // what a round reads: something of its own, of the one before it, or what was there before all of them
        let mut read = |a: Ref, b: Ref| {
            let own = a as usize >= from;
            if a == b { if own { fine = false } else { fixed.push(a) } }
            else if !own { if a as usize + long >= from { moves.push(a) } else { fine = false } }
        };
        let mut numbers = vec![];
        for i in from..from + long {
            if let Op::Given(a) = f.ops[i] {
                let of = |r: usize| match f.ops[i + r * long] { Op::Given(k) => k as i32 - a as i32, _ => i32::MAX };
                let step = of(1);
                if (2..rounds).any(|r| of(r) != step * r as i32) { return None }
                numbers.push((i, step));
                continue;
            }
            let mut b = vec![];
            f.ops[i + long].parts(&mut |r| b.push(r));
            let mut b = b.into_iter();
            f.ops[i].parts(&mut |a| read(a, b.next().unwrap()));
        }
        // the ways out are the same in each round, and what they give stands in a row
        let mut steps = vec![];
        if let Some(l) = row {
            let ways: Vec<_> = l.ways.iter().enumerate().filter(|w| (from..end).contains(&w.1.0)).collect();
            if ways.len() % rounds != 0 { return None }
            let each = ways.len() / rounds;
            for k in 0..each {
                let (nth, w) = ways[k];
                let next = ways[k + each].1;
                let step = match (f.ops[w.3 as usize], f.ops[next.3 as usize]) {
                    (Op::Given(a), Op::Given(b)) => b as i32 - a as i32,
                    (a, b) if a == b && f.is_leaf(w.3) => 0,
                    _ => { if f.is_leaf(w.3) { return None } read(w.3, next.3); 0 }
                };
                read(w.1, next.1);
                for r in 1..rounds {
                    let (a, b) = (ways[k + (r - 1) * each].1, ways[k + r * each].1);
                    let gives = match (f.ops[a.3 as usize], f.ops[b.3 as usize]) {
                        (Op::Given(a), Op::Given(b)) => b as i32 - a as i32 == step,
                        (x, y) if f.is_leaf(a.3) => x == y,
                        _ => b.3 - a.3 == next.3 - w.3,
                    };
                    if a.0 + long != b.0 || a.2 != b.2 || b.1.wrapping_sub(a.1) != next.1.wrapping_sub(w.1) || !gives { return None }
                }
                steps.push((nth, step));
            }
        }
        if !fine || moves.iter().any(|m| fixed.contains(m)) { return None }
        // what is read later is of the last round
        let mut after = vec![];
        let mut late = |r: Ref| if (from..end).contains(&(r as usize)) { after.push(r) };
        f.ops[end..].iter().enumerate().filter(|(k, _)| !row.is_some_and(|l| l.is_way((k + end) as u32))).for_each(|(_, op)| op.parts(&mut late));
        f.outs.iter().for_each(|o| late(*o));
        f.loops.iter().for_each(|l| { l.held.iter().for_each(|h| { late(h.0); late(h.1) }); l.until.iter().for_each(|u| late(*u)) });
        if let Some(l) = row {
            late(l.rest);
            l.ways.iter().filter(|w| w.0 >= end).for_each(|w| { late(w.1); if !f.is_leaf(w.3) { late(w.3) } });
        }
        for all in [&mut moves, &mut after] { all.sort(); all.dedup() }
        if after.iter().any(|&a| (a as usize) < end - long) { return None }
        let mut carried: Vec<u32> = moves.iter().copied().chain(after.iter().map(|a| a - (long * rounds) as u32)).collect();
        carried.sort();
        carried.dedup();
        Some(Rolled { from, long, rounds, moves, carried, after, steps, numbers })
    }
    /// the round that is written
    pub fn holds(&self, i: usize) -> bool { (self.from..self.from + self.long).contains(&i) }
    /// ... and those that aren't
    pub fn skips(&self, i: usize) -> bool { (self.from + self.long..self.end()).contains(&i) }
    /// step `i` of the first round as it is so many rounds later
    #[cfg(test)]
    pub fn later(&self, f: &Flat, i: usize, round: usize) -> Op {
        let far = (round * self.long) as u32;
        match f.ops[i] {
            Op::Given(k) => Op::Given((k as i32 + self.numbers.iter().find(|n| n.0 == i).unwrap().1 * round as i32) as u32),
            op => op.renamed(|a| if a as usize >= self.from || self.moves.contains(&a) { a + far } else { a }),
        }
    }
    /// a number that is another one in each round. `number`: how one is read
    pub fn number(&self, i: usize, op: &Op, number: &str) -> Option<String> {
        let (Op::Given(k), Some((_, step))) = (op, self.numbers.iter().find(|n| n.0 == i)) else { return None };
        Some(format!("{number}(area.base + {k} + {step} * k{})", self.from))
    }
    /// what stands before the first round
    pub fn begins(&self) -> String {
        let Rolled { from, rounds, .. } = self;
        let held: String = self.carried.iter().map(|c| format!("var v{} = v{c};\n", c + FAR)).collect();
        let found = if self.steps.is_empty() { String::new() } else { format!("var found{from} = false;\n") };
        format!("{held}{found}for (var k{from} = 0; k{from} < {rounds}; k{from}++) {{\n")
    }
    /// ... and after it
    pub fn ends(&self) -> String {
        let next: String = self.carried.iter().map(|c| format!("v{} = v{};\n", c + FAR, c + self.long as u32)).collect();
        let left = if self.steps.is_empty() { String::new() } else { format!("if (found{}) {{ break; }}\n", self.from) };
        let last: String = self.after.iter().map(|a| format!("let v{a} = v{};\n", a - (self.long * self.rounds) as u32 + FAR)).collect();
        format!("{next}}}\n{left}{last}")
    }
}

/// The ways out of a row of choices behind step `i`. `leaf`: how a number of the formula is written, `number`: how one is read.
pub fn ways(f: &Flat, l: &Leaves, roll: Option<&Rolled>, i: usize, number: &str, leaf: impl Fn(&Op) -> String) -> String {
    let roll = roll.filter(|r| r.holds(i));
    let name = |a: Ref| format!("v{}", roll.map_or(a, |r| r.name(a)));
    l.ways.iter().enumerate().filter(|w| w.1.0 == i).map(|(nth, (_, q, not, sure))| {
        let gives = match (f.ops[*sure as usize], roll) {
            (Op::Given(k), Some(r)) => { let step = r.steps.iter().find(|s| s.0 == nth).map_or(0, |s| s.1); format!("{number}(area.base + {k} + {step} * k{})", r.from) }
            (op, _) if f.is_leaf(*sure) => leaf(&op),
            _ => name(*sure),
        };
        let found = roll.map_or(String::new(), |r| format!("found{} = true; ", r.from));
        format!("if ({}{}) {{ c{} = {gives}; {found}break; }}\n", if *not { "!" } else { "" }, name(*q), l.root)
    }).collect()
}
/// Numbers of the formula that only the ways out of such a row read: they are written there.
pub fn unread(f: &Flat, l: &Leaves) -> Vec<bool> {
    let mut only: Vec<bool> = (0..f.ops.len()).map(|i| i > l.ways[0].0 && i < l.root && f.is_leaf(i as u32)).collect();
    let mut read = |r: Ref| only[r as usize] = false;
    f.ops.iter().enumerate().filter(|(i, _)| !l.is_way(*i as u32)).for_each(|(_, op)| op.parts(&mut read));
    f.outs.iter().for_each(|o| read(*o));
    read(l.rest);
    f.loops.iter().for_each(|l| { l.held.iter().for_each(|h| { read(h.0); read(h.1) }); l.until.iter().for_each(|u| read(*u)) });
    only
}
