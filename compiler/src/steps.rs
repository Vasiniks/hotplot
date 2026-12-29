//! Names for parts that read each other. Desmos refuses a `with` inside another `with` (in values and in actions), so
//!
//! ```text
//! half = k / 2                        becomes one `with` whose values don't need each other:
//! more = half + 1
//! half * more                         half * more with half = k / 2, more = k / 2 + 1
//! ```
use crate::room;
use crate::tree::{Binds, Names, Node, Sign, Str, Tree, any, compare, given, names_in, try_over};
use Node::*;
use std::collections::HashMap;

/// what can't be written that way, and why
pub struct Cannot(pub String);

/// what the definitions are, and which of them take values
pub type Defs = HashMap<Str, (Tree, bool)>;

/// does a tree draw random numbers, itself or through a function it calls? (a value is drawn once, a function each time)
fn draws(x: &Tree, defs: &Defs, seen: &[Str]) -> bool {
    any(x, |y| match &**y {
        Builtin(f, ..) => matches!(&**f, "random" | "shuffle"),
        Call(f, ..) if !seen.contains(f) => defs.get(f).is_some_and(|(body, takes)| *takes && draws(body, defs, &[seen, &[f.clone()]].concat())),
        _ => false,
    })
}

/// the names a tree reads that it doesn't bind itself
fn free(x: &Tree) -> Names {
    let mut out = Names::new();
    find_free(x, &mut out);
    out
}

fn find_free(x: &Tree, out: &mut Names) {
    let mut open = vec![x];
    while let Some(x) = open.pop() {
        match &**x {
            For(a, binds) | With(a, binds) => {
                let Some(_room) = room::enter() else { return };
                let mut inside = free(a);
                binds.iter().for_each(|(n, _)| _ = inside.remove(n));
                out.extend(inside);
                open.extend(binds.iter().map(|(_, v)| v));
            }
            Name(n) => _ = out.insert(n.clone()),
            Call(n, xs, _) => {
                out.insert(n.clone());
                open.extend(xs);
            }
            Latex(_) => out.extend(names_in(x)),
            _ => open.extend(x.children()),
        }
    }
}

fn first_of<'a>(names: impl Iterator<Item = &'a Str>) -> Option<&'a Str> {
    names.min()
}

/// x with the value of every one of these names in its place
fn put_in(x: &Tree, values: &Binds) -> Result<Tree, Cannot> {
    if values.is_empty() {
        return Ok(x.clone());
    }
    match &**x {
        Name(n) => Ok(given(values, n).unwrap_or(x).clone()),
        Latex(_) => match first_of(free(x).iter().filter(|n| given(values, n).is_some())) {
            Some(n) => Err(Cannot(format!("{n} can't be read inside latex \"...\" here: make it a definition of its own"))),
            None => Ok(x.clone()),
        },
        For(a, binds) | With(a, binds) => {
            let inside = free(a);
            let is_own = |n: &Str| binds.iter().any(|(m, _)| m == n);
            let inner: Binds = values.iter().filter(|(n, _)| !is_own(n) && inside.contains(n)).cloned().collect();
            let read: Names = inner.iter().flat_map(|(_, v)| free(v)).collect();
            if let Some(n) = first_of(read.iter().filter(|n| is_own(n))) {
                return Err(Cannot(format!("the name {n} stands for two things here: give one of them another name")));
            }
            let a = put_in(a, &inner)?;
            let binds = binds.iter().map(|(n, v)| Ok((n.clone(), put_in(v, values)?))).collect::<Result<_, Cannot>>()?;
            Ok(crate::syntax::bind(matches!(**x, For(..)), a, binds))
        }
        _ => try_over(x, &mut |y| put_in(y, values)),
    }
}

/// in how many places a tree reads a name
fn reads(x: &Tree, n: &Str) -> usize {
    let (mut open, mut many) = (vec![x], 0);
    while let Some(x) = open.pop() {
        match &**x {
            Name(m) => many += usize::from(m == n),
            For(a, binds) | With(a, binds) => {
                open.extend(binds.iter().map(|(_, v)| v));
                open.extend(Some(a).filter(|_| !binds.iter().any(|(m, _)| m == n)));
            }
            _ => open.extend(x.children()),
        }
    }
    many
}

/// does a `with` stand inside another one?
pub fn nested(x: &Tree) -> bool {
    any(x, |y| matches!(**y, With(..)) && y.children().into_iter().any(|z| any(z, |z| matches!(**z, With(..)))))
}

/// does a tree call one of these functions?
fn calls(x: &Tree, names: &Names) -> bool {
    any(x, |y| matches!(&**y, Call(f, ..) if names.contains(f)))
}

/// is one of these functions called on every way through a formula, so that it never comes to an end?
pub fn endless(x: &Tree, names: &Names) -> bool {
    let Some(_room) = room::enter() else { return false };
    // without an else there is a way out: no value
    let all = |mut ways: Box<dyn Iterator<Item = &Tree> + '_>, other: &Option<Tree>| other.as_ref().is_some_and(|v| ways.all(|v| endless(v, names)) && endless(v, names));
    match &**x {
        When(cases, other) => cases.first().is_some_and(|(c, _)| endless(c, names)) || all(Box::new(cases.iter().map(|(_, v)| v)), other),
        Match(of, cases, other) => endless(of, names) || all(Box::new(cases.iter().map(|(_, v)| v)), other),
        And(xs) | Or(xs) => endless(&xs[0], names),
        For(_, binds) => binds.iter().any(|(_, v)| endless(v, names)), // a loop over an empty list runs nothing
        Call(f, ..) if names.contains(f) => true,
        _ => x.children().into_iter().any(|y| endless(y, names)),
    }
}

/// Steps that call the function itself, moved from above an `if` into the branches that use them: Desmos works out a `with`
/// before it looks at what stands in it, and would never stop
pub fn late(x: &Tree, names: &Names) -> Result<Tree, Cannot> {
    let (mut around, mut body): (Vec<&Binds>, &Tree) = (vec![], x); // the names given, the first ones first
    while let With(inside, binds) = &**body {
        around.push(binds);
        body = inside;
    }
    let mut cases: Vec<(Tree, Tree)> = vec![];
    let other = match &**body {
        When(those, other) => {
            cases.clone_from(those);
            other
        }
        Match(of, those, other) => {
            for (keys, v) in those {
                cases.extend(keys.iter().map(|y| (compare(of.clone(), Sign::Equal, y.clone()), v.clone())));
            }
            other
        }
        _ => &None,
    };
    if cases.is_empty() || !around.iter().any(|run| run.iter().any(|(_, v)| calls(v, names))) {
        return try_over(x, &mut |y| late(y, names));
    }
    let with_names = |v: &Tree| {
        let mut v = v.clone();
        for run in around.iter().rev() {
            let read = free(&v);
            let used: Binds = run.iter().filter(|(n, _)| read.contains(n)).cloned().collect();
            if !used.is_empty() {
                v = Tree::new(With(v, used));
            }
        }
        late(&v, names)
    };
    let condition = |c: &Tree| around.iter().rev().try_fold(c.clone(), |c, run| put_in(&c, run));
    let cases = cases.iter().map(|(c, v)| Ok((condition(c)?, with_names(v)?))).collect::<Result<_, Cannot>>()?;
    Ok(Tree::new(When(cases, other.as_ref().map(with_names).transpose()?)))
}

/// x with no `with` inside another one
pub fn merged(x: &Tree, defs: &Defs) -> Result<Tree, Cannot> {
    merged_in(x, defs, false)
}

fn merged_in(x: &Tree, defs: &Defs, inside: bool) -> Result<Tree, Cannot> {
    let With(body, binds) = &**x else { return try_over(x, &mut |y| merged_in(y, defs, inside)) };
    let each = |binds: &Binds| binds.iter().map(|(n, v)| Ok((n.clone(), merged_in(v, defs, true)?))).collect::<Result<Binds, Cannot>>();
    let (mut body, mut binds) = (body, each(binds)?);
    while let With(next, more) = &**body {
        let later = each(more)?; // steps: the names of the first ones go into the later ones
        body = next;
        let is_new = |n: &Str| later.iter().any(|(m, _)| m == n);
        for (n, v) in &binds {
            let places = later.iter().map(|(_, w)| reads(w, n)).sum::<usize>() + usize::from(!is_new(n) && reads(body, n) > 0);
            if places > 1 && draws(v, defs, &[]) {
                return Err(Cannot(format!("{n} draws a random number and is read by other steps, which would draw again: make {n} a definition of its own")));
            }
        }
        let filled = later.iter().map(|(n, v)| Ok((n.clone(), put_in(v, &binds)?))).collect::<Result<Binds, Cannot>>()?;
        binds.retain(|(n, _)| !is_new(n));
        binds.extend(filled);
    }
    let body = merged_in(body, defs, true)?;
    if inside {
        for (n, v) in &binds {
            if reads(&body, n) > 1 && draws(v, defs, &[]) {
                return Err(Cannot(format!("{n} draws a random number and is read twice: make {n} a definition of its own")));
            }
        }
        return put_in(&body, &binds);
    }
    let used = free(&body);
    binds.retain(|(n, _)| used.contains(n));
    Ok(if binds.is_empty() { body } else { Tree::new(With(body, binds)) })
}
