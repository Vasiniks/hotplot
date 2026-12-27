//! Values and their kinds.
use crate::num::{Num, NAN};
use std::rc::Rc;

pub type Point = [Num; 2];
pub type Color = [Num; 3];
pub const NO_POINT: Point = [NAN, NAN];
pub const NO_COLOR: Color = [NAN, NAN, NAN];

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
}

impl Ty {
    pub fn list(self) -> Ty {
        match self {
            Ty::Num => Ty::Nums,
            Ty::Point => Ty::Points,
            Ty::Polygon => Ty::Polygons,
            Ty::Color => Ty::Colors,
            Ty::Turn => Ty::Turns,
            Ty::Segment => Ty::Segments,
            Ty::Cond => Ty::Conds,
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
            t => t,
        }
    }
    pub fn is_list(self) -> bool {
        matches!(self, Ty::Nums | Ty::Points | Ty::Polygons | Ty::Colors | Ty::Turns | Ty::Segments | Ty::Conds)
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
            Ty::Cond | Ty::Conds => "a condition",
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
    Nums(Rc<Vec<Num>>),
    Points(Rc<Vec<Point>>),
    Polygons(Rc<Vec<Rc<Vec<Point>>>>),
    Colors(Rc<Vec<Color>>),
}

impl PartialEq for Val {
    fn eq(&self, o: &Val) -> bool {
        match (self, o) {
            (Val::None, Val::None) => true,
            (Val::Num(a), Val::Num(b)) => a == b,
            (Val::Point(a), Val::Point(b)) => a == b,
            (Val::Color(a), Val::Color(b)) => a == b,
            (Val::Nums(a), Val::Nums(b)) => Rc::ptr_eq(a, b) || a == b,
            (Val::Points(a), Val::Points(b)) | (Val::Polygon(a), Val::Polygon(b)) => Rc::ptr_eq(a, b) || a == b,
            (Val::Polygons(a), Val::Polygons(b)) => Rc::ptr_eq(a, b) || a == b,
            (Val::Colors(a), Val::Colors(b)) => Rc::ptr_eq(a, b) || a == b,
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
            Val::Points(l) | Val::Polygon(l) => l.iter().flatten().all(ok),
            Val::Polygons(l) => l.iter().all(|p| p.iter().flatten().all(ok)),
            Val::Colors(l) => l.iter().flatten().all(ok),
        }
    }
    /// element i (from 0), undefined past the end
    pub fn at(&self, i: usize) -> Val {
        match self {
            Val::Nums(l) => Val::Num(l.get(i).copied().unwrap_or(NAN)),
            Val::Points(l) => Val::Point(l.get(i).copied().unwrap_or(NO_POINT)),
            Val::Polygons(l) => Val::Polygon(l.get(i).cloned().unwrap_or_default()),
            Val::Colors(l) => Val::Color(Rc::new(l.get(i).copied().unwrap_or(NO_COLOR))),
            v => v.clone(),
        }
    }
    /// the undefined value of a kind; for a list the empty one
    pub fn undefined(ty: Ty) -> Val {
        match ty {
            Ty::Point => Val::Point(NO_POINT),
            Ty::Polygon | Ty::Turn | Ty::Segment => Val::Polygon(Rc::default()),
            Ty::Color => Val::Color(Rc::new(NO_COLOR)),
            Ty::Nums | Ty::Empty => Val::Nums(Rc::default()),
            Ty::Points => Val::Points(Rc::default()),
            Ty::Polygons | Ty::Turns | Ty::Segments => Val::Polygons(Rc::default()),
            Ty::Colors => Val::Colors(Rc::default()),
            _ => Val::Num(NAN),
        }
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
            Ty::Point => Val::Points(Rc::new(items.map(|v| v.point()).collect())),
            Ty::Polygon | Ty::Turn | Ty::Segment => Val::Polygons(Rc::new(items.filter_map(|v| if let Val::Polygon(p) = v { Some(p) } else { None }).collect())),
            Ty::Color => Val::Colors(Rc::new(items.filter_map(|v| if let Val::Color(p) = v { Some(*p) } else { None }).collect())),
            _ => Val::Nums(Rc::new(items.map(|v| v.num()).collect())),
        }
    }
}
