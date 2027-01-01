//! What stands in an integral, at many places in one go. The evaluator goes through a formula once for each place, and an integral asks for 65 of
//! them in every part of its way. For pictures only: the last digits may differ, and a number in the list has to be Desmos's.
use super::*;
use crate::code::Run;

pub struct Within {
    /// which integral, read by whom
    of: (*const Run, u64),
    /// what else it hangs on: the function's numbers and those of the loops around it
    free: Vec<u32>,
    /// None: it can't be done this way
    plan: Option<Box<(Plan, Desk)>>,
    /// where the last one had no area, and with which numbers of `free`
    pole: Option<(Vec<f64>, f64)>,
}

impl Graph {
    /// Whatever `act` works out is for a picture, and nothing changes meanwhile.
    pub fn for_a_picture<T>(&mut self, act: impl FnOnce(&mut Graph) -> T) -> T {
        let before = self.within.replace(vec![]);
        let y = act(self);
        self.within = before;
        y
    }
    /// the integral of a number, if it can be done this way
    pub fn quick_integral(&mut self, c: &Code, b: &Run, from: f64, to: f64) -> Option<f64> {
        if self.within.is_none() || self.acting {
            return None;
        }
        let of = (b as *const Run, self.reader);
        let known = self.within.as_ref()?.iter().position(|w| w.of == of);
        let k = match known {
            Some(k) => k,
            None => {
                let new = self.within_of(c, b, of);
                let all = self.within.as_mut()?;
                all.push(new);
                all.len() - 1
            }
        };
        let w = &self.within.as_ref()?[k];
        w.plan.as_ref()?;
        // fractions are more exact than what a step can hold
        let more = w.free.iter().map(|&s| match &self.slots[self.base + s as usize] {
            Val::Num(n) if n.d == 0.0 || n.d == 1.0 => Some(vec![n.v(); 2 * WIDE]),
            _ => None,
        }).collect::<Option<Vec<_>>>()?;
        let now: Vec<f64> = more.iter().map(|m| m[0]).collect();
        let mut pole = w.pole.as_ref().filter(|p| p.0 == now).map(|p| p.1);
        let mut plan = self.within.as_mut()?[k].plan.take()?;
        let (p, d) = &mut *plan;
        let y = crate::extra::integral_beside(from, to, &mut |xs, out| for xs in xs.chunks(2 * WIDE) {
            let vars: Vec<&[f64]> = std::iter::once(xs).chain(more.iter().map(|m| &m[..xs.len()])).collect();
            p.all(d, &vars, out);
        }, &mut pole);
        let w = &mut self.within.as_mut()?[k];
        w.plan = Some(plan);
        if let Some(m) = pole { w.pole = Some((now, m)) }
        Some(y)
    }
    fn within_of(&mut self, c: &Code, b: &Run, of: (*const Run, u64)) -> Within {
        let (mut used, mut lazy, mut todo, mut chance) = (vec![], vec![], vec![b.body], false);
        let mut seen = vec![false; c.nodes.len()];
        while let Some(id) = todo.pop() {
            if std::mem::replace(&mut seen[id as usize], true) {
                continue;
            }
            let n = &c.nodes[id as usize];
            match n {
                Node::Slot(s) | Node::Element(s) => used.push(*s),
                Node::Lazy(s, _) => lazy.push(*s),
                Node::Random(_) | Node::Shuffle(_) => chance = true,
                _ => {}
            }
            n.parts(&mut |p| todo.push(p));
        }
        used.sort_unstable();
        used.dedup();
        // the others get their value within
        let free: Vec<u32> = used.into_iter().filter(|s| *s != b.slot && !lazy.contains(s) && !matches!(self.slots[self.base + *s as usize], Val::None)).collect();
        let code = self.codes.iter().find(|r| std::ptr::eq(&***r, c)).cloned();
        let flat = code.filter(|_| !chance).and_then(|code| self.walked(|w| {
            let many = free.iter().chain([&b.slot]).max().unwrap() + 1;
            let none = || V::Known(Known { of: Rc::default(), level: 0, within: 0, literal: false });
            let mut args: Vec<V> = (0..many).map(|_| none()).collect();
            for (k, s) in [&b.slot].into_iter().chain(&free).enumerate() {
                args[*s as usize] = V::One(w.op(Op::Var(k as u32))?);
            }
            let f = w.frame(&code, args)?;
            for s in 0..many {
                if s != b.slot && !free.contains(&s) {
                    w.frames[f].slots[s as usize] = None;
                }
            }
            let v = w.value(f, b.body)?;
            w.give(&v, Ty::Num)?;
            if w.drew > 0 || w.out.rough { Err(Refused) } else { Ok(()) }
        }));
        Within { of, free, plan: flat.map(|f| { let p = Plan::new(f.0); let d = p.desk(); Box::new((p, d)) }), pole: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flat::tests::graph;

    /// integrals in a picture are those of the evaluator, place for place
    #[test]
    fn in_rows_is_the_same() {
        let cases: &[(&[&str], bool)] = &[
            (&["\\int_{0}^{x}\\sin(yt^{2})dt>0.5"], true),
            (&["\\int_{0}^{x}\\left|\\sin(yt)\\right|dt>y"], true),
            (&["\\int_{0}^{1}\\int_{0}^{x}\\cos(ts+y)dtds>0.2"], true),
            (&["\\int_{1}^{x}\\frac{1}{t}dt>y"], true),
            (&["\\int_{0}^{x}\\tan(t)dt>y"], true),
            (&["\\int_{1}^{x}\\frac{1}{t-y}dt>y"], true),
            (&["\\int_{0}^{\\infty}e^{-t(x^{2}+0.1)}dt>y"], true),
            (&["\\int_{-\\infty}^{x}e^{-t^{2}}dt>y"], true),
            (&["\\int_{y}^{x}\\left\\{t>1:t,t^{2}\\right\\}dt>1"], true),
            (&["a=3", "f(t,x)=a\\sin(tx)+x", "\\int_{0}^{2}f(t,x)dt>y"], true),
            (&["g(u)=\\int_{0}^{u}\\cos(t)dt", "g(x)+g(2y)>0.5"], true),
            (&["\\sum_{n=1}^{3}\\int_{0}^{x}\\sin(nt+y)dt>0.5"], true),
            (&["\\int_{0}^{x}\\sum_{n=1}^{4}\\sin(nt+y)dt>0.5"], true),
            (&["L=[1,2,3]", "\\int_{0}^{x}\\operatorname{total}(L\\sin(tL+y))dt>0.5"], true),
            (&["\\operatorname{total}([\\int_{0}^{x}t^{k}dt\\operatorname{for}k=[1,2,3]])>y"], true),
            (&["\\int_{0}^{1}t^{x}dt>y"], true),
            (&["\\int_{0}^{x}\\operatorname{random}(1,3).\\operatorname{total}tdt>y"], false),
        ];
        for (lines, quick) in cases {
            let mut g = graph(lines);
            let Some(c) = g.items[lines.len() - 1].curve.clone() else { assert!(!quick, "{lines:?} is no area: {:?}", g.says(lines.len() - 1).error); continue };
            let params = g.defs[c.parts[0].0 as usize].params.clone().unwrap();
            let (code, _) = g.instance(c.parts[0].0, &params, &vec![Ty::Num; params.len()], &[]).unwrap_or_else(|e| panic!("{lines:?}: {}", e.text));
            let code = g.codes[code as usize].clone();
            for k in 0..60 {
                let p = [((k * 7919) % 2003) as f64 / 200.0 - 5.0, ((k * 104729) % 1201) as f64 / 100.0 - 6.0];
                g.begin_reading();
                let a = g.run_with(&code, &p[..params.len()]).num().v();
                assert!(g.within.is_none(), "{lines:?}: a number in the list was taken from rows");
                let (b, used) = g.for_a_picture(|g| {
                    let v = g.run_with(&code, &p[..params.len()]).num().v();
                    (v, g.within.as_ref().unwrap().iter().any(|w| w.plan.is_some()))
                });
                assert!(used == *quick, "{lines:?}: in rows: {used}");
                assert!(a == b || a.is_nan() && b.is_nan() || (a - b).abs() <= 1e-9 * a.abs().max(1.0), "{lines:?} at {p:?}: {a} and {b}");
            }
        }
    }
    /// ... and only a part of the time goes into them
    #[test]
    fn in_rows_is_faster() {
        let mut g = graph(&["\\int_{0}^{1}\\int_{0}^{x}\\cos(ts+y)dtds>0.2"]);
        let c = g.items[0].curve.clone().unwrap();
        let (code, _) = g.instance(c.parts[0].0, &g.defs[c.parts[0].0 as usize].params.clone().unwrap(), &[Ty::Num; 2], &[]).unwrap_or_else(|e| panic!("{}", e.text));
        let code = g.codes[code as usize].clone();
        // (other tests run at the same time: it has to be so once)
        let time = |g: &mut Graph| (0..5).map(|_| { let t = std::time::Instant::now(); for k in 0..40 { g.run_with(&code, &[k as f64 / 4.0, 1.0]); } t.elapsed().as_secs_f64() * 25.0 }).fold(f64::MAX, f64::min);
        let mut last = [0.0; 3];
        let fine = (0..20).any(|_| {
            let slow = crate::abreast::slowly(|| time(&mut g));
            // (the evaluator itself takes all places of an integral at once, too)
            last = [slow, time(&mut g), g.for_a_picture(time)];
            last[2] * 2.0 < slow && last[1] * 1.5 < slow
        });
        assert!(fine, "milliseconds for a place, one by one, abreast, in rows: {last:?}");
    }
}
