//! What Desmos has for yes/no values -> the short forms of the source, for an imported graph: short.rs the other way round.
use crate::declaration::{Decl, Field, Kind, Var};
use crate::room;
use crate::short::{Env, Expand, Flags, Held, held, is_logic, is_plain, is_small};
use crate::syntax::bind;
use crate::tree::{Binds, Names, Node, Sign, Str, Tree, compare, num, over, repr, set, when, word};
use Node::*;

struct Shorten<'a> {
    flags: &'a Flags,
}

/// a and (b and c) is the same formula as a and b and c
fn chain(is_and: bool, a: Tree, b: Tree) -> Tree {
    let rest = match &*b {
        And(xs) if is_and => xs.clone(),
        Or(xs) if !is_and => xs.clone(),
        _ => vec![b],
    };
    let all = [vec![a], rest].concat();
    Tree::new(if is_and { And(all) } else { Or(all) })
}

/// (a, b) of a = b
fn equal(x: &Tree) -> Option<(&Tree, &Tree)> {
    match &**x {
        Compare(a, rest) => if let [(Sign::Equal, b)] = &rest[..] { Some((a, b)) } else { None },
        _ => None,
    }
}

impl Shorten<'_> {
    /// flag: this place holds a yes/no value, so 1 and 0 are written yes and no
    fn whole(&self, x: &Tree, env: &Env, drawn: bool, flag: bool) -> Tree {
        match &**x {
            Compare(..) if drawn => self.cond(x, env),
            For(a, binds) | With(a, binds) if drawn => {
                bind(matches!(**x, For(..)), self.whole(a, &self.flags.inside(binds, env), true, false), self.bound(binds, env))
            }
            _ => self.value(x, env, flag),
        }
    }

    fn bound(&self, binds: &Binds, env: &Env) -> Binds {
        binds.iter().map(|(n, v)| (n.clone(), self.value(v, env, false))).collect()
    }

    fn cond(&self, x: &Tree, env: &Env) -> Tree {
        let Compare(a, rest) = &**x else { return if matches!(**x, Latex(_)) { x.clone() } else { self.value(x, env, false) } };
        if let Some((_, bit)) = equal(x).filter(|(a, bit)| (bit.is_one() || bit.is_zero()) && self.flags.grade(a, env) == 2) {
            let v = self.value(a, env, false);
            if bit.is_one() && (matches!(*v, And(_) | Or(_) | Not(_) | Differs(..)) || is_plain(a)) {
                return v;
            }
            if is_plain(a) {
                return Tree::new(Not(v));
            }
        }
        Tree::new(Compare(self.value(a, env, false), rest.iter().map(|(sign, b)| (*sign, self.value(b, env, false))).collect()))
    }

    fn value(&self, x: &Tree, env: &Env, flag: bool) -> Tree {
        let Some(_room) = room::enter() else { return x.clone() };
        match &**x {
            Num(_) if flag && x.is_one() => word("yes"),
            Num(_) if flag && x.is_zero() => word("no"),
            When(cases, other) => self.when(cases, other.as_ref(), env, flag),
            At(a, xs) => {
                let pick = |y: &Tree| if matches!(**y, Compare(..)) { self.pick(y, env) } else { self.value(y, env, false) };
                Tree::new(At(self.value(a, env, false), xs.iter().map(pick).collect()))
            }
            For(a, binds) | With(a, binds) => {
                bind(matches!(**x, For(..)), self.value(a, &self.flags.inside(binds, env), flag), self.bound(binds, env))
            }
            Set(n, v) => set(n.clone(), self.value(v, env, self.flags.given.contains(n) && !env.contains_key(n))),
            _ => over(x, &mut |y| self.value(y, env, flag && matches!(**x, List(_)))),
        }
    }

    /// a condition in brackets: `prices[soldOut]` would be the prices at the places soldOut, so `== 1` stays there
    fn pick(&self, x: &Tree, env: &Env) -> Tree {
        let y = self.cond(x, env);
        if matches!(*y, Compare(..)) || is_logic(&y) { y } else { compare(y, Sign::Equal, num("1")) }
    }

    fn when(&self, cases: &[(Tree, Tree)], other: Option<&Tree>, env: &Env, flag: bool) -> Tree {
        let Some((c, v)) = cases.first() else {
            return Tree::new(When(vec![], other.map(|x| self.value(x, env, flag)))); // {5}
        };
        let one = cases.len() == 1;
        let is_zero = |x: Option<&Tree>| x.is_some_and(|x| x.is_zero());
        if one && v.is_one() && is_zero(other) && matches!(**c, Compare(..)) {
            let y = self.cond(c, env);
            if matches!(*y, Compare(..)) {
                return y; // `if canBuy then 1 else 0` is not the same formula as `canBuy`
            }
        }
        if one && v.is_zero() && other.is_some_and(|x| x.is_one()) {
            let y = self.cond(c, env);
            return match equal(c) {
                Some((a, b)) if matches!(*y, Compare(..)) => Tree::new(Differs(self.value(a, env, false), self.value(b, env, false))),
                _ => Tree::new(Not(y)),
            };
        }
        if one && is_zero(other) && !matches!(**v, Num(_)) && self.flags.grade(v, env) == 2 {
            return chain(true, self.cond(c, env), self.value(v, env, false));
        }
        if let Some(other) = other.filter(|_| v.is_one()) {
            let rest = if one { other.clone() } else { Tree::new(When(cases[1..].to_vec(), Some(other.clone()))) };
            if !matches!(*rest, Num(_)) && self.flags.grade(&rest, env) == 2 {
                let y = self.value(&rest, env, false);
                if !matches!(*y, When(..)) {
                    return chain(false, self.cond(c, env), y);
                }
            }
        }
        if one
            && let When(inner, last) = &**v
            && inner.len() == 1
            && last.as_ref() == other
            && is_small(other)
        {
            let y = self.when(inner, other, env, flag);
            if let When(inner, last) = &*y
                && let [(d, w)] = &inner[..]
            {
                return when(chain(true, self.cond(c, env), d.clone()), w.clone(), last.clone());
            }
        }
        let mut out: Vec<(Tree, Tree)> = cases.iter().map(|(c, v)| (self.cond(c, env), self.value(v, env, flag))).collect();
        if one && is_small(other) && matches!(*out[0].0, And(_)) {
            out[0].0 = compare(out[0].0.clone(), Sign::Equal, num("1")); // that would be read as an `if` in an `if`
        }
        Tree::new(When(out, other.map(|x| self.value(x, env, flag))))
    }
}

/// `match` where it can stand (the whole value of a definition, a property or a `->`; a statement) and says it better:
/// three or more cases that compare the same thing
fn matching(x: &Tree, does: bool) -> Tree {
    let Some(_room) = room::enter() else { return x.clone() };
    match &**x {
        When(cases, other) => {
            let last = |does| other.as_ref().map(|x| matching(x, does));
            let same: Vec<(&Tree, &Tree)> = cases.iter().map_while(|(c, _)| equal(c)).collect();
            let is_new = |n: usize| !same[..n].iter().any(|(_, key)| *key == same[n].1);
            let is_match = same.len() == cases.len() && same.len() >= 3 && same.iter().all(|(a, key)| *a == same[0].0 && is_small(Some(key)));
            if is_match && (0..same.len()).all(is_new) {
                let mut out: Vec<(Vec<Tree>, Tree)> = vec![];
                for ((_, key), (_, v)) in same.iter().zip(cases) {
                    match out.last_mut().filter(|(_, before)| before == v) {
                        Some((keys, _)) => keys.push((*key).clone()),
                        None => out.push((vec![(*key).clone()], v.clone())),
                    }
                }
                let out = out.into_iter().map(|(keys, v)| (keys, matching(&v, does))).collect();
                return Tree::new(Match(same[0].0.clone(), out, last(does)));
            }
            if !does {
                return x.clone();
            }
            Tree::new(When(cases.iter().map(|(c, v)| (c.clone(), matching(v, true))).collect(), last(true)))
        }
        Set(n, v) if does => set(n.clone(), matching(v, false)),
        Group(xs) if does => Tree::new(Group(xs.iter().map(|y| matching(y, true)).collect())),
        With(a, binds) if does => Tree::new(With(matching(a, true), binds.clone())),
        _ => x.clone(),
    }
}

/// Does a formula of Desmos mean the same in Hotplot? Not [1, 2 < 3], where Desmos sees a mistake and Hotplot a yes/no value.
pub fn sayable(x: &Tree, drawn: bool) -> bool {
    let (none, env) = (Flags::new(&Held::new(), Names::new(), &Held::new()), Env::new());
    let mut back = Expand::new(&none);
    let is_same = back.whole(x, &env, drawn) == *x || back.whole(&Shorten { flags: &none }.whole(x, &env, drawn, false), &env, drawn) == *x;
    is_same && back.strange.is_none()
}

/// the short forms in all declarations (the ticker, too), wherever they give exactly the same formula back; conditions: those
/// of the `when` blocks
pub fn shorten_all(decls: &mut [Decl], conditions: &mut [&mut Tree]) -> Result<(), String> {
    let known = held(decls.iter(), true);
    let mut flags = Flags::new(&known, Names::new(), &known);
    let is_given = |d: &&Decl| d.is(Kind::Define) && d.var != Var::No && flags.names.contains(d.name());
    flags.given = decls.iter().filter(is_given).map(|d| d.name().clone()).collect();
    let (there, mut back) = (Shorten { flags: &flags }, Expand::new(&flags));
    for d in decls {
        let env: Env = d.params().iter().map(|p| (p.clone(), 0)).collect();
        let drawn = d.is(Kind::Draw);
        let flag = d.is(Kind::Define) && flags.names.contains(d.name());
        let does = matches!(d.kind, Kind::Action | Kind::Every);
        let mut put = |x: &mut Tree, drawn: bool, flag: bool, does: bool| {
            let mut y = there.whole(x, &env, drawn, flag);
            if !drawn {
                y = matching(&y, does);
            }
            let is_same = back.whole(&y, &env, drawn) == *x;
            let is_plain = is_same || back.whole(x, &env, drawn) == *x;
            if let Some(m) = back.strange.take() {
                return Err(m);
            }
            if is_same {
                *x = y;
            } else if !is_plain {
                return Err(format!("no words for {}", repr(x)).chars().take(300).collect::<String>());
            }
            Ok(())
        };
        d.body.iter_mut().try_for_each(|x| put(x, drawn, flag, does))?;
        d.slider.iter_mut().try_for_each(|x| put(x, false, false, false))?;
        let fields = d.fields.iter_mut().filter_map(|(k, v): (&Str, &mut Field)| if let Field::Tree(x) = v { Some((k, x)) } else { None });
        for (k, x) in fields {
            put(x, false, false, &**k == "click")?;
        }
    }
    for x in conditions {
        **x = there.cond(x, &Env::new());
    }
    Ok(())
}
