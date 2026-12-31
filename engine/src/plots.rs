//! What an item puts on the paper besides curves, points, shapes and pictures: columns of a table, histograms, dot plots, box plots
//! and distributions. Worked out here as plain numbers in the units of the graph; how they look is the paper's matter.
use crate::extra::quartiles;
use crate::graph::{Graph, Kind};
use crate::parse::Ast;
use crate::things::{spread_in, Chance, Spread};
use crate::value::Val;

/// In the coordinates of the graph. For a plot that stands on the y axis (`vizProps.alignedAxis` is "y") x and y are already swapped.
#[derive(Clone, Debug, PartialEq)]
pub enum Plot {
    /// A column of a table over its first one. `column`: place in `Item::columns`, which has the colour and the sizes.
    /// One point per row; a row without a value is [NAN, NAN]: no point there, and the line has a gap.
    Column { column: usize, points: Vec<[f64; 2]> },
    /// two opposite corners of each bar; empty bins have none. A bar stands on the axis.
    Bars(Vec<[[f64; 2]; 2]>),
    /// the middles of the dots, stacked from 1 up
    Dots(Vec<[f64; 2]>),
    Box {
        /// least, first quartile, median, third quartile, most: without the outliers when those are drawn as dots
        marks: [f64; 5],
        outliers: Vec<f64>,
        /// where the middle of the box is on the other axis, and how high it is
        offset: f64,
        breadth: f64,
        /// it lies along the y axis
        upright: bool,
    },
    /// A distribution that has a density, or the cumulative curve of any (then in steps for one of single values). [NAN, NAN]: a gap.
    /// `shaded`: closed areas under the curve, the chosen range.
    Density { line: Vec<[f64; 2]>, shaded: Vec<Vec<[f64; 2]>> },
    /// A distribution of single values. `chosen`: with a range, true for the dots in it (filled, on a stem from the axis), false for
    /// the others (hollow); without a range all are plain dots.
    Chances { dots: Vec<[f64; 2]>, chosen: Option<Vec<bool>> },
}
impl Plot {
    /// a column of a table whose points can be moved; `item`: the table
    pub fn holds(&self, item: &serde_json::Value) -> bool {
        matches!(self, Plot::Column { column, .. } if matches!(item["columns"][*column]["dragMode"].as_str(), Some("X" | "Y" | "XY")))
    }
}

/// how the paper is stretched around something
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    /// across and upwards on their own
    Free,
    /// units stay as long in both ways; so much of the width as room at each side
    Even(f64),
}

impl Graph {
    /// how far a plot of data or a distribution reaches, for "Zoom Fit"
    pub fn reach(&mut self, i: usize) -> Option<([f64; 2], [f64; 2], Fit)> {
        let ends = |p: &[[f64; 2]]| {
            let side = |k: usize| p.iter().map(|p| p[k]).filter(|v| v.is_finite()).fold([f64::INFINITY, f64::NEG_INFINITY], |s, v| [s[0].min(v), s[1].max(v)]);
            Some([side(0), side(1)]).filter(|s| s[0][0].is_finite() && s[1][0].is_finite())
        };
        if self.items[i].kind == Kind::Plot {
            let counts = !matches!(self.items[i].json["vizProps"]["histogramMode"].as_str(), Some("relative" | "density"));
            return match self.data_plot(i).into_iter().next()? {
                Plot::Bars(b) => { let [x, y] = ends(&b.concat())?; Some((x, y, if counts { Fit::Even(0.2) } else { Fit::Free })) }
                Plot::Dots(d) => { let [x, y] = ends(&d)?; Some(([x[0] - 0.5, x[1] + 0.5], [0.0, y[1]], Fit::Even(0.2))) }
                Plot::Box { marks, outliers, offset, breadth, upright } => {
                    let all: Vec<_> = marks.iter().chain(&outliers).map(|&v| [v, offset - breadth / 2.0]).chain([[marks[2], offset + breadth / 2.0]]).collect();
                    let [x, y] = ends(&all)?;
                    Some(if upright { (y, x, Fit::Even(0.5)) } else { (x, y, Fit::Even(0.5)) })
                }
                _ => None,
            };
        }
        let d = self.items[i].def?;
        self.fresh(d);
        let v = self.defs[d as usize].val.clone();
        let s = spread_in(&v)?;
        let [a, b, c] = s.p;
        let (m, w) = (s.mean(), s.var().sqrt());
        let x = match s.kind {
            Chance::Normal | Chance::Chi => [m - 2.0 * w, m + 2.0 * w],
            Chance::T => [b - 3.0 * c, b + 3.0 * c],
            Chance::Uniform => [a - (b - a) / 3.0, b + (b - a) / 3.0],
            Chance::Binomial => [0.0, a.round()],
            Chance::Poisson => [0.0, m + 3.0 * w],
            Chance::Geo => [0.0, -5.0 / (1.0 - a).ln()],
            Chance::Discrete => { let [x, _] = ends(&s.table.iter().map(|t| [t.0, 0.0]).collect::<Vec<_>>())?; let r = (x[1] - x[0]) / 10.0; [x[0] - r, x[1] + r] }
        };
        let top = if self.items[i].json["plotType"] == "cdf" { 1.0 } else {
            match s.kind {
                Chance::Discrete => s.table.iter().map(|t| t.1).fold(0.0, f64::max),
                _ if s.single() => (x[0].floor() as i64..=x[1].ceil() as i64).take(10_000).map(|k| s.pdf(k as f64)).fold(0.0, f64::max),
                _ => (0..=400).map(|k| s.pdf(x[0] + (x[1] - x[0]) * k as f64 / 400.0)).filter(|v| v.is_finite()).fold(0.0, f64::max),
            }
        };
        (x[1] > x[0] && top > 0.0).then_some((x, [0.0, top], Fit::Free))
    }

    /// What item `i` draws. Empty for an item of another kind, for one in error and for a hidden one.
    pub fn plots(&mut self, i: usize) -> Vec<Plot> {
        if self.items[i].hidden {
            return vec![];
        }
        match self.items[i].kind {
            Kind::Table => self.table_plots(i),
            Kind::Plot => self.data_plot(i),
            Kind::Formula => self.spreads(i),
            _ => vec![],
        }
    }

    /// the value of a part of an item. None: it has none; undefined for one in error
    pub fn part_as_is(&mut self, i: usize, part: &str) -> Option<Val> {
        let d = self.items[i].parts.iter().find(|p| p.0 == part)?.1;
        if self.kind_of(d).is_err() {
            return Some(Val::undefined(crate::value::Ty::Num));
        }
        self.fresh(d);
        Some(self.defs[d as usize].val.clone())
    }
    /// a number of an item, its usual one if nothing is written there; NAN if it is something else
    fn number_part(&mut self, i: usize, part: &str, usual: f64) -> f64 {
        match self.part_as_is(i, part) {
            None => usual,
            Some(Val::Num(n)) => n.v(),
            Some(_) => f64::NAN,
        }
    }
    fn which_plot(&self, i: usize) -> Option<String> {
        match self.defs[self.items[i].def? as usize].ast.as_deref() {
            Some(Ast::Foreign(n, _)) => Some(n.clone()),
            _ => None,
        }
    }

    /// the mistake in the numbers of a histogram, dot plot or box plot
    pub fn plot_error(&mut self, i: usize) -> Option<String> {
        let name = self.which_plot(i)?;
        if !(self.number_part(i, "bin", 1.0) > 0.0) {
            return Some(format!("The second argument to '{name}' must be a positive number."));
        }
        [("offset", "offset"), ("breadth", "height")].into_iter().find(|p| self.number_part(i, p.0, 1.0).is_nan()).map(|p| format!("Invalid {}. Try using any number.", p.1))
    }

    fn data_plot(&mut self, i: usize) -> Vec<Plot> {
        if self.says(i).error.is_some() {
            return vec![];
        }
        let (Some(name), Some(Val::Nums(data))) = (self.which_plot(i), self.part_as_is(i, "data")) else { return vec![] };
        let mut data: Vec<f64> = data.iter().map(|n| n.v()).collect();
        let how = self.items[i].json["vizProps"].clone();
        let upright = how["alignedAxis"] == "y";
        let turned = |p: [f64; 2]| if upright { [p[1], p[0]] } else { p };
        let count = data.len() as f64;
        if name == "boxplot" {
            if data.is_empty() || data.iter().any(|v| v.is_nan()) {
                return vec![];
            }
            data.sort_by(f64::total_cmp);
            let [first, median, third] = quartiles(&data);
            let far = 1.5 * (third - first);
            let is_far = |v: f64| how["showBoxplotOutliers"] != false && (v < first - far || v > third + far);
            let (outliers, near): (Vec<f64>, Vec<f64>) = data.iter().partition(|v| is_far(**v));
            let marks = [near.first().copied().unwrap_or(first), first, median, third, near.last().copied().unwrap_or(third)];
            return vec![Plot::Box { marks, outliers, offset: self.number_part(i, "offset", 1.0), breadth: self.number_part(i, "breadth", 1.0), upright }];
        }
        let wide = self.number_part(i, "bin", 1.0);
        data.retain(|v| v.is_finite());
        data.sort_by(f64::total_cmp);
        // bin k begins at (k - shift) * wide
        let shift: f64 = if how["binAlignment"] == "left" { 0.0 } else { 0.5 };
        let mut bins: Vec<(f64, Vec<f64>)> = vec![];
        for v in data {
            let k = ((v + shift * wide) / wide).floor();
            match bins.last_mut() {
                Some(b) if b.0 == k => b.1.push(v),
                _ => bins.push((k, vec![v])),
            }
        }
        if name == "histogram" {
            let one = match how["histogramMode"].as_str() { Some("relative") => count, Some("density") => count * wide, _ => 1.0 };
            return vec![Plot::Bars(bins.iter().map(|(k, all)| [turned([(k - shift) * wide, 0.0]), turned([(k - shift + 1.0) * wide, all.len() as f64 / one])]).collect())];
        }
        let binned = how["dotplotXMode"] == "bin";
        let mut dots = vec![];
        for (k, all) in &bins {
            dots.extend(all.iter().enumerate().map(|(n, v)| turned([if binned { (k + 0.5 - shift) * wide } else { *v }, n as f64 + 1.0])));
        }
        vec![Plot::Dots(dots)]
    }

    /// What a distribution draws, or the list that normaldist([1,2]) makes. Only the function itself draws, alone or with a name.
    fn spreads(&mut self, i: usize) -> Vec<Plot> {
        let Some(d) = self.items[i].def.filter(|&d| self.defs[d as usize].params.is_none()) else { return vec![] };
        if !matches!(self.defs[d as usize].ast.as_deref(), Some(Ast::Extra(f, _)) if crate::extra::ALL[*f as usize].name.ends_with("dist")) || self.kind_of(d).is_err() {
            return vec![];
        }
        self.fresh(d);
        let v = self.defs[d as usize].val.clone();
        let summed = self.items[i].json["plotType"] == "cdf";
        if let Val::Things(all) = &v {
            // no sums and no ranges for several
            return if summed { vec![] } else { (0..all.len()).filter_map(|k| self.spread(spread_in(&v.at(k))?, false, None, true)).collect() };
        }
        let Some(s) = spread_in(&v) else { return vec![] };
        let ranges = (!summed && self.items[i].json["cdf"]["show"] == true).then(|| self.chosen_ranges(i, s)).filter(|r| !r.is_empty());
        self.spread(s, summed, ranges, false).into_iter().collect()
    }

    fn spread(&mut self, s: &Spread, summed: bool, ranges: Option<Vec<[f64; 2]>>, one_of_many: bool) -> Option<Plot> {
        // discretedist([1,0/0]) has no values, but draws what it can
        if !s.is_defined() && s.kind != Chance::Discrete {
            return None;
        }
        let [left, right, ..] = self.viewport;
        if s.single() {
            const MOST: usize = 10_000;
            let first = if s.kind == Chance::Geo { 1.0 } else { 0.0 };
            let last = if s.kind == Chance::Binomial && !one_of_many { s.p[0].round() } else { f64::INFINITY };
            let (from, to) = (left.floor().max(first), right.ceil().min(last));
            let places: Vec<f64> = match s.kind {
                Chance::Discrete => s.table.iter().map(|t| t.0).filter(|v| (left..=right).contains(v)).collect(),
                _ => (0..((to - from + 1.0).max(0.0) as usize).min(MOST)).map(|k| from + k as f64).collect(),
            };
            if summed {
                // steps: each reaches to the next value
                let (mut line, mut from) = (vec![], left);
                for v in places.into_iter().filter(|&v| v > left && v < right).chain([right]) {
                    let y = s.cdf(from);
                    line.extend([[from, y], [v, y], [f64::NAN; 2]]);
                    from = v;
                }
                line.pop();
                return Some(Plot::Density { line, shaded: vec![] });
            }
            let mut dots: Vec<[f64; 2]> = match s.kind {
                Chance::Discrete => s.table.iter().map(|t| [t.0, t.1]).filter(|t| places.contains(&t[0])).collect(),
                _ => places.iter().map(|&v| [v, s.pdf(v)]).collect(),
            };
            // up to the whole numbers inside, for discretedist too
            let chosen = ranges.map(|r| r.into_iter().map(|[a, b]| [a.ceil(), b.floor()]).collect::<Vec<_>>());
            if s.kind == Chance::Geo && left <= 0.0 && chosen.as_ref().is_some_and(|c| c.iter().any(|c| c[0] <= 0.0 && c[1] >= 0.0)) {
                dots.insert(0, [0.0, 0.0]);
            }
            let chosen = chosen.map(|c| dots.iter().map(|d| c.iter().any(|&[a, b]| a <= d[0] && d[0] <= b)).collect());
            return Some(Plot::Chances { dots, chosen });
        }
        let [a, b, c] = s.p;
        // cut where it is steep or ends, so that a narrow peak isn't missed
        let (middle, wide) = match s.kind { Chance::Normal => (a, b), Chance::T => (b, c), Chance::Chi => (0.0, a), _ => ((a + b) / 2.0, (b - a) / 2.0) };
        let ends = |from: f64, to: f64| -> Vec<f64> {
            let inner = [-8.0, -4.0, -2.0, -1.0, -0.5, 0.0, 0.5, 1.0, 2.0, 4.0, 8.0].map(|k| middle + k * wide);
            std::iter::once(from).chain(inner.into_iter().filter(|&v| from < v && v < to)).chain([to]).collect()
        };
        let start = if s.kind == Chance::Chi { left.max(0.0) } else { left };
        if summed {
            return Some(Plot::Density { line: self.sampled(&|x| s.cdf(x), &ends(start, right)), shaded: vec![] });
        }
        let line = self.sampled(&|x| s.pdf(x), &ends(start, right));
        let mut shaded = vec![];
        for [from, to] in ranges.into_iter().flatten().map(|r| [r[0].max(if s.kind == Chance::Uniform { start.max(a) } else { start }), r[1].min(right)]).filter(|r| r[0] < r[1]) {
            let mut area: Vec<[f64; 2]> = self.sampled(&|x| s.pdf(x), &ends(from, to)).into_iter().filter(|p| !p[0].is_nan()).collect();
            if let (Some(p), Some(q)) = (area.first().copied(), area.last().copied()) {
                area.extend([[q[0], 0.0], [p[0], 0.0]]);
                shaded.push(area);
            }
        }
        Some(Plot::Density { line, shaded })
    }
}
