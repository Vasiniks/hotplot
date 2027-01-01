//! Colours that hang on the place, in the 3D calculator: `c=rgb(50x,50y,0)`. The card works them out for each pixel, as Desmos does (measured: an
//! edge in the colour is as sharp as the pixels are, tools/space-paper.mjs, paint*). For that a colour is taken apart into the three numbers its
//! function gets, each a formula in x, y and z (or u and v).
use crate::graph::{Graph, Kind};
use crate::parse::{Ast, Fun, Name};
use crate::space::Form;
use crate::value::Ty;
use std::sync::Arc;

/// what the card needs for it: functions and their numbers
#[derive(Debug, PartialEq)]
pub struct Paint {
    pub text: String,
    pub numbers: Vec<f32>,
    /// it is given by u and v, which stand at the corners
    pub own: bool,
}
/// the three functions of an item's colour, and which kind of colour they make: rgb, hsv, oklab, oklch, okhsv
#[derive(Clone, Debug)]
pub struct Tint {
    kind: u8,
    parts: [Name; 3],
    own: bool,
}
type Three = (u8, [Ast; 3]);
/// colours in colours in colours ...
const DEEPEST: usize = 40;
/// a longer row of lines is written as functions instead (spell.rs)
const LONGEST: usize = 600;

fn each(a: [Ast; 3], mut f: impl FnMut(Ast) -> Ast) -> [Ast; 3] {
    a.map(|a| f(a))
}

impl Graph {
    /// a colour as the three numbers that make it
    fn apart(&self, a: &Ast, bound: &mut Vec<(Name, Ast)>, deep: usize) -> Option<Three> {
        if deep > DEEPEST {
            return None;
        }
        let made = |kind: u8, v: &[Ast]| match v {
            [a, b, c] => Some((kind, [a.clone(), b.clone(), c.clone()])),
            [p] => Some((kind, ['x', 'y', 'z'].map(|k| Ast::Member(Box::new(p.clone()), k)))),
            _ => None,
        };
        let named = |name: &str, v: &[Ast]| made(match name { "oklab" => 2, "oklch" => 3, "okhsv" => 4, _ => return None }, v);
        match a {
            Ast::Fn(Fun::Rgb, v, _) => made(0, v),
            Ast::Fn(Fun::Hsv, v, _) => made(1, v),
            Ast::Extra(k, v) => named(crate::extra::ALL[*k].name, v),
            Ast::Foreign(name, v) => named(name, v),
            Ast::Name(n) => {
                if let Some(k) = bound.iter().rposition(|b| b.0 == *n) {
                    let own = bound[k].1.clone();
                    let rest = bound.split_off(k);
                    let out = self.apart(&own, bound, deep + 1);
                    bound.extend(rest);
                    return out;
                }
                let d = self.defs.get(*n as usize)?;
                if d.params.is_some() { return None }
                self.apart(&*d.ast.clone()?, bound, deep + 1)
            }
            Ast::Call(f, args) => {
                let d = self.defs.get(*f as usize)?;
                let params = d.params.clone().filter(|p| p.len() == args.len())?;
                let binds: Vec<(Name, Ast)> = params.into_iter().zip(args.iter().cloned()).collect();
                self.apart(&Ast::With(Box::new((*d.ast.clone()?).clone()), binds), bound, deep + 1)
            }
            Ast::With(body, binds) => {
                let many = bound.len();
                bound.extend(binds.iter().cloned());
                let out = self.apart(body, bound, deep + 1);
                bound.truncate(many);
                out.map(|(k, l)| (k, each(l, |a| Ast::With(Box::new(a), binds.clone()))))
            }
            Ast::When(cases, other) => {
                let mut all = vec![];
                for (q, a) in cases { all.push((q.clone(), self.apart(a.as_ref()?, bound, deep + 1)?)) }
                let other = match other { Some(o) => Some(self.apart(o, bound, deep + 1)?), None => None };
                let kind = all.first()?.1.0;
                if all.iter().any(|a| a.1.0 != kind) || other.as_ref().is_some_and(|o| o.0 != kind) { return None }
                Some((kind, [0, 1, 2].map(|k| Ast::When(all.iter().map(|(q, a)| (q.clone(), Some(a.1[k].clone()))).collect(), other.as_ref().map(|o| Box::new(o.1[k].clone()))))))
            }
            Ast::List(l) => {
                let all = l.iter().map(|a| self.apart(a, bound, deep + 1)).collect::<Option<Vec<Three>>>()?;
                let kind = all.first()?.0;
                all.iter().all(|a| a.0 == kind).then(|| (kind, [0, 1, 2].map(|k| Ast::List(all.iter().map(|a| a.1[k].clone()).collect()))))
            }
            Ast::At(l, at) => self.apart(l, bound, deep + 1).map(|(k, l)| (k, each(l, |a| Ast::At(Box::new(a), at.clone())))),
            Ast::For(body, over) => self.apart(body, bound, deep + 1).map(|(k, l)| (k, each(l, |a| Ast::For(Box::new(a), over.clone())))),
            _ => None,
        }
    }

    /// which items have such a colour (after find_solids)
    pub fn find_tints(&mut self) {
        if self.space.is_none() {
            return;
        }
        let [x, y, z, u, v] = ["x", "y", "z", "u", "v"].map(|n| self.names.id(n));
        self.grow();
        for i in 0..self.items.len() {
            if self.items[i].kind != Kind::Formula || self.items[i].start { continue }
            // (the text it is given by, as anywhere: a name)
            let Some(name) = self.items[i].json["colorLatex"].as_str().map(|s| s.trim().to_string()) else { continue };
            let Some(n) = self.names.find(&name) else { continue };
            let known = Ast::Name(n);
            let free = self.free_names(&known, &[]);
            let sheet = self.space.as_ref().unwrap().forms.get(&i).filter(|d| d.form == Form::Sheet).map(|d| d.parts());
            if free.is_empty() || !free.iter().all(|n| [x, y, z].contains(n) || sheet.is_some() && [u, v].contains(n)) { continue }
            let Some((kind, three)) = self.apart(&known, &mut vec![], 0) else { continue };
            let vars: Vec<Name> = (0..3).map(|k| self.names.id(&format!("free variable {k} "))).collect();
            self.grow();
            let one = |k: usize| Ast::Name(vars[k]);
            let binds: Vec<(Name, Ast)> = match &sheet {
                None => vec![(x, one(0)), (y, one(1)), (z, one(2))],
                Some(p) => [x, y, z].iter().zip(p).map(|(&n, &f)| (n, Ast::Call(f, vec![one(0), one(1)]))).chain([(u, one(0)), (v, one(1))]).collect(),
            };
            let binds: Vec<(Name, Ast)> = binds.into_iter().filter(|b| free.contains(&b.0)).collect();
            let id = self.items[i].id.clone();
            let mut k = 0;
            let parts = three.map(|a| {
                let n = self.names.id(&format!("item {id} tint {k} "));
                self.grow();
                self.put(n, Some(vars.clone()), Ok(Ast::With(Box::new(a), binds.clone())), i);
                k += 1;
                n
            });
            self.space.as_mut().unwrap().tints.insert(i, Tint { kind, parts, own: sheet.is_some() });
        }
        // who reads whom has changed
        self.connect();
    }

    /// the colour of an item for the card, with the numbers as they are now
    pub fn paint(&mut self, i: usize, used: &mut Vec<u32>) -> Option<Arc<Paint>> {
        let t = self.space.as_ref()?.tints.get(&i)?.clone();
        let before = self.begin_reading();
        let mut text = String::new();
        let mut numbers = vec![0.0, 0.0, 0.0, t.kind as f32];
        let mut codes = vec![];
        for &n in &t.parts {
            let params = self.defs[n as usize].params.clone().unwrap();
            codes.extend(self.instance(n, &params, &vec![Ty::Num; params.len()], &[]).ok().filter(|m| m.1 == Ty::Num).map(|m| m.0));
        }
        let mut fine = codes.len() == 3;
        // as one row of steps, or as functions
        for (k, &code) in codes.iter().enumerate().take(if fine { 3 } else { 0 }) {
            let code = self.codes[code as usize].clone();
            // (rounds that are the same are one loop there: a fractal of 625 of them is as long as one of 5)
            let flat = self.stretches(&[code], 3, 1).map(|s| s.flat);
            let Some((flat, s)) = flat.and_then(|f| crate::shade::source(&f).map(|s| (f, s))).filter(|(_, s)| s.text.lines().count() < LONGEST) else { fine = false; break };
            numbers[k] = numbers.len() as f32;
            crate::shade::numbers(&flat, &mut numbers);
            text += &s.text.replace("picked(", &format!("picked_{k}(")).replace("fn common_part(", &format!("fn common_{k}(")).replace("fn own(", &format!("fn own_{k}("));
        }
        if fine {
            let one = |k: usize| format!("    area.base = i32(number({k}));\n    let c{k} = own_{k}(common_{k}(x0, x1));\n");
            text += &format!("fn colour(x0: f32, x1: f32, x2: f32) -> vec3f {{\n    area.element = x2;\n{}{}{}    return vec3f(c0, c1, c2);\n}}\n", one(0), one(1), one(2));
        } else if codes.len() == 3 {
            numbers.truncate(4);
            if let Some(all) = crate::spell::three(self, [codes[0], codes[1], codes[2]], &mut numbers) { (text, fine) = (all, true) }
        }
        let shown = match t.kind {
            0 => "v / 255.0",
            1 => "from_hue(v)",
            2 => "from_lab(v)",
            3 => "from_lab(vec3f(v.x, max(v.y, 0.0) * cosine_deg(v.z), max(v.y, 0.0) * sine_deg(v.z)))",
            _ => "from_ok_hue(v)",
        };
        text += &format!("fn shown(v: vec3f) -> vec3f {{ return {shown}; }}\n");
        self.end_reading(before, used);
        fine.then(|| Arc::new(Paint { text, numbers, own: t.own }))
    }
}
