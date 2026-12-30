//! What hangs on x alone, or on y alone, is worked out once for each x and each y: the places of an area stand in rows and columns.
//! (An integral from 1 to x is the same all the way up.)
use super::*;
use std::sync::Mutex;

/// less than this is done sooner than looked up
const WORTH: f64 = 300.0;
/// longer formulas aren't looked through
const LONGEST: usize = 20_000;
/// so many values of x or y are kept
const KEPT: usize = 1 << 16;
/// the variables behind x, y and the element
const FIRST: u32 = 3;

#[derive(Default)]
struct Known {
    at: HashMap<u64, u32>,
    values: Vec<f64>,
}
struct Half {
    plan: Plan,
    var: usize,
    known: Mutex<Known>,
}
pub struct Split {
    halves: Vec<Half>,
    pub rest: Plan,
}

impl Split {
    pub fn of(flat: &Flat) -> Option<Split> {
        let n = flat.ops.len();
        let long = flat.loops.iter().any(|l| l.until.is_some());
        if n > LONGEST || !long && flat.work() < WORTH || !(0..2).any(|v| flat.ops.contains(&Op::Var(v))) {
            return None;
        }
        // the outermost loop that each step stands in: all of it hangs on whatever any of it does
        let mut home: Vec<Option<usize>> = vec![None; n];
        let (mut spans, mut open) = (vec![], 0);
        for (i, op) in flat.ops.iter().enumerate() {
            if let Op::Begin(_) = op {
                if open == 0 { spans.push((i, 0, 0u8)) }
                open += 1;
            }
            if open > 0 { home[i] = Some(spans.len() - 1) }
            if let Op::End(_) = op {
                open -= 1;
                if open == 0 { spans.last_mut().unwrap().1 = i }
            }
        }
        // bits: x, y, anything else
        let mut on = vec![0u8; n];
        let reads = |i: usize, f: &mut dyn FnMut(Ref)| match flat.ops[i] {
            Op::Begin(l) => { let l = &flat.loops[l as usize]; l.held.iter().flat_map(|h| [h.0, h.1]).chain(l.until).for_each(f) }
            op => op.parts(&mut |r| f(r)),
        };
        let mut i = 0;
        while i < n {
            let to = home[i].map_or(i, |s| spans[s].1);
            let mut all = 0;
            for k in i..=to {
                if let Op::Var(v) = flat.ops[k] { all |= 1 << v.min(2) }
                reads(k, &mut |r| if !(i..=to).contains(&(r as usize)) { all |= on[r as usize] });
            }
            on[i..=to].fill(all);
            i = to + 1;
        }
        // what others read of it
        let mut wanted: [Vec<Ref>; 2] = [vec![], vec![]];
        let mut want = |r: Ref, by: u8| {
            let own = on[r as usize];
            if (own == 1 || own == 2) && own != by && !matches!(flat.ops[r as usize], Op::Var(_)) && !wanted[own as usize - 1].contains(&r) {
                wanted[own as usize - 1].push(r);
            }
        };
        for i in 0..n {
            reads(i, &mut |r| want(r, on[i]));
        }
        flat.outs.iter().for_each(|&o| want(o, 0));
        let mut halves = vec![];
        let mut new: HashMap<Ref, Ref> = HashMap::new();
        for (var, wanted) in wanted.iter().enumerate() {
            if wanted.is_empty() || wanted.len() > 64 {
                continue;
            }
            let part = Flat { outs: wanted.clone(), ..flat.clone() }.only(&(0..wanted.len()).collect::<Vec<_>>());
            if part.work() < WORTH / 2.0 && part.loops.iter().all(|l| l.until.is_none()) {
                continue;
            }
            for r in wanted {
                new.insert(*r, new.len() as Ref);
            }
            halves.push(Half { plan: Plan::whole(part), var, known: Mutex::default() });
        }
        if halves.is_empty() {
            return None;
        }
        // the others read these like x and y
        let many = new.len() as u32;
        let name = |r: Ref, by: u8| match new.get(&r) { Some(&k) if by != on[r as usize] => k, _ => r + many };
        let mut rest = flat.clone();
        rest.ops = (0..many).map(|k| Op::Var(FIRST + k)).chain(flat.ops.iter().enumerate().map(|(i, op)| op.renamed(|r| name(r, on[i])))).collect();
        for (i, op) in flat.ops.iter().enumerate() {
            if let Op::Begin(l) = op {
                let l = &mut rest.loops[*l as usize];
                l.held.iter_mut().for_each(|h| *h = (name(h.0, on[i]), name(h.1, on[i])));
                l.until = l.until.map(|u| name(u, on[i]));
            }
        }
        rest.outs = flat.outs.iter().map(|&o| name(o, 0)).collect();
        let rest = rest.only(&(0..flat.outs.len()).collect::<Vec<_>>());
        Some(Split { halves, rest: Plan::whole(rest) })
    }

    pub fn all(&self, desk: &mut Desk, vars: &[&[f64]], out: &mut Vec<f64>) {
        let n = vars[0].len();
        let none = vec![0.0; n];
        let mut own: Vec<Vec<f64>> = vec![];
        for h in &self.halves {
            let (xs, wide, from) = (vars[h.var], h.plan.flat.outs.len(), own.len());
            own.resize(from + wide, vec![0.0; n]);
            // places whose value isn't known yet, each value once
            let (mut new, mut named, mut missing): (Vec<f64>, HashMap<u64, u32>, Vec<(usize, u32)>) = Default::default();
            {
                let known = h.known.lock().unwrap();
                for (i, x) in xs.iter().enumerate() {
                    match known.at.get(&x.to_bits()) {
                        Some(&k) => (0..wide).for_each(|w| own[from + w][i] = known.values[k as usize * wide + w]),
                        None => {
                            let k = *named.entry(x.to_bits()).or_insert_with(|| { new.push(*x); new.len() as u32 - 1 });
                            missing.push((i, k));
                        }
                    }
                }
            }
            if new.is_empty() {
                continue;
            }
            let mut values = vec![];
            // (the other variables aren't read)
            let all = vec![&new[..]; vars.len()];
            h.plan.all(&mut h.plan.desk(), &all, &mut values);
            for (i, k) in missing {
                (0..wide).for_each(|w| own[from + w][i] = values[k as usize * wide + w]);
            }
            let mut known = h.known.lock().unwrap();
            if known.at.len() > KEPT {
                *known = Known::default();
            }
            for (k, x) in new.iter().enumerate() {
                let next = known.at.len() as u32;
                if let std::collections::hash_map::Entry::Vacant(e) = known.at.entry(x.to_bits()) {
                    e.insert(next);
                    known.values.extend_from_slice(&values[k * wide..(k + 1) * wide]);
                }
            }
        }
        let mut all: Vec<&[f64]> = vars.to_vec();
        all.resize(FIRST as usize, &none);
        all.extend(own.iter().map(|o| &o[..]));
        self.rest.all(desk.rest.get_or_insert_with(|| Box::new(self.rest.desk())), &all, out);
    }
}
