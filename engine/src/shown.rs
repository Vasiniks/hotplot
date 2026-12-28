//! What Desmos writes below a formula, apart from a plain number, point or colour: as LaTeX, ready to be set. Where it stands and which
//! buttons go with it is the list's matter.
use crate::graph::{Graph, Kind};
use crate::parse::Ast;
use crate::things::{self, spread_in, Chance, Spread};
use crate::value::{Data, Fact, Thing, Ty, Val};

/// Two words, or a name and what it is worth: "Mean" and "2.5", "R^{2}" and "0.9982".
pub type Line = (String, String);

#[derive(Clone, Debug, PartialEq)]
pub enum Below {
    Nothing,
    /// "undefined", "empty list", "2 element list"
    Words(String),
    /// "= 1+2i"; of a list the first ones, and how many there are
    Values(Vec<String>, usize),
    /// "= " a matrix and its size, "2 × 3"
    Matrix(Vec<Vec<String>>),
    /// from ... to
    Interval([String; 2]),
    /// `T.null(1)`: with the choice of tails, unless it is a chi-square test
    Test(Tested),
    /// `ttest(L)`: buttons for both; what they show is None while they are closed or can't be worked out
    Sample { interval: Option<[String; 2]>, test: Option<Tested>, against: String, usual: &'static str },
    /// `chisqgof(L)`, `chisqtest(K,L)`
    Counts { table: Table, test: Option<Tested>, totals_differ: bool },
    /// `stats(L)`: always in sight, and the five numbers behind a button (with few digits over their little box plot)
    Stats { lines: Vec<Line>, five: Vec<Line>, marks: Vec<String> },
    /// a distribution
    Spread { summary: Vec<Line>, sample: Vec<Line>, range: Option<Range> },
    Fit { parameters: Vec<Line>, statistics: Vec<Line>, residuals: Option<String>, offers_log: bool },
}
/// p, degrees of freedom if it has them, and the score with its letter. `p` begins with "=" or "<"; the others may be "\mathrm{undefined}".
#[derive(Clone, Debug, PartialEq)]
pub struct Tested {
    pub p: String,
    pub freedom: Option<String>,
    pub score: Line,
    pub tails: bool,
}
/// observed counts row by row, what was expected, and what each adds to chi-square
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub wide: usize,
    pub seen: Vec<String>,
    pub expected: Vec<String>,
    pub parts: Vec<String>,
}
/// which part of a distribution is meant
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tails {
    Inner,
    Outer,
    Left,
    Right,
}
/// P(from <= x <= to) = chance
#[derive(Clone, Debug, PartialEq)]
pub struct Range {
    pub tails: Tails,
    /// both ends as numbers; of one tail the same twice
    pub ends: [f64; 2],
    /// the chance is given and the ends are looked for
    pub looked_for: bool,
    /// what stands in an end that nobody has written
    pub usual: [String; 2],
    /// from is larger than to: the signs are turned around
    pub turned: bool,
    pub chance: Option<String>,
}

fn chance_of(s: &Spread, tails: Tails, [a, b]: [f64; 2]) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    match tails {
        Tails::Inner => s.between(a.min(b), a.max(b)),
        Tails::Outer => s.between(f64::NEG_INFINITY, a) + s.between(b, f64::INFINITY),
        Tails::Left => s.between(f64::NEG_INFINITY, a),
        Tails::Right => s.between(a, f64::INFINITY),
    }
}

const UNDEFINED: &str = "\\mathrm{undefined}";

fn trimmed(t: String) -> String {
    if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').into() } else { t }
}
fn special(x: f64) -> Option<String> {
    if x.is_nan() { Some(UNDEFINED.into()) } else if x.is_infinite() { Some(if x > 0.0 { "\\infty" } else { "-\\infty" }.into()) } else if x == 0.0 { Some("0".into()) } else { None }
}
fn with_power(x: f64, places: usize) -> String {
    let t = format!("{x:.places$e}");
    let (m, e) = t.split_once('e').unwrap();
    format!("{}\\times 10^{{{e}}}", trimmed(m.into()))
}
/// `digits` of a number, shorter below 1: 4 in tests and chances, 7 in `stats`, 3 for the ends of a range
pub fn brief(x: f64, digits: i32) -> String {
    if let Some(t) = special(x) {
        return t;
    }
    let size = x.abs();
    let whole: f64 = format!("{:.*e}", digits as usize - 1, size).parse().unwrap();
    if size < 1e-4 || whole >= 10f64.powi(digits.min(6)) && (digits < 7 || size >= 1e6) {
        return with_power(x, 1);
    }
    let e = size.log10().floor() as i32;
    let places = if e >= 0 {
        digits - 1 - e
    } else {
        // 0.9951 would look like 1
        (digits - 1).max(-e) + (size >= 0.995 * 10f64.powi(e + 1)) as i32
    };
    trimmed(format!("{x:.*}", places.max(0) as usize))
}
/// the statistics of a regression: 4 digits
pub fn statistic(x: f64) -> String {
    if let Some(t) = special(x) {
        return t;
    }
    let size = x.abs();
    if !(1e-6..1e4).contains(&size) { with_power(x, 2) } else { trimmed(format!("{x:.*}", (3 - size.log10().floor() as i32).max(0) as usize)) }
}
/// a cell of a matrix: 4 digits, at most 3 behind the point
fn cell(x: f64) -> String {
    if let Some(t) = special(x) {
        return t;
    }
    let size = x.abs();
    if !(1e-3..9999.5).contains(&size) { with_power(x, 2) } else { trimmed(format!("{x:.*}", (3 - size.log10().floor() as i32).clamp(0, 3) as usize)) }
}
/// a parameter of a regression
pub fn parameter(x: f64) -> String {
    if let Some(t) = special(x) {
        return t;
    }
    let size = x.abs();
    let e = size.log10().floor() as i32;
    if !(1e-6..=1e9).contains(&size) { with_power(x, 5) } else { trimmed(format!("{x:.*}", if e >= 0 { (8 - e).clamp(0, 5) } else { 5 - e } as usize)) }
}
/// 12 digits, as a number alone in its row
fn alone(x: f64) -> String {
    if let Some(t) = special(x) {
        return if x.is_infinite() { UNDEFINED.into() } else { t };
    }
    let size = x.abs();
    if !(1e-6..=1e9).contains(&size) { with_power(x, 10) } else { trimmed(format!("{x:.*}", (11 - size.log10().floor() as i32).max(0) as usize)) }
}
/// both parts of a complex number: 8 places alone, 4 digits in a list
fn part_of_complex(x: f64, in_list: bool) -> String {
    if x.is_nan() {
        return "undefined".into();
    }
    if in_list {
        return statistic(x);
    }
    let size = x.abs();
    if size == 0.0 { "0".into() } else if !(1e-4..=1e6).contains(&size) { with_power(x, 4) } else { trimmed(format!("{x:.*}", (8 - size.log10().floor() as i32).min(8).max(0) as usize)) }
}
fn line(name: &str, value: String) -> Line {
    (name.into(), value)
}
fn facts_of(v: &Val, i: usize) -> Vec<f64> {
    if let Val::Thing(d) = v { if let Data::Facts(_, f) = &**d { if let Some(Fact::Many(l)) = f.get(i) { return l.clone(); } } }
    vec![]
}

impl Graph {
    /// What stands below the formula of item `i`. Nothing for what a number, point, list of them or colour shows, and for an item in error.
    /// `most`: how many values of a list are asked for
    pub fn below(&mut self, i: usize, most: usize) -> Below {
        if self.says(i).error.is_some() {
            return Below::Nothing;
        }
        let Some(d) = self.items[i].def.filter(|&d| self.defs[d as usize].params.is_none()) else { return Below::Nothing };
        if self.items[i].kind == Kind::Regression {
            return self.below_fit(i, d);
        }
        // a function that shows more than its value does so where it stands itself, alone or with a name
        let direct = match self.defs[d as usize].ast.as_deref() {
            Some(Ast::Foreign(n, _)) if n == "stats" => return self.below_stats(i),
            Some(Ast::Extra(f, _)) => crate::extra::ALL[*f as usize].name,
            _ => "",
        };
        let Some((ty, v)) = self.value_shown(i) else { return Below::Nothing };
        let count = |n: usize| Below::Words(if n == 0 { "empty list".into() } else { format!("{n} element list") });
        let Ty::Thing(kind) = ty else {
            return match ty {
                Ty::Things(Thing::Complex | Thing::Angle) if v.len() > 0 => Below::Values((0..v.len().min(most)).map(|k| self.one(&v.at(k), true)).collect(), v.len()),
                Ty::Things(Thing::Spread) => Below::Nothing,
                Ty::Conds | Ty::Things(_) => count(v.len()),
                _ => Below::Nothing,
            };
        };
        match kind {
            Thing::Complex | Thing::Angle => {
                let t = self.one(&v, false);
                if t.contains("undefined") { Below::Words("undefined".into()) } else { Below::Values(vec![t], 1) }
            }
            Thing::Matrix => {
                let m = things::Rows::of(&v);
                if m.cells.iter().any(|c| !c.v().is_finite()) || m.cells.is_empty() {
                    return Below::Words("undefined".into());
                }
                // one that is written out in numbers says nothing new
                let l = self.items[i].json["latex"].as_str().unwrap_or("");
                if l.split_once('=').map_or(l, |l| l.1).trim().strip_prefix("\\begin{bmatrix}").and_then(|l| l.strip_suffix("\\end{bmatrix}")).is_some_and(|l| l.chars().all(|c| c.is_ascii_digit() || " .-&\\".contains(c))) {
                    return Below::Nothing;
                }
                Below::Matrix(m.cells.chunks(m.wide).map(|r| r.iter().map(|c| cell(c.v())).collect()).collect())
            }
            Thing::Interval => Below::Interval(["lower", "upper"].map(|n| brief(things::ask(n, &v), 4))),
            Thing::TTest | Thing::ZTest => Below::Test(self.tested(i, &v, kind)),
            Thing::Fit | Thing::Independence if direct.starts_with("chisq") => self.below_counts(i, &v, kind),
            Thing::Spread if direct.ends_with("dist") => spread_in(&v).map_or(Below::Nothing, |s| self.below_spread(i, s)),
            _ if direct.ends_with("test") => self.below_sample(i, &v, kind),
            _ => Below::Nothing,
        }
    }

    fn one(&self, v: &Val, in_list: bool) -> String {
        let Val::Thing(d) = v else { return UNDEFINED.into() };
        if d.is_complex() {
            return crate::print::complex_text(d.fact(0).v(), d.fact(1).v(), &|x| part_of_complex(x, in_list));
        }
        let x = things::degrees(v).v();
        if in_list { statistic(x) } else { alone(x) } .replace(UNDEFINED, "undefined") + if x.is_finite() { "\\degree" } else { "" }
    }

    fn tested(&self, i: usize, v: &Val, kind: Thing) -> Tested {
        let chi = matches!(kind, Thing::Fit | Thing::Independence);
        let p = match self.items[i].json["inference"]["significance"]["tails"].as_str() {
            Some("left") if !chi => "pleft",
            Some("right") if !chi => "pright",
            _ => "p",
        };
        let p = things::ask(p, v);
        let freedom = Some(things::ask("dof", v)).filter(|f| !f.is_nan());
        Tested {
            p: if p < 1e-4 { "<0.0001".into() } else { format!("={}", brief(p, 4)) },
            score: (if chi { "\\chi^{2}" } else if freedom.is_some() || kind == Thing::TTest { "t" } else { "z" }.into(), brief(things::ask("score", v), 4)),
            freedom: freedom.map(|f| brief(f, 4)),
            tails: !chi,
        }
    }
    /// a number that is written into a small field of an item: its usual one if there is none. None: that can't be read, or has a name without a value.
    fn written(&mut self, i: usize, part: &str, usual: f64) -> Option<f64> {
        let Some(d) = self.items[i].parts.iter().find(|p| p.0 == part).map(|p| p.1) else { return Some(usual) };
        if self.kind_of(d).is_err() {
            return None;
        }
        self.fresh(d);
        Some(if let Val::Num(n) = &self.defs[d as usize].val { n.v() } else { f64::NAN })
    }
    fn below_sample(&mut self, i: usize, v: &Val, kind: Thing) -> Below {
        let how = self.items[i].json["inference"].clone();
        let interval = if how["confidence"]["show"] == true { self.written(i, "level", 0.95) } else { None };
        let interval = interval.map(|level| match things::conf(v, level) {
            Ok(c) => ["lower", "upper"].map(|n| brief(things::ask(n, &c), 4)),
            Err(_) => [UNDEFINED; 2].map(String::from),
        });
        let part = kind == Thing::PartZ;
        let null = if how["significance"]["show"] == true { self.written(i, "against", if part { 0.5 } else { 0.0 }) } else { None };
        let test = null.map(|x| {
            let t = things::null(v, x);
            let kind = if let Val::Thing(d) = &t { if let Data::Facts(k, _) = &**d { *k } else { Thing::ZTest } } else { Thing::ZTest };
            self.tested(i, &t, kind)
        });
        let against = match kind {
            Thing::MeanT | Thing::MeanZ => "\\mu=",
            Thing::MeansT | Thing::MeansZ => "\\mu_{1}-\\mu_{2}=",
            Thing::PartZ => "p=",
            Thing::PartsZ => "p_{1}-p_{2}=",
            _ => "",
        };
        Below::Sample { interval, test, against: against.into(), usual: if part { "0.5" } else { "0" } }
    }
    fn below_counts(&mut self, i: usize, v: &Val, kind: Thing) -> Below {
        let [seen, expected, parts] = [3, 4, 5].map(|k| facts_of(v, k));
        let all = |l: &[f64]| l.iter().map(|&x| statistic(x)).collect::<Vec<_>>();
        let table = Table { wide: if kind == Thing::Fit { seen.len() } else { things::fact(v, 6) as usize }, seen: all(&seen), expected: all(&expected), parts: all(&parts) };
        let open = self.items[i].json["inference"]["significance"]["show"] == true;
        let given = self.items[i].def.and_then(|d| self.defs[d as usize].ast.clone()).and_then(|a| if let Ast::Extra(_, args) = &*a { args.get(1).cloned() } else { None });
        let mut totals_differ = false;
        if let (Thing::Fit, Some(a)) = (kind, given) {
            let n = self.names.id(&format!("item {} expected ", self.items[i].id));
            self.grow();
            if self.defs[n as usize].ast.is_none() {
                self.link(n, &a);
                self.put(n, None, Ok(a), usize::MAX);
            }
            self.fresh(n);
            let wanted = &self.defs[n as usize].val;
            let sum = |l: &mut dyn Iterator<Item = f64>| l.sum::<f64>();
            let (a, b) = (sum(&mut seen.iter().copied()), if let Val::Nums(l) = wanted { sum(&mut l.iter().map(|n| n.v())) } else { f64::NAN });
            totals_differ = (a - b).abs() > 1e-9 * a.abs().max(b.abs());
        }
        Below::Counts { table, test: open.then(|| self.tested(i, v, kind)), totals_differ }
    }
    fn below_stats(&mut self, i: usize) -> Below {
        let Some(Val::Nums(l)) = self.part_as_is(i, "data") else { return Below::Nothing };
        let mut l: Vec<f64> = l.iter().map(|n| n.v()).collect();
        l.sort_by(f64::total_cmp);
        let bad = l.iter().any(|x| x.is_nan());
        let n = l.len() as f64;
        let mean = l.iter().sum::<f64>() / n;
        let squares = l.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>();
        let five = if bad { [f64::NAN; 5] } else { let q = crate::extra::quartiles(&l); [l[0], q[0], q[1], q[2], l[l.len() - 1]] };
        let or = |x: f64| if bad { UNDEFINED.into() } else { brief(x, 7) };
        Below::Stats {
            lines: vec![line("Count", or(n)), line("Mean", or(mean)), line("Median", or(five[2])), line("Standard Deviation", or((squares / (n - 1.0)).sqrt())), line("Population Standard Dev", or((squares / n).sqrt()))],
            five: ["Min", "Q1", "Median", "Q3", "Max"].iter().zip(five).map(|(n, x)| line(n, or(x))).collect(),
            marks: five.map(|x| brief(x, 4)).to_vec(),
        }
    }
    fn below_spread(&mut self, i: usize, s: &Spread) -> Below {
        let few = |x: f64| brief(x, 4);
        let summary = vec![line("Mean", few(s.mean())), line("Median", few(s.median())), line("Standard Deviation", few(s.var().sqrt())), line("Variance", few(s.var()))];
        // weights that are whole numbers count something
        let mut sample = vec![];
        if s.kind == Chance::Discrete && s.weights.fract() == 0.0 {
            let n = s.weights;
            sample = vec![line("Count", few(n)), line("Sample Standard Dev", few((s.var() * n / (n - 1.0)).sqrt()))];
        }
        let range = (self.items[i].json["cdf"]["show"] == true).then(|| {
            let (tails, far, [a, b]) = self.range_ends(i, s);
            let ends = [a, b].map(|v| v.unwrap_or(f64::NAN));
            let chance = Some(chance_of(s, tails, ends)).filter(|c| !c.is_nan());
            Range { tails, ends, looked_for: self.looks_for_ends(i, s), usual: far.map(|x| brief(x, 3)), turned: tails == Tails::Inner && ends[0] > ends[1], chance: chance.map(few) }
        });
        Below::Spread { summary, sample, range }
    }
    fn looks_for_ends(&self, i: usize, s: &Spread) -> bool {
        self.items[i].json["cdf"]["compute"] == "bounds" && !s.single()
    }
    /// the chosen part of a distribution: its kind, what stands in ends that nobody has written, and the ends (None: in error)
    fn range_ends(&mut self, i: usize, s: &Spread) -> (Tails, [f64; 2], [Option<f64>; 2]) {
        let tails = match self.items[i].json["cdf"]["tails"].as_str() { Some("outer") => Tails::Outer, Some("left") => Tails::Left, Some("right") => Tails::Right, _ => Tails::Inner };
        let one = matches!(tails, Tails::Left | Tails::Right);
        let usual = if one { [s.median(); 2] } else { s.usual_range() };
        if self.looks_for_ends(i, s) {
            if !self.items[i].parts.iter().any(|p| p.0 == "chance") {
                return (tails, usual, usual.map(Some));
            }
            let p = self.written(i, "chance", 0.0);
            let at = match tails { Tails::Inner => [(-0.5, 0.5), (0.5, 0.5)], Tails::Outer => [(0.5, 0.0), (-0.5, 1.0)], Tails::Left => [(1.0, 0.0); 2], Tails::Right => [(-1.0, 1.0); 2] };
            return (tails, usual, at.map(|(k, from)| p.map(|p| s.inverse(from + k * p))));
        }
        if one {
            let a = self.written(i, "least", usual[0]);
            return (tails, usual, [a; 2]);
        }
        let ends = ["least", "most"].map(|p| self.items[i].parts.iter().find(|q| q.0 == p).map(|p| p.1).is_some_and(|d| self.kind_of(d).is_ok()));
        let far = if ends == [false; 2] { usual } else { [f64::NEG_INFINITY, f64::INFINITY] };
        (tails, far, [(0, "least"), (1, "most")].map(|(k, p)| self.written(i, p, far[k])))
    }
    /// the same as stretches of the axis, for the paper
    pub fn chosen_ranges(&mut self, i: usize, s: &Spread) -> Vec<[f64; 2]> {
        let (tails, _, ends) = self.range_ends(i, s);
        let [Some(a), Some(b)] = ends else { return vec![] };
        if a.is_nan() || b.is_nan() {
            return vec![];
        }
        match tails {
            Tails::Inner => vec![[a.min(b), a.max(b)]],
            Tails::Outer => vec![[f64::NEG_INFINITY, a], [b, f64::INFINITY]],
            Tails::Left => vec![[f64::NEG_INFINITY, a]],
            Tails::Right => vec![[a, f64::INFINITY]],
        }
    }

    /// how wide a confidence interval is drawn: 1 for twice the standard error, or as many of them as 95% take with few degrees of freedom
    pub fn reach_of_interval(&mut self, i: usize) -> f64 {
        let Some(v) = self.value_shown(i).map(|v| v.1) else { return f64::NAN };
        let direct = matches!(&v, Val::Thing(d) if matches!(&**d, Data::Facts(Thing::Interval, _)));
        let level = if direct { 0.95 } else { self.written(i, "level", 0.95).unwrap_or(f64::NAN) };
        let c = if direct { v } else { things::conf(&v, level).unwrap_or(Val::Num(crate::num::NAN)) };
        if !matches!(c, Val::Thing(_)) {
            return f64::NAN;
        }
        let [low, high, error, freedom] = [0, 1, 2, 3].map(|k| things::fact(&c, k));
        let most = if freedom.is_finite() { Spread::new(Chance::T, [freedom, 0.0, 1.0]).inverse(0.975) } else { 2.0 };
        (high - low) / 2.0 / error / most
    }
    /// The numbers behind a small button, with more digits than the row shows, and what each adds to the list ("@" stands for the item's name).
    /// 0: of a confidence interval, 1: of a test, 2: the chance of a range, 3 and 4: its ends. A name between dollars is set as a formula.
    pub fn numbers(&mut self, i: usize, which: u8) -> Vec<[String; 3]> {
        let Some((_, v)) = self.value_shown(i) else { return vec![] };
        let five = |x: f64| special(x).unwrap_or_else(|| if x.abs() < 1e-5 { brief(x, 5) } else { trimmed(format!("{x:.5}")) });
        if which >= 2 {
            let Some(s) = spread_in(&v).cloned() else { return vec![] };
            let (tails, _, ends) = self.range_ends(i, &s);
            let ends = ends.map(|e| e.unwrap_or(f64::NAN));
            let (name, x) = match which { 2 => ("Cumulative Probability:", chance_of(&s, tails, ends)), 3 => ("Lower Bound:", ends[0]), _ => ("Upper Bound:", ends[1]) };
            return vec![[name.into(), alone(x), alone(x)]];
        }
        let (kind, how) = (if let Val::Thing(d) = &v { if let Data::Facts(k, _) = &**d { *k } else { return vec![] } } else { return vec![] }, self.items[i].json["inference"].clone());
        let written = |k: &str, or: &str| how[if k == "level" { "confidence" } else { "significance" }][if k == "level" { "confidenceLevel" } else { "hypothesis" }].as_str().filter(|l| !l.is_empty()).unwrap_or(or).to_string();
        let chi = matches!(kind, Thing::Fit | Thing::Independence);
        let direct = matches!(kind, Thing::Interval | Thing::TTest | Thing::ZTest) || chi;
        let usual = if kind == Thing::PartZ { 0.5 } else { 0.0 };
        if which == 0 {
            let Some(level) = self.written(i, "level", 0.95) else { return vec![] };
            let at = if direct { Ok(v.clone()) } else { things::conf(&v, level) };
            let facts = if direct { [f64::NAN; 2] } else { at.as_ref().map_or([f64::NAN; 2], |c| [things::fact(c, 2), things::fact(c, 3)]) };
            let call = if direct { String::new() } else { format!(".\\operatorname{{conf}}\\left({}\\right)", written("level", "0.95")) };
            let mut out = vec![];
            for (n, name) in [("lower", "Lower bound"), ("upper", "Upper bound"), ("estimate", "Point estimate"), ("stderr", "Standard error"), ("dof", "Degrees of freedom")] {
                let end = matches!(n, "lower" | "upper");
                let x = match n { _ if end => at.as_ref().map_or(f64::NAN, |c| things::ask(n, c)), "stderr" => facts[0], "dof" => facts[1], _ if direct => f64::NAN, _ => things::ask(n, &v) };
                if end || !x.is_nan() {
                    out.push([name.into(), five(x), format!("@{}.\\operatorname{{{n}}}", if end { &call } else { "" })]);
                }
            }
            return out;
        }
        let Some(against) = self.written(i, "against", usual) else { return vec![] };
        let t = if direct { v.clone() } else { things::null(&v, against) };
        let call = if direct { String::new() } else { format!(".\\operatorname{{null}}\\left({}\\right)", written("against", if usual == 0.5 { "0.5" } else { "0" })) };
        let part = match how["significance"]["tails"].as_str() { Some("left") if !chi => "pleft", Some("right") if !chi => "pright", _ => "p" };
        let freedom = [things::ask("dof", &t), things::ask("dof", &v)].into_iter().find(|f| !f.is_nan());
        let mut out = vec![];
        if let Some(f) = freedom {
            out.push(["Degrees of freedom".into(), five(f), "@.\\operatorname{dof}".into()]);
        }
        let score = if chi { "$\\chi^{2}$" } else if freedom.is_some() || kind == Thing::TTest { "$t$-score" } else { "$z$-score" };
        out.push([score.into(), five(things::ask("score", &t)), format!("@{call}.\\operatorname{{score}}")]);
        out.push(["$p$-value".into(), five(things::ask(part, &t)), if part == "p" { format!("@{call}.p") } else { format!("@{call}.\\operatorname{{{part}}}") }]);
        out
    }
    /// the parameters of a regression as they are
    pub fn parameters(&mut self, i: usize) -> Vec<f64> {
        match self.items[i].def.and_then(|d| self.fitted(d)).as_deref() { Some(Data::Fitted(f)) => f.params.clone(), _ => vec![] }
    }
    fn below_fit(&mut self, i: usize, d: u32) -> Below {
        let Some(found) = self.fitted(d) else { return Below::Nothing };
        let Data::Fitted(f) = &*found else { return Below::Nothing };
        let plan = self.fits[&d].clone();
        let name = |n: u32| self.names.list[n as usize].clone();
        let mut statistics: Vec<Line> = f.statistics.iter().map(|(n, x)| line(match *n { "Rsquared" | "rsquared" => "R^{2}", n => n }, statistic(*x))).collect();
        statistics.sort_by_key(|l| l.0 == "r");
        let residuals = plan.residual.map(name).or_else(|| self.items[i].json["residualVariable"].as_str().map(String::from));
        Below::Fit { parameters: plan.params.iter().zip(&f.params).map(|(&n, &x)| (name(n), parameter(x))).collect(), statistics, residuals, offers_log: f.suggests_log }
    }

    /// The names Desmos writes under the arguments of a function, and what those that are left out count as: "mean" and "0" for `normaldist()`.
    /// None: it is written in the formula. A function of one argument has a name for it only while it is left out.
    pub fn inputs(&self, i: usize) -> Vec<(&'static str, Option<&'static str>)> {
        let Some(ast) = self.items[i].def.and_then(|d| self.defs[d as usize].ast.as_deref()) else { return vec![] };
        let (name, count) = match ast {
            Ast::Extra(f, args) => (crate::extra::ALL[*f as usize].name, args.len()),
            Ast::Foreign(n, args) => (&n[..], args.len()),
            _ => return vec![],
        };
        const NUMBERS: usize = 3;
        let all: &[(&str, &str)] = match name {
            "normaldist" => &[("mean", "0"), ("stdev", "1")],
            "tdist" => &[("degrees of freedom", ""), ("shift", "0"), ("scale", "1")],
            "uniformdist" => &[("minimum", "0"), ("maximum", "1")],
            "binomialdist" => &[("trials", ""), ("success probability", "0.5")],
            "discretedist" => &[("values", ""), ("weights", "")],
            "geodist" if count == 0 => &[("success probability", "0.5")],
            "histogram" | "dotplot" => &[("data set", ""), ("bin width", "1")],
            "ttest" if count >= NUMBERS => &[("sample size", ""), ("mean", ""), ("stdev", "")],
            "ztest" if count == NUMBERS || count >= 6 => &[("sample size", ""), ("mean", ""), ("pop stdev", "")],
            "zproptest" => &[("successes", ""), ("sample size", "")],
            _ => &[],
        };
        all.iter().enumerate().map(|(k, &(n, usual))| (n, Some(usual).filter(|u| k >= count && !u.is_empty()))).collect()
    }
}
