//! Values and their kinds.
use crate::row::Row;
use crate::num::{Num, NAN};
use std::rc::Rc;

pub type Point = [Num; 2];
pub type Color = [Num; 3];
pub const NO_POINT: Point = [NAN, NAN];
pub const NO_COLOR: Color = [NAN, NAN, NAN];

/// Kinds that only a few functions make and read (things.rs). The order says nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    Complex,
    Matrix,
    /// a distribution
    Spread,
    /// what a test knows about its samples, before it is asked for anything
    MeanT, MeansT, SlopeT, MeanZ, MeansZ, PartZ, PartsZ,
    /// a finished test, a chi-square test, a confidence interval
    TTest, ZTest, Fit, Independence, Interval,
    /// 30\degree
    Angle,
    Tone,
    /// a point in space
    Space,
    /// what a regression has found; no formula sees it
    Fitted,
    /// objects of the geometry calculator (shapes.rs): kept as Facts, single numbers one after the other
    Circle,
    Arc,
    Line,
    Ray,
    Vector,
    /// an angle that was drawn: its corner, where it starts, how far it turns; and one with a direction
    Corner,
    Turning,
    /// objects of the 3D calculator (space.rs), kept the same way: a segment, a vector, a triangle, a sphere
    Stick,
    Arrow,
    Triangle,
    Globe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Num,
    Point,
    Polygon,
    Color,
    /// how transformPoint moves things (extra.rs); a side of a polygon. Both are kept as two points
    Turn,
    Segment,
    Nums,
    Points,
    Polygons,
    Colors,
    Turns,
    Segments,
    /// [] : a list of nothing in particular
    Empty,
    Action,
    /// a condition, and one per element
    Cond,
    Conds,
    Thing(Thing),
    Things(Thing),
}

impl Ty {
    /// a number of its own for each kind
    pub fn number(self) -> u64 {
        let plain = [Ty::Num, Ty::Point, Ty::Polygon, Ty::Color, Ty::Turn, Ty::Segment, Ty::Nums, Ty::Points, Ty::Polygons, Ty::Colors, Ty::Turns, Ty::Segments, Ty::Empty, Ty::Action, Ty::Cond, Ty::Conds];
        match self {
            Ty::Thing(t) => 32 + t as u64,
            Ty::Things(t) => 64 + t as u64,
            t => plain.iter().position(|p| *p == t).unwrap() as u64,
        }
    }
    pub fn list(self) -> Ty {
        match self {
            Ty::Num => Ty::Nums,
            Ty::Point => Ty::Points,
            Ty::Polygon => Ty::Polygons,
            Ty::Color => Ty::Colors,
            Ty::Turn => Ty::Turns,
            Ty::Segment => Ty::Segments,
            Ty::Cond => Ty::Conds,
            Ty::Thing(t) => Ty::Things(t),
            t => t,
        }
    }
    pub fn element(self) -> Ty {
        match self {
            Ty::Nums => Ty::Num,
            Ty::Points => Ty::Point,
            Ty::Polygons => Ty::Polygon,
            Ty::Colors => Ty::Color,
            Ty::Turns => Ty::Turn,
            Ty::Segments => Ty::Segment,
            Ty::Conds => Ty::Cond,
            Ty::Things(t) => Ty::Thing(t),
            t => t,
        }
    }
    pub fn is_list(self) -> bool {
        matches!(self, Ty::Nums | Ty::Points | Ty::Polygons | Ty::Colors | Ty::Turns | Ty::Segments | Ty::Conds | Ty::Things(_))
    }
    pub fn text(self) -> &'static str {
        match self {
            Ty::Num => "a number",
            Ty::Point => "a point",
            Ty::Polygon => "a polygon",
            Ty::Color => "a color",
            Ty::Turn => "a transformation",
            Ty::Segment => "a segment",
            Ty::Turns => "a list of transformations",
            Ty::Segments => "a list of segments",
            Ty::Nums => "a list of numbers",
            Ty::Points => "a list of points",
            Ty::Polygons => "a list of polygons",
            Ty::Colors => "a list of colors",
            Ty::Empty => "an empty list",
            Ty::Action => "an action",
            Ty::Cond | Ty::Conds => "a true/false value",
            Ty::Thing(t) => t.texts().0,
            Ty::Things(t) => t.texts().1,
        }
    }
}

impl Thing {
    fn texts(self) -> (&'static str, &'static str) {
        match self {
            Thing::Complex => ("a complex number", "a list of complex numbers"),
            Thing::Matrix => ("a matrix", "a list of matrices"),
            Thing::Spread => ("a distribution", "a list of distributions"),
            Thing::MeanT => ("a one-sample t-inference object", "a list of one-sample t-inference objects"),
            Thing::MeansT => ("a two-sample t-inference object", "a list of two-sample t-inference objects"),
            Thing::SlopeT => ("a regression t-inference object", "a list of regression t-inference objects"),
            Thing::MeanZ => ("a one-sample z-inference object", "a list of one-sample z-inference objects"),
            Thing::MeansZ => ("a two-sample z-inference object", "a list of two-sample z-inference objects"),
            Thing::PartZ => ("a one-proportion z-inference object", "a list of one-proportion z-inference objects"),
            Thing::PartsZ => ("a two-proportion z-inference object", "a list of two-proportion z-inference objects"),
            Thing::TTest => ("a t test", "a list of t tests"),
            Thing::ZTest => ("a z test", "a list of z tests"),
            Thing::Fit => ("a chi-square goodness of fit test", "a list of chi-square goodness of fit tests"),
            Thing::Independence => ("a chi-square test for independence", "a list of chi-square tests for independence"),
            Thing::Interval => ("a confidence interval", "a list of confidence intervals"),
            Thing::Angle => ("an angle measure", "a list of angle measures"),
            Thing::Tone => ("a tone", "a list of tones"),
            Thing::Space => ("a 3d point", "a list of 3d points"),
            Thing::Stick => ("a 3d segment", "a list of 3d segments"),
            Thing::Arrow => ("a 3d vector", "a list of 3d vectors"),
            Thing::Triangle => ("a 3d triangle", "a list of 3d triangles"),
            Thing::Globe => ("a 3d sphere", "a list of 3d spheres"),
            Thing::Fitted => ("a regression", "a list of regressions"),
            Thing::Circle => ("a circle", "a list of circles"),
            Thing::Arc => ("an arc", "a list of arcs"),
            Thing::Line => ("a line", "a list of lines"),
            Thing::Ray => ("a ray", "a list of rays"),
            Thing::Vector => ("a vector", "a list of vectors"),
            Thing::Corner => ("an angle", "a list of angles"),
            Thing::Turning => ("a directed angle", "a list of directed angles"),
        }
    }
}

/// Lists are shared, never changed.
#[derive(Clone, Debug)]
pub enum Val {
    /// not worked out yet
    None,
    Num(Num),
    Point(Point),
    Polygon(Rc<Vec<Point>>),
    Color(Rc<Color>),
    Nums(Row<Num>),
    Points(Row<Point>),
    Polygons(Rc<Vec<Rc<Vec<Point>>>>),
    Colors(Rc<Vec<Color>>),
    Thing(Rc<Data>),
    Things(Rc<Vec<Rc<Data>>>),
}

/// what a `Thing` is made of
#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    /// the numbers Desmos keeps for it, in its order; also a complex number, an angle (in degrees) and a point in space
    Facts(Thing, Vec<Fact>),
    /// row by row
    Matrix { wide: usize, cells: Vec<Num> },
    Spread(crate::things::Spread),
    /// what a regression has found
    Fitted(crate::fit::Fitted),
    None,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Fact {
    One(Num),
    Many(Vec<f64>),
}

/// an object of the 3D calculator
pub fn is_solid(ty: Ty) -> bool {
    matches!(ty, Ty::Thing(Thing::Stick | Thing::Arrow | Thing::Triangle | Thing::Globe))
}

impl PartialEq for Val {
    fn eq(&self, o: &Val) -> bool {
        match (self, o) {
            (Val::None, Val::None) => true,
            (Val::Num(a), Val::Num(b)) => a == b,
            (Val::Point(a), Val::Point(b)) => a == b,
            (Val::Color(a), Val::Color(b)) => a == b,
            (Val::Nums(a), Val::Nums(b)) => a == b,
            (Val::Points(a), Val::Points(b)) => a == b,
            (Val::Polygon(a), Val::Polygon(b)) => Rc::ptr_eq(a, b) || a == b,
            (Val::Polygons(a), Val::Polygons(b)) => Rc::ptr_eq(a, b) || a == b,
            (Val::Colors(a), Val::Colors(b)) => Rc::ptr_eq(a, b) || a == b,
            (Val::Thing(a), Val::Thing(b)) => a == b,
            (Val::Things(a), Val::Things(b)) => Rc::ptr_eq(a, b) || a == b,
            _ => false,
        }
    }
}

impl Val {
    pub fn len(&self) -> usize {
        match self {
            Val::Nums(l) => l.len(),
            Val::Points(l) => l.len(),
            Val::Polygons(l) => l.len(),
            Val::Colors(l) => l.len(),
            Val::Things(l) => l.len(),
            _ => 1,
        }
    }
    pub fn is_defined(&self) -> bool {
        let ok = |n: &Num| !n.v().is_nan();
        match self {
            Val::None => false,
            Val::Num(n) => ok(n),
            Val::Point(p) => p.iter().all(ok),
            Val::Color(p) => p.iter().all(ok),
            Val::Nums(l) => l.iter().all(ok),
            Val::Points(l) => l.iter().flatten().all(ok),
            Val::Polygon(l) => l.iter().flatten().all(ok),
            Val::Polygons(l) => l.iter().all(|p| p.iter().flatten().all(ok)),
            Val::Colors(l) => l.iter().flatten().all(ok),
            Val::Thing(d) => d.is_defined(),
            Val::Things(l) => l.iter().all(|d| d.is_defined()),
        }
    }
    /// element i (from 0), undefined past the end
    pub fn at(&self, i: usize) -> Val {
        match self {
            Val::Nums(l) => Val::Num(l.get(i).copied().unwrap_or(NAN)),
            Val::Points(l) => Val::Point(l.get(i).copied().unwrap_or(NO_POINT)),
            Val::Polygons(l) => Val::Polygon(l.get(i).cloned().unwrap_or_default()),
            Val::Colors(l) => Val::Color(Rc::new(l.get(i).copied().unwrap_or(NO_COLOR))),
            Val::Things(l) => match l.get(i) {
                Some(d) => Val::Thing(d.clone()),
                None if l.first().is_some_and(|d| d.space().is_some()) => Val::undefined(Ty::Thing(Thing::Space)),
                None if l.first().and_then(|d| d.shape()).is_some() => crate::shapes::undefined(l[0].shape().unwrap()),
                None if l.first().is_some_and(|d| d.is_complex()) => Val::undefined(Ty::Thing(Thing::Complex)),
                None => Val::Thing(Rc::new(Data::None)),
            },
            v => v.clone(),
        }
    }
    /// the undefined value of a kind; for a list the empty one
    pub fn undefined(ty: Ty) -> Val {
        match ty {
            Ty::Point => Val::Point(NO_POINT),
            Ty::Segment => Val::Polygon(Rc::new(vec![NO_POINT; 2])),
            Ty::Polygon | Ty::Turn => Val::Polygon(Rc::default()),
            Ty::Color => Val::Color(Rc::new(NO_COLOR)),
            Ty::Nums | Ty::Empty => Val::Nums(Row::default()),
            Ty::Points => Val::Points(Row::default()),
            Ty::Polygons | Ty::Turns | Ty::Segments => Val::Polygons(Rc::default()),
            Ty::Colors => Val::Colors(Rc::default()),
            Ty::Thing(Thing::Complex) => crate::complex::val((f64::NAN, f64::NAN)),
            Ty::Thing(Thing::Space) => Val::of_space([NAN; 3]),
            Ty::Thing(Thing::Matrix) => Val::Thing(Rc::new(Data::Matrix { wide: 1, cells: vec![NAN] })),
            Ty::Thing(Thing::Tone) => Val::Thing(Rc::new(Data::Facts(Thing::Tone, vec![Fact::One(NAN); 2]))),
            Ty::Thing(t) if crate::shapes::is_shape(t) => crate::shapes::undefined(t),
            Ty::Thing(_) => Val::Thing(Rc::new(Data::None)),
            Ty::Things(_) => Val::Things(Rc::default()),
            _ => Val::Num(NAN),
        }
    }
    pub fn of_space(p: [Num; 3]) -> Val {
        Val::Thing(Rc::new(Data::Facts(Thing::Space, p.map(Fact::One).into())))
    }
    pub fn space(&self) -> [Num; 3] {
        if let Val::Thing(d) = self { d.space().unwrap_or([NAN; 3]) } else { [NAN; 3] }
    }
    pub fn num(&self) -> Num {
        if let Val::Num(n) = self { *n } else { NAN }
    }
    pub fn point(&self) -> Point {
        if let Val::Point(p) = self { *p } else { NO_POINT }
    }
    pub fn nums(&self) -> &[Num] {
        if let Val::Nums(l) = self { l } else { &[] }
    }
    /// several values of one kind as a list
    pub fn collect(ty: Ty, items: impl Iterator<Item = Val>) -> Val {
        match ty {
            Ty::Point => Val::Points(Row::new(items.map(|v| v.point()).collect())),
            Ty::Polygon | Ty::Turn | Ty::Segment => Val::Polygons(Rc::new(items.filter_map(|v| if let Val::Polygon(p) = v { Some(p) } else { None }).collect())),
            Ty::Color => Val::Colors(Rc::new(items.filter_map(|v| if let Val::Color(p) = v { Some(*p) } else { None }).collect())),
            Ty::Thing(_) => Val::Things(Rc::new(items.filter_map(|v| if let Val::Thing(d) = v { Some(d) } else { None }).collect())),
            _ => Val::Nums(Row::new(items.map(|v| v.num()).collect())),
        }
    }
}

impl Data {
    /// a point in space; None if it is none
    pub fn space(&self) -> Option<[Num; 3]> {
        matches!(self, Data::Facts(Thing::Space, _)).then(|| [0, 1, 2].map(|k| self.fact(k)))
    }
    /// which object of the geometry calculator it is
    pub fn shape(&self) -> Option<Thing> {
        if let Data::Facts(t, _) = self { Some(*t).filter(|t| crate::shapes::is_shape(*t)) } else { None }
    }
    pub fn is_complex(&self) -> bool {
        matches!(self, Data::Facts(Thing::Complex, _))
    }
    pub fn is_defined(&self) -> bool {
        let ok = |n: &Num| !n.v().is_nan();
        match self {
            Data::Facts(_, f) => f.iter().all(|f| match f { Fact::One(n) => ok(n), Fact::Many(l) => l.iter().all(|x| !x.is_nan()) }),
            Data::Matrix { cells, .. } => cells.iter().all(ok),
            Data::Spread(s) => s.is_defined(),
            Data::Fitted(_) => true,
            Data::None => false,
        }
    }
    /// fact number i, if it is a single one
    pub fn fact(&self, i: usize) -> Num {
        match self {
            Data::Facts(_, f) => match f.get(i) { Some(Fact::One(n)) => *n, _ => NAN },
            _ => NAN,
        }
    }
}
