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
    sums: Option<Sums>,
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
            halves.push(Half { sums: Sums::of(&part), plan: Plan::whole(part.read()), var, known: Mutex::default() });
        }
        if halves.is_empty() {
            return None;
        }
        // the others read these like x and y
        let many = new.len() as u32;
        let name = |r: Ref, by: u8| match new.get(&r) { Some(&k) if by != on[r as usize] => k, _ => r + many };
        let mut rest = Flat { areas: vec![], ..flat.clone() };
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

    /// how many integrals go on from one x to the next
    #[cfg(test)]
    pub fn goes_on(&self) -> usize {
        self.halves.iter().filter_map(|h| h.sums.as_ref()).map(|s| s.each.len()).sum()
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
            match &h.sums { Some(s) => s.all(&all, &mut values), None => h.plan.all(&mut h.plan.desk(), &all, &mut values) }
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

/// Integrals with one end that stays where it is, and the same inside for every x: what is between two neighbours is all that is new.
struct Sums {
    /// both ends of each
    ends: Plan,
    each: Vec<Sum>,
    /// what is made of them
    rest: Plan,
}
struct Sum {
    /// from one place to another
    step: Plan,
    /// its end stays, not its beginning
    turned: bool,
    /// the end that stays is beyond all numbers on this side: for some x all of it has to be worked out
    far: Option<(f64, Plan)>,
    /// how high it is at a place
    height: Option<Plan>,
    known: Mutex<Way>,
}
/// how much there is up to each place, in order
#[derive(Default)]
struct Way {
    base: f64,
    at: Vec<(f64, f64)>,
    /// to the left and to the right: so far it was looked for places without an area, and the first of them
    looked: [(f64, Option<f64>); 2],
}

impl Sums {
    fn of(part: &Flat) -> Option<Sums> {
        let still = |r: Ref| !Flat { outs: vec![r], ..part.clone() }.only(&[0]).ops.iter().any(|o| matches!(o, Op::Var(_)));
        // how many loops each step stands in
        let mut deep = 0;
        let within: Vec<bool> = part.ops.iter().map(|op| { if let Op::Begin(_) = op { deep += 1 } let d = deep > 0; if let Op::End(_) = op { deep -= 1 } d }).collect();
        let (mut ends, mut each, mut outs) = (vec![], vec![], vec![]);
        for a in part.areas.iter().filter(|a| !within[a.out as usize] && !within[a.whole as usize]) {
            let Op::Bin(Bin::Sub, to, from) = part.ops[a.whole as usize] else { continue };
            let turned = match (still(from), still(to)) { (true, false) => a.far.is_some_and(|f| f.2), (false, true) => true, _ => continue };
            // the same steps between any two places: these are its x and y
            let mut step = Flat { areas: vec![], ..part.clone() };
            step.ops = [Op::Var(0), Op::Var(1)].into_iter().chain(part.ops.iter().map(|op| op.renamed(|r| r + 2))).collect();
            for l in &mut step.loops {
                l.held.iter_mut().for_each(|h| *h = (h.0 + 2, h.1 + 2));
                l.until = l.until.map(|u| u + 2);
            }
            step.ops[a.whole as usize + 2] = Op::Bin(Bin::Sub, 1, 0);
            let Op::Bin(Bin::Add, _, k) = step.ops[a.middle as usize + 2] else { continue };
            step.ops[a.middle as usize + 2] = Op::Bin(Bin::Add, 0, k);
            step.outs = vec![a.out + 2];
            let height = step.given(a.height.0 + 2, a.height.1 + 2).map(Plan::whole);
            let step = step.only(&[0]);
            // does what is inside hang on x itself?
            if step.ops.iter().filter(|o| matches!(o, Op::Var(_))).count() != 2 {
                continue;
            }
            let own = a.far.map_or(a.out, |f| f.0);
            if within[own as usize] {
                continue;
            }
            ends.extend([from, to]);
            outs.push(own);
            let far = a.far.map(|(r, side, _)| (side as f64 * f64::INFINITY, Plan::whole(Flat { areas: vec![], outs: vec![r], ..part.clone() }.only(&[0]))));
            each.push(Sum { step: Plan::whole(step), turned, far, height, known: Mutex::default() });
        }
        if each.is_empty() {
            return None;
        }
        let mut rest = Flat { areas: vec![], ..part.clone() };
        outs.iter().enumerate().for_each(|(k, &o)| rest.ops[o as usize] = Op::Var(FIRST + k as u32));
        let count = ends.len();
        let ends = Flat { outs: ends, areas: vec![], ..part.clone() }.only(&(0..count).collect::<Vec<_>>());
        Some(Sums { ends: Plan::whole(ends), each, rest: Plan::whole(rest.only(&(0..part.outs.len()).collect::<Vec<_>>())) })
    }
    fn all(&self, vars: &[&[f64]], out: &mut Vec<f64>) {
        let (n, wide) = (vars[0].len(), self.each.len() * 2);
        let mut ends = vec![];
        self.ends.all(&mut self.ends.desk(), vars, &mut ends);
        let own: Vec<Vec<f64>> = self.each.iter().enumerate().map(|(k, s)| {
            let of = |i: usize, end: usize| ends[i * wide + k * 2 + end];
            if let Some((base, plan)) = &s.far {
                let to: Vec<f64> = (0..n).map(|i| of(i, 1)).collect();
                return s.up_to(*base, &to, &|x| {
                    let i = to.iter().position(|t| *t == x).unwrap();
                    let (one, mut y) = (vars.iter().map(|v| &v[i..i + 1]).collect::<Vec<_>>(), vec![]);
                    plan.all(&mut plan.desk(), &one, &mut y);
                    if s.turned { -y[0] } else { y[0] }
                });
            }
            let (base, to) = (of(0, s.turned as usize), (0..n).map(|i| of(i, !s.turned as usize)).collect::<Vec<_>>());
            if !base.is_finite() {
                return vec![f64::NAN; n];
            }
            s.up_to(base, &to, &|x| s.between(&[base], &[x])[0])
        }).collect();
        let none = vec![0.0; n];
        let mut all: Vec<&[f64]> = vars.to_vec();
        all.resize(FIRST as usize, &none);
        all.extend(own.iter().map(|o| &o[..]));
        self.rest.all(&mut self.rest.desk(), &all, out);
    }
}
impl Sum {
    fn between(&self, from: &[f64], to: &[f64]) -> Vec<f64> {
        let mut out = vec![];
        self.step.all(&mut self.step.desk(), &[from, to], &mut out);
        out
    }
    /// The first place between two others beside which it grows as fast as 1/x: there is no area beyond. To find that out by adding up takes
    /// thousands of places each time, and a curve asks for one x after the other. (One that doesn't stand out isn't found: then it is added up.)
    fn pole(&self, from: f64, to: f64) -> Option<f64> {
        const MANY: usize = 64;
        let plan = self.height.as_ref()?;
        let mut desk = plan.desk();
        let mut high = |xs: &[f64]| {
            let mut out = vec![];
            plan.all(&mut desk, &[xs], &mut out);
            out.iter_mut().for_each(|y| *y = if y.is_nan() { 0.0 } else { y.abs() });
            out
        };
        let (mut end, mut found) = (to, None);
        // one that is nearer may lie before the highest
        for _ in 0..12 {
            let (mut a, mut b, whole) = (from, end, (end - from).abs());
            let mut middle = f64::NAN;
            while (b - a).abs() > whole * 2f64.powi(-60) {
                let wide = (b - a) / MANY as f64;
                let xs: Vec<f64> = (0..MANY).map(|k| a + (k as f64 + 0.5) * wide).collect();
                let (k, y) = high(&xs).into_iter().enumerate().fold((0, 0.0), |m, (k, y)| if y > m.1 { (k, y) } else { m });
                if !(y > 0.0) {
                    middle = f64::NAN;
                    break;
                }
                let next = if k == 0 { (a, xs[k] + wide) } else if k == MANY - 1 { (xs[k] - wide, b) } else { (xs[k] - wide, xs[k] + wide) };
                middle = xs[k];
                if next == (a, b) || xs[k] == xs[(k + 1) % MANY] { break }
                (a, b) = next;
            }
            let y = high(&[-1.0, 1.0].map(|side| [20, 30].map(|k| middle + side * whole * 2f64.powi(-k))).concat());
            if !y.chunks(2).any(|y| y[0] > 0.0 && (y[1] / y[0]).log2() / 10.0 > 0.9635) {
                break;
            }
            found = Some(middle);
            end = middle - (middle - from) * 2f64.powi(-20);
        }
        found
    }
    /// from `base` to each of these places; `whole`: to one of them, all of it at once
    fn up_to(&self, base: f64, to: &[f64], whole: &dyn Fn(f64) -> f64) -> Vec<f64> {
        let mut way = self.known.lock().unwrap();
        if way.base.to_bits() != base.to_bits() || way.at.len() > KEPT {
            *way = Way { base, looked: [(base, None); 2], ..Way::default() };
        }
        let find = |at: &[(f64, f64)], x: f64| at.binary_search_by(|a| a.0.total_cmp(&x));
        let mut new: Vec<f64> = to.iter().copied().filter(|x| x.is_finite() && *x != base && find(&way.at, *x).is_err()).collect();
        new.sort_by(f64::total_cmp);
        new.dedup_by(|a, b| a.to_bits() == b.to_bits());
        // away from the base, on each side of it
        let right = new.partition_point(|x| *x < base);
        let (left, right) = (new[..right].iter().rev().copied().collect::<Vec<_>>(), new[right..].to_vec());
        for (k, side) in [left, right].into_iter().enumerate() {
            if let Some(&last) = side.last().filter(|x| base.is_finite() && (**x - base).abs() > (way.looked[k].0 - base).abs()) {
                if way.looked[k].1.is_none() {
                    way.looked[k] = (last, self.pole(base, last));
                }
            }
            let pole = way.looked[k].1;
            // which one each goes on from: one that is known (Err), or one of these (Ok)
            let mut from: Vec<Result<usize, f64>> = vec![];
            let mut starts = vec![];
            for (i, &x) in side.iter().enumerate() {
                let k = find(&way.at, x).unwrap_err();
                let near = if x < base { way.at.get(k).filter(|a| a.0 < base) } else { k.checked_sub(1).map(|k| &way.at[k]).filter(|a| a.0 >= base) };
                let last = i.checked_sub(1).map(|j| side[j]);
                let (start, value) = match (near, last) {
                    _ if pole.is_some_and(|m| (x - base).abs() >= (m - base).abs()) => (f64::NAN, Err(f64::NAN)),
                    (Some(a), Some(b)) if (b - x).abs() < (a.0 - x).abs() => (b, Ok(i - 1)),
                    (Some(a), _) => (a.0, Err(a.1)),
                    (None, Some(b)) => (b, Ok(i - 1)),
                    (None, None) if base.is_infinite() => (f64::NAN, Err(0.0)),
                    (None, None) => (base, Err(0.0)),
                };
                // what lies beyond something undefined isn't worked out
                starts.push(if matches!(value, Err(v) if v.is_nan()) { f64::NAN } else { start });
                from.push(value);
            }
            let worth: Vec<usize> = (0..side.len()).filter(|&i| !starts[i].is_nan()).collect();
            let some = self.between(&worth.iter().map(|&i| starts[i]).collect::<Vec<_>>(), &worth.iter().map(|&i| side[i]).collect::<Vec<_>>());
            let mut parts = vec![f64::NAN; side.len()];
            worth.iter().zip(some).for_each(|(&i, y)| parts[i] = y);
            let mut values: Vec<f64> = Vec::with_capacity(side.len());
            for (i, &x) in side.iter().enumerate() {
                let before = match from[i] { Ok(j) => values[j], Err(v) => v };
                let mut y = before + parts[i];
                if y.is_nan() && !before.is_nan() {
                    // a little piece says sooner that it has no area: all of it is asked
                    y = whole(x);
                }
                values.push(y);
            }
            way.at.extend(side.into_iter().zip(values));
            way.at.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let sign = if self.turned { -1.0 } else { 1.0 };
        // (nothing goes on from the base itself: 1/sqrt(t) isn't there at 0, but the way from 0 to 1 is 2 long)
        let here = if to.contains(&base) { whole(base) } else { f64::NAN };
        to.iter().map(|x| if *x == base { here * sign } else { find(&way.at, *x).map_or(f64::NAN, |k| way.at[k].1 * sign) }).collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::flat::tests::graph;
    use std::f64::consts::PI;

    /// where an integral from `from` to `to` goes across something without an area
    #[test]
    fn poles_are_found() {
        for (height, from, to, pole) in [("\\frac{1}{t}", 1.0, -16.0, Some(0.0)), ("\\frac{1}{t}", 0.01, 7.75, None), ("\\frac{1}{t}", -0.03, -9.0, None), ("\\frac{1}{t}", 0.0, 5.0, Some(0.0)), ("\\tan(t)", 0.0, 16.0, Some(PI / 2.0)),
            ("\\tan(t)", 1.6, -16.0, Some(PI / 2.0)), ("\\tan(t)", 1.6, 4.7, None), ("\\frac{1}{(t-0.3)^{2}}", 0.0, 100.0, Some(0.3)), ("\\frac{1}{\\sqrt{\\left|t\\right|}}", 1.0, -3.0, None), ("\\ln(\\left|t\\right|)", 1.0, -3.0, None),
            ("\\frac{1}{t-2}+\\sin(t)", 0.0, 12.0, Some(2.0)), ("\\frac{1}{t^{2}-2}", 0.0, -12.0, Some(-2f64.sqrt())), ("\\sin(t^{2})", 0.0, 20.0, None), ("\\frac{1}{t^{2}+10^{-6}}", 1.0, -2.0, None)] {
            let mut g = graph(&[&format!("\\int_{{{from}}}^{{x}}({height})dt+\\sum_{{n=1}}^{{100}}\\sin(nx)>y")]);
            let c = g.items[0].curve.clone().unwrap();
            let (code, _) = g.instance(c.parts[0].0, &g.defs[c.parts[0].0 as usize].params.clone().unwrap(), &[Ty::Num; 2], &[]).unwrap_or_else(|e| panic!("{}", e.text));
            let code = g.codes[code as usize].clone();
            g.begin_reading();
            let plan = Plan::new(g.flat(&[code], 2).unwrap());
            let sum = &plan.split.as_ref().unwrap().halves[0].sums.as_ref().unwrap_or_else(|| panic!("{height} has to start anew for each x")).each[0];
            assert!(sum.height.is_some(), "{height}");
            let found = sum.pole(from, to);
            assert!(match (found, pole) { (Some(a), Some(b)) => (a - b).abs() < 1e-14 * (to - from).abs(), (a, b) => a == b }, "{height} from {from} to {to}: {found:?}, not {pole:?}");
        }
    }
}
