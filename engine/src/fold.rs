//! What Desmos works out before it asks which names a formula needs: {2>7: q, -1} is -1 and [1, q][1] is 1, whatever q is.
use crate::graph::{names_in_order, Graph};
use crate::num::{NAN, ONE};
use crate::parse::{Ast, Fun, Name};
use crate::value::Val;

impl Graph {
    /// None: there is nothing to fold
    pub fn folded(&mut self, a: &Ast) -> Option<Ast> {
        let mut could = false;
        a.walk(&mut |a| could |= matches!(a, Ast::When(..) | Ast::At(..) | Ast::Member(..)) || is_empty(a));
        if !could {
            return None;
        }
        let mut changed = false;
        let a = self.fold_in(a, &mut changed);
        changed.then_some(a)
    }
    /// numbers only, so its value is known
    pub fn literal(&mut self, a: &Ast) -> Option<Val> {
        let mut named = false;
        names_in_order(a, &mut vec![], &mut |_: Name| named = true);
        a.walk(&mut |a| named |= matches!(a, Ast::Fn(Fun::Random | Fun::Shuffle, ..) | Ast::Call(..)));
        if named {
            return None;
        }
        let (code, _) = crate::code::compile_function(self, a, &[], 0).ok()?;
        let before = self.begin_reading();
        let v = self.run_with(&code, &[]);
        self.end_reading(before, &mut vec![]);
        Some(v)
    }
    fn is_met(&mut self, condition: &Ast) -> Option<bool> {
        let v = self.literal(&Ast::When(vec![(condition.clone(), None)], None))?;
        if let Val::Num(n) = v { Some(n == ONE) } else { None }
    }
    fn fold_in(&mut self, a: &Ast, changed: &mut bool) -> Ast {
        let mut each = |g: &mut Graph, xs: &[Ast]| xs.iter().map(|x| g.fold_in(x, changed)).collect::<Vec<_>>();
        match a {
            Ast::When(cases, other) => {
                let mut left = vec![];
                for (c, y) in cases {
                    match self.is_met(c) {
                        Some(false) => {}
                        Some(true) => {
                            let y = y.as_ref().map_or(Ast::Num(ONE), |y| each(self, std::slice::from_ref(y)).remove(0));
                            *changed = true;
                            return if left.is_empty() { y } else { Ast::When(left, Some(y.into())) };
                        }
                        None => left.push((each(self, std::slice::from_ref(c)).remove(0), y.as_ref().map(|y| each(self, std::slice::from_ref(y)).remove(0)))),
                    }
                }
                let other = other.as_ref().map(|o| each(self, std::slice::from_ref(&**o)).remove(0));
                *changed |= left.len() < cases.len();
                if left.is_empty() { other.unwrap_or(Ast::Num(NAN)) } else { Ast::When(left, other.map(Box::new)) }
            }
            Ast::At(l, i) => {
                let l = each(self, std::slice::from_ref(&**l)).remove(0);
                let i = each(self, i);
                if let ([i], true) = (&i[..], is_empty(&l)) {
                    if matches!(self.literal(i), Some(Val::Nums(_))) || matches!(i, Ast::Range(..)) {
                        *changed = true;
                        return l;
                    }
                }
                if let ([i], Some(items)) = (&i[..], listed(&l)) {
                    match i {
                        Ast::Compare(..) | Ast::Logic(..) => {
                            if let Some(Val::Nums(on)) = self.literal(&Ast::At(numbered(items.len()).into(), vec![i.clone()])) {
                                *changed = true;
                                return Ast::List(on.iter().filter_map(|k| items.get(k.v() as usize - 1).cloned()).collect());
                            }
                        }
                        i => {
                            if let Some(Val::Num(k)) = self.literal(i) {
                                let k = k.v();
                                let there = k >= 1.0 && k.fract() == 0.0 && k <= items.len() as f64;
                                // which one comes first in a sorted list isn't known
                                if !there || matches!(l, Ast::List(_)) || matches!(l, Ast::Fn(Fun::Join, ..)) {
                                    *changed = true;
                                    return if there { items[k as usize - 1].clone() } else { Ast::Num(NAN) };
                                }
                            }
                        }
                    }
                }
                Ast::At(l.into(), i)
            }
            Ast::Op(op, a, b) => {
                let mut two = each(self, &[(**a).clone(), (**b).clone()]);
                let b = two.pop().unwrap();
                let a = two.pop().unwrap();
                if is_empty(&a) || is_empty(&b) {
                    *changed = true;
                    return Ast::List(vec![]);
                }
                Ast::Op(*op, a.into(), b.into())
            }
            Ast::For(body, binds) => {
                let binds: Vec<(Name, Ast)> = binds.iter().map(|b| (b.0, each(self, std::slice::from_ref(&b.1)).remove(0))).collect();
                if binds.iter().any(|b| is_empty(&b.1)) {
                    *changed = true;
                    return Ast::List(vec![]);
                }
                Ast::For(body.clone(), binds)
            }
            Ast::Neg(a) => Ast::Neg(each(self, std::slice::from_ref(&**a)).remove(0).into()),
            Ast::Dot(a) => Ast::Dot(each(self, std::slice::from_ref(&**a)).remove(0).into()),
            Ast::Called(n, a) => Ast::Called(n, each(self, std::slice::from_ref(&**a)).remove(0).into()),
            Ast::Member(a, y) => match (each(self, std::slice::from_ref(&**a)).remove(0), y) {
                (Ast::Group(mut two), 'x' | 'y') if two.len() == 2 => {
                    *changed = true;
                    two.swap_remove((*y == 'y') as usize)
                }
                (a, _) => Ast::Member(a.into(), *y),
            },
            Ast::List(xs) => {
                let mut ys = each(self, xs);
                if matches!(xs[..], [Ast::For(..)]) && is_empty(&ys[0]) { ys.remove(0) } else { Ast::List(ys) }
            }
            Ast::Group(xs) => Ast::Group(each(self, xs)),
            Ast::Compare(xs, how) => Ast::Compare(each(self, xs), how.clone()),
            Ast::Fn(f, xs, place) => Ast::Fn(*f, each(self, xs), *place),
            Ast::Extra(f, xs) => Ast::Extra(*f, each(self, xs)),
            Ast::Call(f, xs) => Ast::Call(*f, each(self, xs)),
            a => a.clone(),
        }
    }
}

fn is_empty(a: &Ast) -> bool {
    matches!(a, Ast::List(xs) if xs.is_empty())
}
fn numbered(n: usize) -> Ast {
    Ast::List((1..=n).map(|k| Ast::Num(crate::num::int(k))).collect())
}
/// what is in a list that is written out
fn listed(a: &Ast) -> Option<Vec<Ast>> {
    match a {
        Ast::List(xs) if !xs.iter().any(|x| matches!(x, Ast::Range(..) | Ast::For(..) | Ast::List(_))) => Some(xs.clone()),
        Ast::Fn(Fun::Join, xs, _) => Some(xs.iter().map(listed).collect::<Option<Vec<_>>>()?.concat()),
        Ast::Fn(Fun::Sort | Fun::Shuffle, xs, _) if xs.len() == 1 => listed(&xs[0]),
        _ => None,
    }
}
