//! What the 3D calculator makes of a line of its list: whether it is drawn, or what it says instead (measured: tools/space-says.mjs). There x, y, z, r,
//! ρ, θ and φ are coordinates and never names of values, t and u, v belong to curves and surfaces, and any other name without a value is missing.
use crate::check::listed;
use crate::graph::{Graph, Kind};
use crate::parse::{Ast, Cmp, Name};
use crate::value::{is_solid, Thing, Ty};

#[derive(Clone, Debug, Default)]
pub struct Verdict {
    pub drawn: bool,
    pub error: Option<String>,
    /// names it could define
    pub missing: Vec<Name>,
    /// it settles what the line says; otherwise only whether it is drawn
    pub sure: bool,
}
const NO_IDEA: &str = "Too many variables, I don't know what to do with this.";

fn drawn() -> Option<Verdict> {
    Some(Verdict { drawn: true, sure: true, ..Verdict::default() })
}
fn quiet() -> Option<Verdict> {
    Some(Verdict { sure: true, ..Verdict::default() })
}
fn says(text: impl Into<String>) -> Option<Verdict> {
    Some(Verdict { error: Some(text.into()), sure: true, ..Verdict::default() })
}

impl Graph {
    fn missing(&self, names: Vec<Name>) -> Option<Verdict> {
        let shown: Vec<String> = names.iter().map(|&n| self.shown_name(n)).collect();
        Some(Verdict { missing: names, ..says(format!("Too many variables. Try defining {}.", listed(&shown, "or")))? })
    }
    /// the coordinate that the first condition in a formula asks for
    fn restricted(&self, a: &Ast, coordinates: &[Name]) -> Option<Verdict> {
        let mut first = None;
        a.walk(&mut |a| if let (Ast::When(cases, _), None) = (a, first) { first = cases.iter().flat_map(|c| self.free_names(&c.0, &[])).find(|n| coordinates.contains(n)) });
        says(format!("Cannot create a restriction based on '{}' in this type of expression.", self.shown_name(first?)))
    }

    /// None: it says and draws what it would in any graph
    pub fn verdict(&mut self, i: usize) -> Option<Verdict> {
        if !matches!(self.items[i].kind, Kind::Formula | Kind::NotYet(_)) || self.items[i].start { return None }
        if self.items[i].json["latex"].as_str().is_some_and(|l| l.trim_end().ends_with('=')) {
            let ast = self.items[i].def.and_then(|d| self.defs[d as usize].ast.clone())?;
            return if self.free_names(&ast, &[]).is_empty() { None } else { says("You need something on both sides of the '=' symbol.") };
        }
        let d = self.items[i].def?;
        let ast = self.defs[d as usize].ast.clone()?;
        let all = ["x", "y", "z", "r", "\\theta", "\\rho", "\\phi", "u", "v", "t"].map(|n| self.names.id(n));
        self.grow();
        let [x, y, z, r, turn, rho, phi, u, v, t] = all;
        if let Some(p) = &self.defs[d as usize].params {
            // f(x)=, f(y)= and f(x,y)=, no other letters
            let fits = match p[..] { [a] => a == x || a == y, [a, b] => a != b && [a, b].iter().all(|n| [x, y].contains(n)), _ => false };
            return (!fits).then(Verdict::default);
        }
        let own = !self.names.list[d as usize].ends_with(' ') || self.names.list[d as usize].contains(" again, ");
        let coordinates = &all[..7];
        let free = self.free_names(&ast, &[]);
        if free.is_empty() { return None }
        let others: Vec<Name> = free.iter().copied().filter(|n| !coordinates.contains(n)).collect();
        let has = |n: Name| free.contains(&n);
        let label = format!("verdict on item {i}");
        if let Ast::Compare(sides, how) = &*ast {
            for s in sides {
                let own = self.free_names(s, &[]);
                if self.kind_with(&label, s, &[], &own).ok()?.element() != Ty::Num { return None }
            }
            let round = [r, turn, rho, phi].into_iter().any(has);
            if let [a, b] = &sides[..] {
                if how[0] != Cmp::Eq {
                    return if !others.is_empty() { self.missing(others) } else if round { says(NO_IDEA) } else { drawn() };
                }
                if let Ast::Name(n) = a {
                    for (own, sign) in [(turn, '\u{3b8}'), (phi, '\u{3d5}')] {
                        if *n == own { return says(format!("Sorry, you can't graph {sign} as a function of anything yet.")) }
                    }
                }
                if !others.is_empty() { return self.missing(others) }
                if let Ast::Name(n) = a {
                    let by = self.free_names(b, &[]);
                    let on = |n: Name| by.contains(&n);
                    let only = |l: &[Name]| by.iter().all(|n| l.contains(n));
                    let mixed = "Can't combine spherical and cylindrical coordinates.";
                    if !on(*n) {
                        if *n == x || *n == y {
                            return if only(&[x, y, z]) { drawn() } else if [x, y, z].into_iter().any(on) { says(NO_IDEA) } else { quiet() };
                        }
                        if *n == z {
                            return if only(&[x, y]) || only(&[r, turn]) { drawn() } else if on(rho) || on(phi) { quiet() } else { says(NO_IDEA) };
                        }
                        if *n == r {
                            return if only(&[turn, z]) { drawn() }
                                else if on(phi) && on(z) { says(mixed) }
                                else if on(phi) { says("Can't combine 'r' and '\u{3c6}'. Try '\u{3c1}' (rho) for spherical coordinates.") }
                                else if on(turn) { says(NO_IDEA) } else { quiet() };
                        }
                        if *n == rho {
                            return if only(&[turn, phi]) { drawn() }
                                else if on(phi) && on(z) { says(mixed) }
                                else if on(z) { says("Can't combine '\u{3c1}' and 'z'. Try 'r' for cylindrical coordinates.") } else { quiet() };
                        }
                    }
                }
                return if round { says(NO_IDEA) } else { drawn() };
            }
            let equal = how.iter().filter(|h| **h == Cmp::Eq).count();
            if equal > 0 && equal < how.len() { return says("Cannot mix inequalities and equations in a chain of comparisons.") }
            if !others.is_empty() { return self.missing(others) }
            if equal > 0 {
                return if has(z) { None } else { says("Sorry, we only plot double equalities that contain z. Try adding 0*z to one side.") };
            }
            return if round { says("We only plot double inequalities of x, y, and z.") } else { drawn() };
        }
        let kind = self.kind_with(&label, &ast, &[], &free).ok()?.element();
        match kind {
            Ty::Num => {
                if let (Ast::When(..), true, Some(v)) = (&*ast, others.is_empty(), self.restricted(&ast, coordinates)) { return Some(v) }
                let flat = has(x) && has(y);
                if !own && flat && others.is_empty() && ![z, r, turn, rho, phi].into_iter().any(has) { return drawn() }
                // (a condition on a name without a value isn't forgiven)
                let mut asked = false;
                ast.walk(&mut |a| if let Ast::When(cases, _) = a { asked |= cases.iter().flat_map(|c| self.free_names(&c.0, &[])).any(|n| others.contains(&n)) });
                if !others.is_empty() && (own || flat || asked || free.len() > 2) { return self.missing(others) }
                if own { return quiet() }
                if flat && has(z) { return says("Try adding an equals sign to turn this into an equation.") }
                if free.iter().filter(|n| coordinates.contains(n)).count() > 2 { return says(NO_IDEA) }
                let on = match free[..] { [a, b] if a != b && [a, b].contains(&z) => if has(x) { "y" } else if has(y) { "x" } else { "z" }, _ => "z" };
                says(format!("Try adding '{on}=' to the beginning of this equation."))
            }
            Ty::Point | Ty::Thing(Thing::Space) => {
                let along: Vec<Name> = others.iter().copied().filter(|n| [t, u, v].contains(n)).collect();
                let fits = along == [t] || !along.contains(&t);
                let rest: Vec<Name> = if fits { others.iter().copied().filter(|n| !along.contains(n)).collect() } else { others };
                if !rest.is_empty() { return self.missing(rest) }
                if along.len() == free.len() { drawn() } else if own { quiet() } else { says(NO_IDEA) }
            }
            k if is_solid(k) || matches!(k, Ty::Segment | Ty::Thing(Thing::Vector)) => if !others.is_empty() { self.missing(others) } else { says(NO_IDEA) },
            _ => None,
        }
    }
}
