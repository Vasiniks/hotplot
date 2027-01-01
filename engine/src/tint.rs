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
    /// The same with numbers of two parts (twofold.rs), where 24 bits aren't enough for what the box shows: deep in a fractal. Until its program is
    /// there, the one above draws.
    pub fine: Option<Box<Paint>>,
}
/// so many of 1000 places may have another colour than they should
const MOST_WRONG: f64 = 20.0;
/// ... and about so many pixels lie beside each other
const PIXELS: f64 = 1000.0;
/// A colour formula of three parts at some places of the box: how many of 1000 the card would give another colour, with one number and with two for each
fn wrong(plans: &[crate::flat::Plan], kind: u8, view: &[f64; 6]) -> [f64; 2] {
    let work: f64 = plans.iter().map(|p| p.flat.work()).sum();
    let many = (192.0 * 3000.0 / work.max(1.0)).clamp(24.0, 192.0) as usize;
    let at = crate::shade::spread(many, [1.0; 2]);
    let on = |k: usize, t: f64| view[2 * k] + t * (view[2 * k + 1] - view[2 * k]);
    let (xs, ys): (Vec<f64>, Vec<f64>) = at.iter().map(|p| (on(0, p[0]), on(1, p[1]))).unzip();
    let zs = vec![on(2, 0.5); many];
    let vars = [&xs[..], &ys[..], &zs[..]];
    let mut off = [vec![false; many], vec![false; many]];
    for (first, p) in plans.iter().enumerate() {
        let (mut full, mut one, mut two) = (vec![], vec![], vec![]);
        p.all(&mut p.desk(), &vars, &mut full);
        p.as_card(&vars, false, &mut one);
        p.as_card(&vars, true, &mut two);
        let wide = p.flat.outs.len();
        for k in first..first + wide {
            // what can be seen of such a number, and how much of it is another colour
            let (low, high, most) = match (kind, k) { (0, _) => (0.0, 255.0, 8.0), (1 | 4, 0) => (f64::MIN, f64::MAX, 6.0), (3, 2) => (f64::MIN, f64::MAX, 6.0), (2, 1 | 2) => (-1.0, 1.0, 0.03), _ => (0.0, 1.0, 0.03) };
            for (off, got) in off.iter_mut().zip([&one, &two]) {
                for (n, off) in off.iter_mut().enumerate() {
                    let (a, b) = (full[n * wide + k - first], got[n * wide + k - first]);
                    *off |= a.is_nan() != b.is_nan() || (a.clamp(low, high) - b.clamp(low, high)).abs() > most;
                }
            }
        }
    }
    off.map(|o| 1000.0 * o.iter().filter(|o| **o).count() as f64 / many as f64)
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

/// the end of a function: the three parts, one by one or together
fn calls(many: usize, how: impl Fn(usize) -> String) -> String {
    let each: String = (0..many).map(|k| format!("    area.base = i32(number({k}));\n    let c{k} = {};\n", how(k))).collect();
    if many == 1 { format!("{each}    return three_now;\n}}\n") } else { format!("{each}    return vec3f(c0, c1, c2);\n}}\n") }
}
/// The colour with numbers of two parts, if that is better for what the box shows and can be done. Before the numbers of the formulas stand: where each
/// begins, the kind of colour, where the second parts begin, and for x and y from where the box goes, and how far.
fn finer(flats: Vec<crate::flat::Flat>, kind: u8, view: &[f64; 6], shown: &str) -> Option<Paint> {
    let plans: Vec<_> = flats.into_iter().map(crate::flat::Plan::new).collect();
    // The places themselves would be too few for the pixels. (Where the colour changes slowly, asking at some places wouldn't tell.)
    let few = [0, 1].iter().any(|&k| view[2 * k].abs().max(view[2 * k + 1].abs()) * f32::EPSILON as f64 > (view[2 * k + 1] - view[2 * k]) / PIXELS * 0.1);
    if !few {
        let [one, two] = wrong(&plans, kind, view);
        if one <= MOST_WRONG || two * 2.0 > one { return None }
    }
    let mut text = String::new();
    let (mut numbers, mut low) = (vec![0.0, 0.0, 0.0, kind as f32, 0.0], vec![0.0; 5]);
    for x in [view[0], view[1] - view[0], view[2], view[3] - view[2]] {
        let [h, l] = crate::twofold::parts(x);
        numbers.push(h);
        low.push(l);
    }
    for (k, p) in plans.iter().enumerate() {
        let f = &p.flat;
        text += &crate::twofold::source(f)?.text.replace("fn fine(", &format!("fn fine_{k}("));
        let from = numbers.len();
        numbers[k] = from as f32;
        crate::shade::numbers(f, &mut numbers);
        low.resize(numbers.len(), 0.0);
        let rows = from + f.given.len() + 2 * f.tables.len() + 2 * f.loops.len();
        for (at, x) in f.given.iter().enumerate().map(|(n, x)| (from + n, *x)).chain(f.rows.iter().enumerate().map(|(n, x)| (rows + n, *x))) {
            [numbers[at], low[at]] = crate::twofold::parts(x);
        }
    }
    numbers[4] = numbers.len() as f32;
    numbers.append(&mut low);
    text += "fn colour(x0: f32, x1: f32, x2: f32) -> vec3f {\n    area.element = x2;\n    area.fill.x = number(4);\n    area.line.w = eye.odd.z;\n    \
        let x = plus(number2(5), times(number2(6), fit(0.5, here_now.x * 0.5)));\n    let y = plus(number2(7), times(number2(8), fit(0.5, here_now.y * 0.5)));\n";
    text += &calls(plans.len(), |k| format!("fine_{k}(x, y)"));
    text += shown;
    text.push('\n');
    Some(Paint { text, numbers, own: false, fine: None })
}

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

    /// The steps of a colour's three parts: all in one if they have much in common, as a fractal's have all its rounds, else each by itself.
    fn colour_steps(&mut self, codes: &[u32]) -> Option<Vec<crate::flat::Flat>> {
        let codes: Vec<_> = codes.iter().map(|c| self.codes[*c as usize].clone()).collect();
        // (without what was only needed to find out which steps there are: the rounds look alike then)
        let each = codes.iter().map(|c| self.stretches(&[c.clone()], 3, 1).map(|s| s.flat.read())).collect::<Option<Vec<_>>>()?;
        let alone: f64 = each.iter().map(|f| f.work()).sum();
        let all = self.stretches(&codes, 3, 1).map(|s| s.flat.read().merged()).filter(|f| f.outs.len() == 3 && f.work() < 0.6 * alone);
        Some(match all { Some(f) => vec![f], None => each })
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
        let flats = if fine { self.colour_steps(&codes) } else { None }.unwrap_or_default();
        fine = !flats.is_empty();
        for (k, flat) in flats.iter().enumerate() {
            // (rounds that are the same are one loop there: a fractal of 625 of them is as long as one of 5)
            let Some(s) = crate::shade::source(flat).filter(|s| s.text.lines().count() < LONGEST) else { fine = false; break };
            numbers[k] = numbers.len() as f32;
            crate::shade::numbers(flat, &mut numbers);
            text += &s.text.replace("picked(", &format!("picked_{k}(")).replace("fn common_part(", &format!("fn common_{k}(")).replace("fn own(", &format!("fn own_{k}("));
        }
        if fine {
            text += "fn colour(x0: f32, x1: f32, x2: f32) -> vec3f {\n    area.element = x2;\n";
            text += &calls(flats.len(), |k| format!("own_{k}(common_{k}(x0, x1))"));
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
        let view = self.space.as_ref()?.view;
        let finer = (fine && !t.own).then(|| finer(flats, t.kind, &view, text.lines().last().unwrap())).flatten().map(Box::new);
        fine.then(|| Arc::new(Paint { text, numbers, own: t.own, fine: finer }))
    }
}

#[cfg(test)]
mod tests {
    use crate::graph::Graph;
    use crate::scene::{Scene, Sheet};
    use serde_json::json;

    const SIZE: (f64, f64) = (400.0, 400.0);
    /// `z=0` in a colour, from above; the last line is the colour C
    fn map(lines: &[&str], [x, y, wide]: [f64; 3]) -> Graph {
        let mut list: Vec<_> = lines.iter().enumerate().map(|(i, l)| json!({ "type": "expression", "id": i.to_string(), "latex": l, "color": "#000000" })).collect();
        list.push(json!({ "type": "expression", "id": "map", "latex": "z=0", "color": "#000000", "colorLatex": "C" }));
        let r = wide / 2.0;
        Graph::load(&json!({ "version": 11, "expressions": { "list": list }, "graph": { "product": "graphing-3d", "threeDMode": true, "perspectiveDistortion": 0, "showAxis3D": false, "showBox3D": false,
            "worldRotation3D": [0, -1, 0, 0, 0, 1, -1, 0, 0], "axis3D": [0, 0, 1], "viewport": { "xmin": x - r, "xmax": x + r, "ymin": y - r, "ymax": y + r, "zmin": -r, "zmax": r } } }), SIZE).unwrap()
    }
    fn paint(lines: &[&str], view: [f64; 3]) -> std::sync::Arc<super::Paint> {
        let mut g = map(lines, view);
        g.body(lines.len()).unwrap().1.paint.clone().expect("no colour that hangs on the place")
    }
    const FRACTAL: [&str; 6] = ["f(A)=(A.x^2-A.y^2+x,2A.xA.y+y)", "g(A)=f(f(f(f(f(A)))))", "h(A)=g(g(g(g(g(A)))))", "k(A)=h(h(h(h(h(A)))))",
        "I(A)=\\left\\{\\left|A\\right|<2:255,0\\right\\}", "C=\\operatorname{rgb}(I(h((0,0))),I(k((0,0))),I(k(k(k((0,0))))))"];

    /// the same pixels as 64 bits give, also where the card's own numbers are as far from each other as a hundred pixels are
    #[test]
    fn a_fractal_is_right_however_deep() {
        let Ok((mut gpu, adapter)) = pollster::block_on(crate::gpu::Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu { return }
        for (view, fine) in [([-0.5, 0.0, 3.0], false), ([-0.743643, 0.131825, 1e-4], true), ([-0.7436438, 0.1318259, 1e-5], true), ([-0.74364388, 0.1318259, 1e-6], true), ([-0.7436460306190346, 0.1318253477936717, 1e-8], true)] {
            assert_eq!(paint(&FRACTAL, view).fine.is_some(), fine, "{view:?}");
            let mut g = map(&FRACTAL, view);
            let mut sheet = Sheet::default();
            Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0).draw(&mut g, &mut sheet);
            let half = g.space.as_ref().unwrap().half(SIZE);
            let p = gpu.picture_of(&mut sheet, None, SIZE.0 as u32, SIZE.1 as u32);
            assert!(gpu.solids.as_ref().unwrap().all_taken(), "{view:?}: the card doesn't take the program");
            let (mut wrong, mut all) = (0, 0);
            let edge = half as i32 - 3;
            for py in -edge..edge {
                for px in -edge..edge {
                    let (x, y) = (view[0] + (px as f64 + 0.5) / half * view[2] / 2.0, view[1] - (py as f64 + 0.5) / half * view[2] / 2.0);
                    let (mut a, mut b, mut inside) = (0.0, 0.0, [false; 3]);
                    for n in 1..=375 {
                        (a, b) = (a * a - b * b + x, 2.0 * a * b + y);
                        if let Some(k) = [25, 125, 375].iter().position(|m| *m == n) { inside[k] = f64::hypot(a, b) < 2.0 }
                    }
                    let at = 4 * ((py + 200) as usize * 400 + (px + 200) as usize);
                    all += 1;
                    wrong += (0..3).any(|k| (p[at + k] > 128) != inside[k]) as usize;
                }
            }
            println!("{view:?}: {wrong} of {all} pixels");
            // (the last one is half dust: a place that is off by a millionth of a pixel gives another colour there)
            assert!(wrong * 100 < all * if view[2] < 1e-7 { 8 } else { 4 }, "{view:?}: {wrong} of {all} pixels are wrong");
        }
    }
    /// every kind of colour has a program of two parts that the card takes, and gives nearly the same picture with it where one is enough
    #[test]
    fn colours_of_two_parts() {
        let Ok((mut gpu, adapter)) = pollster::block_on(crate::gpu::Gpu::new(&wgpu::Instance::default(), None)) else { return };
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu { return }
        for l in ["rgb(127+127\\sin(900000x),127+127\\cos(900000y),90)", "hsv(360\\sin(300000x)+\\operatorname{floor}(300000y),\\frac{1}{1+x^2},1)", "okhsv(90\\ln(x+2)\\cdot 400000,0.9,0.8)",
            "oklab(0.7,0.2\\sin(300000x),0.2\\cos(300000y))", "oklch(0.7,0.2,300000xy)", "hsv(0,\\left\\{\\operatorname{mod}(300000x,1)<0.5:1\\right\\},1)", "rgb([0,90,255][\\operatorname{mod}(\\operatorname{floor}(300000x),3)+1],\\sum_{n=1}^{5}40\\sin(300000nx),\\sqrt{x}e^{y}200)"] {
            let line = format!("C=\\operatorname{{{}}}{}", l.split_once('(').unwrap().0, &l[l.find('(').unwrap()..]);
            let lines = [&*line];
            let mut g = map(&lines, [1.0, 1.0, 1e-5]);
            let p = g.body(1).unwrap().1.paint.clone().unwrap_or_else(|| panic!("{l}: no colour for the card"));
            assert!(p.fine.is_some(), "{l}");
            let mut sheet = Sheet::default();
            Scene::new(&g, (vec![[None; 3]; 1], vec![]), 1.0).draw(&mut g, &mut sheet);
            let p = gpu.picture_of(&mut sheet, None, SIZE.0 as u32, SIZE.1 as u32);
            assert!(gpu.solids.as_ref().unwrap().all_taken(), "{l}: the card doesn't take the program");
            assert!(p.chunks(4).filter(|p| p[0] < 250 || p[1] < 250 || p[2] < 250).count() > 20_000, "{l}: nothing is drawn");
        }
    }
    /// rounds that count themselves in a point, and take an element of a list of places by that
    #[test]
    fn rounds_that_count_themselves() {
        let p = paint(&["s=[B,B,A,A,A]\\operatorname{with}A=x+0.13,B=y+0.1", "f(a)=(r a.x(1-a.x),a.y+\\ln(\\left|r(1-2a.x)\\right|),a.z+1)\\operatorname{with}r=s[\\operatorname{mod}(a.z,5)+1]",
            "g(a)=f(f(f(f(f(f(f(f(f(f(a))))))))))", "h(a)=g(g(g(g(g(g(g(g(g(g(a))))))))))", "u=h((0.3,0,0)).y", "C=\\operatorname{rgb}(3u,-3u,90)"], [3.4, 3.4, 0.5]);
        assert!(p.text.contains("for (") && p.text.lines().count() < 400, "{} lines", p.text.lines().count());
        // and the three parts of the colour are worked out together
        assert!(p.text.contains("three_now = ") && !p.text.contains("common_1("));
    }
}
