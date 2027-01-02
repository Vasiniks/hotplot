//! The files of a project -> every declaration of its source, in order, with what a name means settled.
use crate::build::Refused;
use crate::declaration::{Decl, Field, Kind, Place, Var};
use crate::fragile::is_fragile;
use crate::graphs::{Product, SURFACE, product};
use crate::groups::{apart, joined_path};
use crate::json::Object;
use crate::parts::{Parts, all_of, put_in_place};
use crate::project::{NOTEBOOK, Project};
use crate::room;
use crate::settings;
use crate::syntax::{COLORS, OWN, colored, read, yields};
use crate::tree::{Held, Names, Node, Sign, Str, Tree, any, bound_in, compare, grouped, is_action, name, op, over, transposed, with_bound};
use Node::*;
use serde_json::json;

pub struct Source {
    /// every declaration; those in a folder come after it and know its number
    pub decls: Vec<Decl>,
    pub ticker: Option<Decl>,
    /// graph.json with graph.settings
    pub rest: Object,
    pub parts: Parts,
}

pub fn load(project: &Project) -> Result<Source, Refused> {
    let mut items = vec![];
    file(project, "main.plot", "project", &mut vec![], &mut items)?;
    let mut loops: Vec<(Str, usize)> = items.iter().flat_map(|d| d.loops.iter().map(|n| (d.at.file.clone(), *n))).collect();
    loops.sort();
    loops.dedup();
    let mut words: Vec<(Str, usize, Str)> = items.iter().flat_map(|d| d.words.iter().map(|(n, w)| (d.at.file.clone(), *n, w.clone()))).collect();
    words.sort();
    words.dedup();
    let defined = given_names(&items);
    given_back(&mut items, &defined);
    let built: Vec<Place> = items.iter().filter(|d| d.is_construction()).map(|d| d.at.clone()).collect();
    if let [first, second, ..] = &built[..] {
        return Err(Refused(format!("{second}: a second construction (Desmos has one; the first: {first})")));
    }
    let (items, mut parts) = put_in_place(items).map_err(Refused::from)?;
    (parts.loops, parts.words) = (loops, words);
    let (mut decls, mut ticker) = (vec![], None);
    in_order(items.into_iter().flat_map(|d| apart(d, &[])).collect(), None, &mut decls, &mut ticker)?;
    if in_notebook(project) {
        decls = without_twice(decls);
    }
    let mut all: Vec<&mut Decl> = decls.iter_mut().chain(&mut ticker).collect();
    settle_names(&mut all);
    let rest = match project.json("graph.json")? {
        Some(rest) => rest,
        None => json!({"version": 11, "graph": {"viewport": {"xmin": -10, "ymin": -10, "xmax": 10, "ymax": 10}}, "expressions": null}),
    };
    let mut rest = rest.as_object().cloned().unwrap_or_default();
    if let Some(text) = project.text(settings::FILE) {
        let told = settings::read(&text).map_err(|(line, what)| Refused(format!("{}:{line}: {what}", settings::FILE)))?;
        settings::put(&mut rest, told);
    }
    let of = product(&rest);
    if of == Some(Product::Space) {
        decls.iter_mut().for_each(surface);
    }
    if let (Some(at), true) = (built.first(), of != Some(Product::Geometry)) {
        let (word, file) = (settings::GEOMETRY, settings::FILE);
        return Err(Refused(format!("{at}: a construction is for Desmos Geometry: write `product: \"{word}\"` in {file} (a folder with this name: folder \"construction\")")));
    }
    Ok(Source { decls, ticker, rest, parts })
}

/// z = x * y: in a graph in space that is a surface, and no definition of z
fn surface(d: &mut Decl) {
    let is_enum = d.group.as_ref().is_some_and(|(kind, ..)| *kind == Kind::Enum);
    if d.is(Kind::Define) && SURFACE.contains(&&**d.name()) && d.bare && !d.has_params() && !is_enum {
        let left = name(d.name().clone());
        d.body = d.body.take().map(|x| compare(left, Sign::Equal, x));
        (d.kind, d.name, d.surface, d.bare, d.var) = (Kind::Draw, None, true, false, Var::No);
    }
}

/// is this one of the graphs of a notebook?
fn in_notebook(project: &Project) -> bool {
    project.text("../notebook.json").is_some()
}

/// a name of the page that this graph defines once more is its own here
fn without_twice(decls: Vec<Decl>) -> Vec<Decl> {
    let Some(page) = decls.iter().position(|d| d.is(Kind::Folder) && &**d.name() == NOTEBOOK) else { return decls };
    let of_page = |d: &Decl| d.home == Some(page);
    let own: Names = decls.iter().filter(|d| d.is_named() && !of_page(d)).map(|d| d.name().clone()).collect();
    let stays: Vec<bool> = decls.iter().map(|d| !of_page(d) || d.is_named() && !own.contains(d.name())).collect();
    let new: Vec<usize> = stays.iter().scan(0, |n, stays| { let at = *n; *n += usize::from(*stays); Some(at) }).collect();
    decls.into_iter().zip(&stays).filter(|(_, stays)| **stays).map(|(mut d, _)| { d.home = d.home.map(|h| new[h]); d }).collect()
}

/// the declarations of a file and those it includes
fn file(project: &Project, name: &str, asked: &str, seen: &mut Vec<String>, out: &mut Vec<Decl>) -> Result<(), Refused> {
    if seen.iter().any(|s| s == name) {
        return Err(Refused(format!("{asked}: included twice: {name}")));
    }
    let Some(text) = project.text(name) else { return Err(Refused(format!("{asked}: no such file: {name}"))) };
    seen.push(name.into());
    let (in_notebook, of_page) = (in_notebook(project), name.starts_with("../"));
    for d in read(&text, &name.into())? {
        if !d.is(Kind::Include) {
            out.push(d);
        } else if of_page || !in_notebook || !d.name().starts_with("../") {
            let name = if in_notebook && of_page { format!("../{}", d.name()) } else { d.name().to_string() };
            file(project, &name, &d.at.to_string(), seen, out)?;
        } else {
            // the names of its page
            let mut around = read(&format!("folder \"{NOTEBOOK}\"\n    p = 0\n"), &d.at.file)?.remove(0);
            (around.items, around.at) = (vec![], d.at.clone());
            file(project, d.name(), &d.at.to_string(), seen, &mut around.items)?;
            out.push(around);
        }
    }
    Ok(())
}

/// home: the number of the folder these stand in
fn in_order(items: Vec<Decl>, home: Option<usize>, decls: &mut Vec<Decl>, ticker: &mut Option<Decl>) -> Result<(), Refused> {
    for mut d in items {
        if d.is(Kind::Include) {
            return Err(Refused(format!("{}: include stands outside of folders", d.at)));
        }
        if d.is(Kind::Every) {
            if let Some(first) = ticker {
                return Err(Refused(format!("{}: a second `ticker` (Desmos has one; the first: {})", d.at, first.at)));
            }
            *ticker = Some(d);
            continue;
        }
        d.home = home;
        let inside = if d.is(Kind::Folder) { std::mem::take(&mut d.items) } else { vec![] };
        if d.is(Kind::Folder) && home.is_some() {
            return Err(Refused(format!("{}: a folder inside a folder (Desmos has none)", d.at)));
        }
        let at = decls.len();
        decls.push(d);
        in_order(inside, Some(at), decls, ticker)?;
    }
    Ok(())
}

/// what these declarations define
fn given_names(items: &[Decl]) -> Names {
    let has_name = |d: &Decl| d.is_named() || d.kind.is_group() || matches!(d.kind, Kind::Use | Kind::Sequence);
    let names = |d: &&Decl| d.name.iter().filter(|_| has_name(d)).chain(&d.defines).cloned().collect::<Vec<_>>();
    all_of(items).iter().flat_map(names).collect()
}

/// rank(3) is Desmos's rank, unless the program itself calls something so: a definition, a parameter, a name of a loop. own: what is called something here
fn given_back(items: &mut [Decl], own: &Names) {
    for d in items {
        let mine = d.params.as_ref().map(|params| own.iter().chain(params).cloned().collect::<Names>());
        let mine = mine.as_ref().unwrap_or(own);
        let mut all = d.formulas_mut();
        let more = |x: &mut Tree| *x = yielded(x, mine);
        all.drain(..).for_each(more);
        d.takes.iter_mut().filter_map(|(_, v)| v.as_mut()).for_each(more);
        d.args.iter_mut().for_each(|(_, v)| more(v));
        d.steps.iter_mut().flat_map(|(wait, does)| wait.iter_mut().chain(does)).for_each(more);
        d.repeat.iter_mut().for_each(more);
        if d.is(Kind::Part) {
            let mut inside = given_names(&d.items);
            inside.extend(own.iter().chain(d.takes.iter().map(|(n, _)| n)).cloned());
            given_back(&mut d.items, &inside);
        } else if d.kind.holds_others() {
            given_back(&mut d.items, own);
        }
    }
}

fn yielded(x: &Tree, own: &Names) -> Tree {
    let Some(_room) = room::enter() else { return x.clone() };
    if let For(a, binds) | With(a, binds) = &**x {
        let a = yielded(a, &own.iter().chain(binds.iter().map(|(n, _)| n)).cloned().collect());
        let binds = binds.iter().map(|(n, v)| (n.clone(), yielded(v, own))).collect();
        return crate::syntax::bind(matches!(**x, For(..)), a, binds);
    }
    let x = over(x, &mut |y| yielded(y, own));
    match &*x {
        Builtin(f, xs, held) if yields(f) && own.contains(f) => Tree::new(Call(f.clone(), xs.clone(), *held)),
        _ => x,
    }
}

/// what a name can only mean when all definitions are known
fn settle_names(all: &mut [&mut Decl]) {
    let defined: Names = all.iter().filter(|d| d.is_named()).map(|d| d.name().clone()).collect();
    if defined.iter().any(|n| is_fragile(n) || OWN.contains(&&**n)) {
        // a definition called hypot: hypot(3, 4) means that one
        all.iter_mut().flat_map(|d| d.formulas_mut()).for_each(|x| *x = give_back(x, &defined));
    }
    let color = |n: &str| COLORS.iter().find(|(word, _)| *word == n && !defined.contains(n)).map(|(_, color)| *color);
    for d in all.iter_mut() {
        // color: red is Desmos's red, unless red is defined here
        if let Some(Field::Tree(x)) = d.fields.get_mut("color")
            && let Name(n) = &**x
            && let Some(color) = color(n)
        {
            d.fields.insert("color".into(), Field::Text(color.into()));
        }
        let own = d.params().to_vec();
        for x in d.formulas_mut() {
            *x = transposed(x, defined.contains("T") || own.iter().any(|n| &**n == "T")); // A^T
            if any(x, |y| matches!(&**y, Name(n) if color(n).is_some())) {
                *x = paint(x, &color, &own); // and inside a formula, too: if hot then red else blue
            }
        }
    }
    let mut actions: Names = all.iter().filter(|d| d.is(Kind::Action) && d.is_named()).map(|d| d.name().clone()).collect();
    loop {
        // stop = reset   does something when reset does
        let is_it = |d: &Decl| {
            let does = |x: &Tree| match d.params() {
                [] => is_action(x, &actions),
                params => is_action(x, &actions.iter().filter(|n| !params.contains(n)).cloned().collect()),
            };
            d.is(Kind::Define) && !d.shown && d.body.as_ref().is_some_and(does)
        };
        let found: Vec<usize> = (0..all.len()).filter(|&at| is_it(all[at])).collect();
        if found.is_empty() {
            break;
        }
        for at in found {
            all[at].kind = Kind::Action;
            actions.insert(all[at].name().clone());
        }
    }
    let values: Names = all.iter().filter(|d| d.is(Kind::Define) && !d.has_params()).map(|d| d.name().clone()).collect();
    for d in all.iter_mut() {
        // size(a + 1) with a value `size` is a product, as in Desmos
        let own: Names = d.params().iter().cloned().chain(d.formulas().into_iter().flat_map(bound_in).map(|(_, n)| n)).collect();
        let is_value = |n: &Str| values.contains(n) || own.contains(n);
        for x in d.formulas_mut() {
            if any(x, |y| is_product(y, &is_value)) {
                *x = products(x, &is_value, true);
            }
        }
    }
    let mut changing = Names::new(); // what an action writes can change, whether or not it says `var`
    for x in all.iter().flat_map(|d| d.formulas()) {
        crate::tree::each(x, |y| {
            if let Set(n, _) = &**y {
                changing.insert(joined_path(n));
            }
        });
    }
    for d in all.iter_mut().filter(|d| d.is(Kind::Define) && d.var == Var::No && !d.has_params()) {
        if changing.contains(d.name()) && d.group.as_ref().is_none_or(|(kind, ..)| *kind != Kind::Enum) {
            d.var = Var::Found;
        }
    }
}

/// calls of Desmos's functions that the source defines itself
fn give_back(x: &Tree, defined: &Names) -> Tree {
    let Some(_room) = room::enter() else { return x.clone() };
    let x = over(x, &mut |y| give_back(y, defined));
    match &*x {
        Builtin(f, xs, held) if defined.contains(f) => Tree::new(Call(f.clone(), xs.clone(), *held)),
        _ => x,
    }
}

fn paint(x: &Tree, color: &dyn Fn(&str) -> Option<&'static str>, own: &[Str]) -> Tree {
    let Some(_room) = room::enter() else { return x.clone() };
    match &**x {
        Name(n) if !own.contains(n) => color(n).and_then(colored).unwrap_or_else(|| x.clone()),
        For(a, binds) | With(a, binds) => {
            let a = paint(a, color, &with_bound(own, binds));
            let binds = binds.iter().map(|(n, v)| (n.clone(), paint(v, color, own))).collect();
            crate::syntax::bind(matches!(**x, For(..)), a, binds)
        }
        _ => over(x, &mut |y| paint(y, color, own)),
    }
}

/// size(a + 1), where `size` is a value
fn is_product(x: &Tree, is_value: &dyn Fn(&Str) -> bool) -> bool {
    matches!(&**x, Call(n, xs, _) if is_value(n) && !xs.is_empty())
}

/// size(a + 1)^2 with a value `size`: size * (a + 1)^2. What can be read in two ways stays, and check.rs says so.
/// whole: nothing around this makes it another product
fn products(x: &Tree, is_value: &dyn Fn(&Str) -> bool, whole: bool) -> Tree {
    let Some(_room) = room::enter() else { return x.clone() };
    let go = |y: &Tree, whole| products(y, is_value, whole);
    let inside = |xs: &[Tree]| grouped(xs.iter().map(|y| go(y, true)).collect());
    let whole = whole || x.is_held();
    match &**x {
        Op('^', a, b, _) if whole && !a.is_held() && is_product(a, is_value) && let Call(n, xs, _) = &**a => {
            op('*', name(n.clone()), op('^', inside(xs), go(b, true)))
        }
        Call(n, xs, _) if whole && is_product(x, is_value) => op('*', name(n.clone()), inside(xs)),
        Op(sign @ ('/' | '^'), a, b, _) => Tree::new(Op(*sign, go(a, *sign == '/'), go(b, false), Held(false))),
        At(..) | Member(..) => over(x, &mut |y| go(y, false)),
        _ => over(x, &mut |y| go(y, true)),
    }
}
