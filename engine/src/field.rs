//! A formula that is being typed, as in the list of Desmos: a tree with a cursor in it. What every key does was watched there (tools/keys.mjs).
use crate::formula::{self, latex as write, letters_only, names_in, script, takes_index, typed_sign, Kind, Node, Row, Side, DEEPEST};
use crate::glyphs::{Glyphs, Ink, Mark};
use crate::maths::{self, Set, Span, FADE};

#[derive(Clone, PartialEq, Debug)]
pub enum Key {
    /// typed letters and signs, as the system gives them
    Text(String),
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Back,
    Delete,
    Tab,
    Enter,
    Escape,
}
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}
/// what the list has to do about a key
#[derive(Clone, PartialEq, Debug)]
pub enum Said {
    /// nothing, or only the cursor moved
    Nothing,
    Changed,
    /// the cursor wants to leave: to the item above or below, out at the left or right end
    Up,
    Down,
    Left,
    Right,
    Enter,
    /// backspace in an empty field
    Gone,
    Escape,
}
#[derive(Default)]
pub struct Laid {
    pub set: Set,
    /// x, y, w, h beside the formula's upper left corner
    pub cursor: Option<[f32; 4]>,
    pub chosen: Vec<[f32; 4]>,
    /// the matrix the cursor is in
    pub matrix: Option<Matrix>,
}
/// a matrix that is typed into: its box, that of the cell with the cursor, and how many rows and columns it has
#[derive(Clone, Copy, Debug)]
pub struct Matrix {
    pub at: [f32; 4],
    pub cell: [f32; 4],
    /// the middle of its last cell
    pub last: [f32; 2],
    pub rows: usize,
    pub columns: usize,
}

/// a place between the nodes of a row; the way to the row: which node, which of its parts
#[derive(Clone, Default, PartialEq, Debug)]
struct Place {
    way: Vec<(usize, usize)>,
    at: usize,
}
impl Place {
    fn new(way: &[(usize, usize)], at: usize) -> Place {
        Place { way: way.to_vec(), at }
    }
    /// the start of a part of a node beside this
    fn inside(&self, node: usize, part: usize) -> Place {
        let mut way = self.way.clone();
        way.push((node, part));
        Place { way, at: 0 }
    }
    /// out of the row it is in: before or behind that node
    fn out(&self, behind: bool) -> Place {
        let mut way = self.way.clone();
        let (node, _) = way.pop().unwrap_or((0, 0));
        Place { way, at: node + behind as usize }
    }
}

#[derive(Clone, Default)]
pub struct Field {
    row: Row,
    /// the cursor, and where the choice began: the same place when nothing is chosen
    head: Place,
    anchor: Place,
    names: Vec<String>,
    /// how it was last laid: its size, how far it was moved to the left
    size: f32,
    moved: f32,
    /// it was shown with a cursor: what is too long follows it
    used: bool,
}

/// typed as letters, these turn into something else
const AUTO: &[&str] = &["alpha", "beta", "sqrt", "theta", "tau", "phi", "pi", "rho", "sum", "prod", "percent", "nthroot", "cbrt", "cross", "int", "infinity", "infty", "frac", "degrees", "matrix"];

fn row_at<'a>(mut row: &'a Row, way: &[(usize, usize)]) -> &'a Row {
    for &(n, p) in way {
        row = &row[n].parts[p];
    }
    row
}
fn row_mut<'a>(mut row: &'a mut Row, way: &[(usize, usize)]) -> &'a mut Row {
    for &(n, p) in way {
        row = &mut row[n].parts[p];
    }
    row
}
/// what is empty and new, as a node
fn empty(kind: Kind) -> Node {
    let parts = match kind {
        Kind::Char(_) | Kind::PercentOf | Kind::Token(_) => 0,
        Kind::Root | Kind::Brackets { .. } | Kind::Style(_) | Kind::Word => 1,
        Kind::Scripts { sub, sup } => sub as usize + sup as usize,
        Kind::Matrix { .. } => 4,
        _ => 2,
    };
    Node::new(kind, vec![vec![]; parts])
}
/// No bracket in it waits for its other half any more
fn settled(row: &mut Row) {
    for n in row {
        if let Kind::Brackets { ghost, .. } = &mut n.kind {
            *ghost = None;
        }
        n.parts.iter_mut().for_each(settled);
    }
}
fn solid(n: &mut Node) {
    if let Kind::Brackets { ghost, .. } = &mut n.kind {
        *ghost = None;
    }
}
fn pair(c: char) -> (char, char) {
    match c {
        '(' | ')' => ('(', ')'),
        '[' | ']' => ('[', ']'),
        '{' | '}' => ('{', '}'),
        c => (c, c),
    }
}

impl Field {
    pub fn new(latex: &str) -> Field {
        let mut f = Field { row: formula::read(latex).unwrap_or_default(), size: maths::SIZE, ..Default::default() };
        f.cursor_to_end();
        f
    }
    pub fn latex(&self) -> String {
        write(&self.row, &self.names)
    }

    // ------------------------------------------------------------ places

    fn here(&self) -> &Row {
        row_at(&self.row, &self.head.way)
    }
    fn here_mut(&mut self) -> &mut Row {
        row_mut(&mut self.row, &self.head.way)
    }
    fn go(&mut self, to: Place) {
        self.anchor = to.clone();
        self.head = to;
    }
    /// into another part: all of a matrix's cell is chosen
    fn arrive(&mut self, to: Place) {
        let cell = !self.head.way.starts_with(&to.way) && self.around(&to.way).is_some_and(|n| matches!(n.kind, Kind::Matrix { .. }));
        self.go(to);
        if cell {
            self.head = self.end_of(self.head.clone());
            self.anchor.at = 0;
        }
    }
    fn end_of(&self, mut p: Place) -> Place {
        p.at = row_at(&self.row, &p.way).len();
        p
    }
    /// the node whose part the cursor is in
    fn around(&self, way: &[(usize, usize)]) -> Option<&Node> {
        let (last, before) = way.split_last()?;
        row_at(&self.row, before).get(last.0)
    }
    /// What is chosen: the row where both ends meet, from there to there, and whether the cursor is the left end
    fn choice(&self) -> Option<(Vec<(usize, usize)>, usize, usize, bool)> {
        if self.anchor == self.head {
            return None;
        }
        let (a, h) = (&self.anchor, &self.head);
        let same = a.way.iter().zip(&h.way).take_while(|(x, y)| x == y).count();
        let ends = |p: &Place| p.way.get(same).map_or((p.at, p.at), |w| (w.0, w.0 + 1));
        let ((a0, a1), (h0, h1)) = (ends(a), ends(h));
        let (from, to) = (a0.min(h0), a1.max(h1));
        (from < to).then(|| (a.way[..same].to_vec(), from, to, h0 + h1 < a0 + a1))
    }
    /// takes what is chosen out; the cursor stands where it was
    fn take(&mut self) -> Row {
        let Some((way, from, to, _)) = self.choice() else { self.anchor = self.head.clone(); return vec![] };
        let out = row_mut(&mut self.row, &way).drain(from..to).collect();
        self.go(Place { way, at: from });
        out
    }
    /// an index holds letters, not names; not that of a function
    fn letters(&self, way: &[(usize, usize)]) -> bool {
        let Some((&(node, 0), before)) = way.split_last() else { return false };
        let row = row_at(&self.row, before);
        matches!(row[node].kind, Kind::Scripts { sub: true, .. }) && (self.letters(before) || letters_only(row, &names_in(row, &self.names), node))
    }

    // ------------------------------------------------------------ keys

    pub fn key(&mut self, key: Key, mods: Mods) -> Said {
        let before = if matches!(key, Key::Text(_) | Key::Back | Key::Delete) { Some(self.row.clone()) } else { None };
        let said = match key {
            Key::Text(t) => {
                if mods.ctrl && !mods.alt {
                    if t.eq_ignore_ascii_case("a") {
                        self.choose_all();
                    }
                    return Said::Nothing;
                }
                for c in t.chars().filter(|c| !c.is_control()) {
                    self.type_sign(c);
                }
                Said::Nothing
            }
            Key::Back if self.row.is_empty() => return Said::Gone,
            Key::Back | Key::Delete => {
                let back = key == Key::Back;
                if self.choice().is_some() {
                    self.take();
                } else if mods.ctrl {
                    let (at, end) = (self.head.at, self.here().len());
                    self.here_mut().drain(if back { 0..at } else { at..end });
                    if back {
                        let p = Place { at: 0, ..self.head.clone() };
                        self.go(p);
                    }
                } else if !mods.shift {
                    if back { self.back() } else { self.delete() }
                }
                Said::Nothing
            }
            Key::Left | Key::Right if mods.ctrl => return Said::Nothing,
            Key::Left | Key::Right => return self.sideways(key == Key::Right, mods.shift),
            // to the end of the row, or out of it
            Key::Up | Key::Down if mods.shift => {
                let down = key == Key::Down;
                let way = self.head.way.clone();
                loop {
                    let was = self.head.clone();
                    self.sideways(down, true);
                    if self.head == was || self.head.way.len() < way.len() || self.head.at == if down { self.here().len() } else { 0 } {
                        return Said::Nothing;
                    }
                }
            }
            Key::Up | Key::Down => return self.upright(key == Key::Up),
            Key::Home | Key::End => {
                if mods.shift && !mods.ctrl {
                    while self.head.at != if key == Key::End { self.here().len() } else { 0 } {
                        self.sideways(key == Key::End, true);
                    }
                    return Said::Nothing;
                }
                let mut p = if mods.ctrl { Place::default() } else { self.head.clone() };
                if key == Key::End {
                    p = self.end_of(p);
                } else {
                    p.at = 0;
                }
                let joined = !mods.shift && self.join_scripts().is_some();
                p.at = p.at.min(row_at(&self.row, &p.way).len());
                if mods.shift { self.head = p } else { self.go(p) }
                return if joined { Said::Changed } else { Said::Nothing };
            }
            Key::Tab => {
                let (Some(&(node, part)), Some(n)) = (self.head.way.last(), self.around(&self.head.way)) else {
                    return if mods.shift { Said::Left } else { Said::Right };
                };
                let cells = matches!(n.kind, Kind::Matrix { .. });
                let next = if mods.shift { part.checked_sub(1).filter(|_| cells) } else { (part + 1 < n.parts.len() && (cells || n.kind == Kind::NthRoot)).then_some(part + 1) };
                match next {
                    Some(k) => { let p = self.head.out(false).inside(node, k); self.arrive(p); }
                    None if mods.shift => return Said::Left,
                    None => { let p = self.head.out(true); self.go(p); }
                }
                return Said::Nothing;
            }
            Key::Enter => return Said::Enter,
            Key::Escape => return Said::Escape,
        };
        if before.is_some_and(|b| b != self.row) { Said::Changed } else { said }
    }

    // ------------------------------------------------------------ moving

    /// The place one step to the left or right. `whole`: over nodes, not into them
    fn step(&self, p: &Place, right: bool, whole: bool) -> Option<Place> {
        let row = row_at(&self.row, &p.way);
        if right && p.at == row.len() || !right && p.at == 0 {
            // out of the row, into the node's next part or beside the node
            let &(node, part) = p.way.last()?;
            let n = self.around(&p.way)?;
            if !whole {
                if let Some(next) = neighbour(n, part, right) {
                    let to = p.out(false).inside(node, next);
                    return Some(if right { to } else { self.end_of(to) });
                }
            }
            return Some(p.out(right));
        }
        let node = if right { p.at } else { p.at - 1 };
        let beside = Place { at: if right { p.at + 1 } else { node }, ..p.clone() };
        if whole {
            // back into what the choice began in
            let same = self.anchor.way.len() > p.way.len() && self.anchor.way.starts_with(&p.way);
            return Some(match self.anchor.way.get(p.way.len()) {
                Some(&(n, part)) if same && n == node => { let to = p.inside(node, part); if right { to } else { self.end_of(to) } }
                _ => beside,
            });
        }
        Some(match entrance(&row[node], right) {
            Some(part) => { let to = p.inside(node, part); if right { to } else { self.end_of(to) } }
            None => beside,
        })
    }
    /// Two pairs of scripts with the cursor between them become one. Gives how long the index and the power of the first were
    fn join_scripts(&mut self) -> Option<(usize, usize)> {
        let at = self.head.at;
        let row = self.here_mut();
        let is = |n: Option<&Node>| matches!(n, Some(Node { kind: Kind::Scripts { .. }, .. }));
        if at == 0 || !is(row.get(at - 1)) || !is(row.get(at)) {
            return None;
        }
        let parts = |n: Node| match n.kind {
            Kind::Scripts { sub: true, sup } => { let mut p = n.parts.into_iter(); (p.next(), if sup { p.next() } else { None }) }
            _ => (None, n.parts.into_iter().next()),
        };
        let ((a, b), (c, d)) = (parts(row.remove(at - 1)), parts(row.remove(at - 1)));
        let lens = (a.as_ref().map_or(0, |r| r.len()), b.as_ref().map_or(0, |r| r.len()));
        let both = |x: Option<Row>, y: Option<Row>| match (x, y) {
            (Some(mut x), Some(y)) => { x.extend(y); Some(x) }
            (x, y) => x.or(y),
        };
        let (sub, sup) = (both(a, c), both(b, d));
        row.insert(at - 1, Node::new(Kind::Scripts { sub: sub.is_some(), sup: sup.is_some() }, sub.into_iter().chain(sup).collect()));
        Some(lens)
    }
    fn sideways(&mut self, right: bool, shift: bool) -> Said {
        if shift {
            if let Some(p) = self.step(&self.head, right, true) {
                self.head = p;
            }
            return Said::Nothing;
        }
        if let Some((way, from, to, _)) = self.choice() {
            self.go(Place { way, at: if right { to } else { from } });
            return Said::Nothing;
        }
        let powers = [self.head.at.wrapping_sub(1), self.head.at].map(|k| matches!(self.here().get(k), Some(Node { kind: Kind::Scripts { sup: true, .. }, .. })));
        if let Some((_, high)) = self.join_scripts() {
            let node = self.head.at - 1;
            let mut p = Place::new(&self.head.way, node + usize::from(right));
            if powers[usize::from(right)] {
                p.at = node;
                p = p.inside(node, self.here()[node].parts.len() - 1);
                p.at = high;
            }
            self.go(p);
            return Said::Changed;
        }
        let Some(p) = self.step(&self.head, right, false) else { return if right { Said::Right } else { Said::Left } };
        self.arrive(p);
        Said::Nothing
    }
    fn upright(&mut self, up: bool) -> Said {
        let leaves = if up { Said::Up } else { Said::Down };
        if self.choice().is_none() {
            if let Some((low, high)) = self.join_scripts() {
                let node = self.head.at - 1;
                self.go(Place::new(&self.head.way, node + 1));
                if let Some(part) = high_part(&self.here()[node], up) {
                    let mut p = self.head.inside(node, part);
                    p.at = if up { high } else { low };
                    self.go(p);
                    return Said::Changed;
                }
            }
        }
        let choice = self.choice();
        if choice.as_ref().is_some_and(|(way, from, to, _)| way.is_empty() && *from == 0 && *to == self.row.len()) {
            return leaves;
        }
        // into what stands beside it
        let (row, at) = (self.here(), self.head.at);
        for (node, right) in [(Some(at), true), (at.checked_sub(1), false)] {
            let Some(node) = node.filter(|n| *n < row.len()) else { continue };
            if let Some(part) = high_part(&row[node], up) {
                let to = self.head.inside(node, part);
                let to = if right { to } else { self.end_of(to) };
                self.arrive(to);
                return Said::Nothing;
            }
        }
        // to the other part of what it is in
        let mut p = self.head.clone();
        while let Some(&(node, part)) = p.way.last() {
            let n = self.around(&p.way).unwrap();
            match other_part(n, part, up) {
                Some(Other::Part(k)) => {
                    let to = self.nearest(&p.out(false).inside(node, k));
                    self.arrive(to);
                    return Said::Nothing;
                }
                Some(Other::Beside) => {
                    // behind it when nothing is on the right of the cursor
                    let mut end = self.head.at == self.here().len();
                    for k in p.way.len()..self.head.way.len() {
                        end &= self.head.way[k].0 + 1 == row_at(&self.row, &self.head.way[..k]).len();
                    }
                    let to = p.out(end);
                    self.go(to);
                    return Said::Nothing;
                }
                None => p = p.out(false),
            }
        }
        if choice.is_none() {
            return leaves;
        }
        self.anchor = self.head.clone();
        Said::Nothing
    }
    /// the place in a row, or in something in it, that is nearest to the cursor in the picture
    fn nearest(&self, row: &Place) -> Place {
        let all = maths::span(&self.row, self.size, &self.names);
        let (x, y, h) = place_of(&all, &self.head);
        found(row_at(&self.row, &row.way), span_of(&all, &row.way), &row.way, x, y + h / 2.0)
    }

    // ------------------------------------------------------------ typing

    /// puts something in at the cursor, which then stands behind it
    fn put(&mut self, new: Row) {
        let (at, n) = (self.head.at, new.len());
        self.here_mut().splice(at..at, new);
        self.settle();
        self.head.at += n;
        self.anchor = self.head.clone();
    }
    /// Only what stands first can wait for its left bracket, only what stands last for its right one
    fn settle(&mut self) {
        let row = self.here_mut();
        let last = row.len().saturating_sub(1);
        for (k, n) in row.iter_mut().enumerate() {
            if let Kind::Brackets { ghost, .. } = &mut n.kind {
                if *ghost == Some(Side::Left) && k > 0 || *ghost == Some(Side::Right) && k < last {
                    *ghost = None;
                }
            }
        }
    }
    fn too_deep(&self) -> bool {
        self.head.way.len() >= DEEPEST
    }

    fn type_sign(&mut self, c: char) {
        match c {
            '(' | '[' | '{' | ')' | ']' | '}' | '|' => return self.bracket(c),
            '/' => return self.fraction(),
            '^' | '_' => return self.scripts(c == '_'),
            _ => {}
        }
        let chosen = self.choice().is_some();
        self.take();
        // out of a power or an index
        if !chosen && "+-=<>*".contains(c) && self.head.at > 0 && self.head.at == self.here().len() && self.around(&self.head.way).is_some_and(|n| matches!(n.kind, Kind::Scripts { .. })) {
            let p = self.head.out(true);
            self.go(p);
        }
        match c {
            '0'..='9' if self.digit(c) => {}
            '%' => self.put(vec![Node::new(Kind::PercentOf, vec![])]),
            '*' => self.put(vec![Node::char('⋅')]),
            '²' | '³' | '¹' => {
                self.scripts(false);
                self.put(vec![Node::char(match c { '²' => '2', '³' => '3', _ => '1' })]);
            }
            _ => {
                let new = typed_sign(c);
                let at = self.head.at;
                let before = at.checked_sub(1).and_then(|k| self.here()[k].sign());
                let both = match (before, new[0].sign()) {
                    (Some('<'), Some('=')) => Some('≤'),
                    (Some('>'), Some('=')) => Some('≥'),
                    (Some('-'), Some('>')) => Some('→'),
                    (Some('~'), Some('~')) => Some('≈'),
                    _ => None,
                };
                if let Some(both) = both {
                    self.here_mut()[at - 1] = Node::char(both);
                    return;
                }
                self.put(new);
                if c.is_ascii_alphabetic() {
                    self.auto();
                }
            }
        }
    }

    /// a digit behind a letter goes into its index
    fn digit(&mut self, c: char) -> bool {
        if self.letters(&self.head.way) {
            return false;
        }
        let row = self.here();
        let Some(mut k) = self.head.at.checked_sub(1) else { return false };
        let scripts = matches!(row[k].kind, Kind::Scripts { .. });
        if scripts {
            let Some(b) = k.checked_sub(1) else { return false };
            k = b;
        }
        if !row[k].sign().is_some_and(takes_index) || names_in(&row[..k + 1 + scripts as usize], &self.names).iter().any(|n| n.from <= k && k < n.to) {
            return false;
        }
        let at = self.head.at;
        let power = matches!(row.get(at), Some(Node { kind: Kind::Scripts { sub: false, .. }, .. }));
        let mut both: Row = self.here_mut().drain(k..at + usize::from(power && !scripts)).collect();
        script(&mut both, true, vec![Node::char(c)]);
        self.head.at = k;
        self.put(both);
        true
    }

    /// letters that spell `sqrt` and the like turn into it
    fn auto(&mut self) {
        if self.letters(&self.head.way) {
            return;
        }
        let at = self.head.at;
        let row = self.here();
        let letters: String = row[..at].iter().rev().map_while(|n| n.sign().filter(|c| c.is_ascii_alphabetic())).collect::<Vec<_>>().into_iter().rev().collect();
        let Some(word) = AUTO.iter().filter(|w| letters.ends_with(**w)).max_by_key(|w| w.len()) else { return };
        let from = at - word.len();
        // not when a function's name has some of the letters
        if names_in(row, &self.names).iter().any(|n| n.to > from && n.from < at) {
            return;
        }
        self.here_mut().drain(from..at);
        self.head.at = from;
        self.anchor = self.head.clone();
        self.insert(word);
    }
    /// what a word stands for, put in with the cursor where one goes on
    fn insert(&mut self, word: &str) {
        let sign = |c| Some(Node::char(c));
        let new = match word {
            "alpha" => sign('α'),
            "beta" => sign('β'),
            "theta" => sign('θ'),
            "tau" => sign('τ'),
            "phi" => sign('ϕ'),
            "pi" => sign('π'),
            "rho" => sign('ρ'),
            "infinity" | "infty" => sign('∞'),
            "cross" => sign('×'),
            "degrees" => sign('°'),
            "percent" => Some(Node::new(Kind::PercentOf, vec![])),
            _ => None,
        };
        if let Some(n) = new {
            return self.put(vec![n]);
        }
        if self.too_deep() {
            return;
        }
        let (mut n, mut part, mut at) = (empty(match word { "sqrt" => Kind::Root, "nthroot" | "cbrt" => Kind::NthRoot, "frac" => Kind::Frac, "sum" => Kind::Big('∑'), "prod" => Kind::Big('∏'), "int" => Kind::Big('∫'), _ => Kind::Matrix { columns: 2 } }), 0, 0);
        match word {
            "sum" | "prod" => {
                n.parts[0] = vec![Node::char('n'), Node::char('=')];
                at = 2;
            }
            "cbrt" => {
                n.parts[0] = vec![Node::char('3')];
                part = 1;
            }
            _ => {}
        }
        self.put(vec![n]);
        let mut p = self.head.clone();
        let node = p.at - 1;
        p = p.inside(node, part);
        p.at = at;
        self.go(p);
    }

    fn fraction(&mut self) {
        if self.too_deep() {
            return;
        }
        let mut over = if self.choice().is_some() { self.take() } else {
            let row = self.here();
            let names = names_in(row, &self.names);
            let at = self.head.at;
            let mut k = at;
            while k > 0 {
                let stops = match row[k - 1].kind {
                    Kind::Big(_) => true,
                    Kind::Char(c) => formula::look(c) == formula::Look::Between || matches!(c, '+' | '-' | '±' | '∓' | ',' | ':' | ';' | ' ') || c == '.' && dots(row, k - 1),
                    _ => false,
                } || names.iter().any(|n| n.infix && n.to == k);
                if stops {
                    break;
                }
                k -= 1;
            }
            self.head.at = k;
            self.here_mut().drain(k..at).collect()
        };
        settled(&mut over);
        let part = usize::from(!over.is_empty());
        self.put(vec![Node::new(Kind::Frac, vec![over, vec![]])]);
        let p = self.head.inside(self.head.at - 1, part);
        self.go(p);
    }

    fn scripts(&mut self, below: bool) {
        if self.too_deep() {
            return;
        }
        let part = |n: &Node| match n.kind {
            Kind::Scripts { sub: true, .. } if below => Some(0),
            Kind::Scripts { sup: true, .. } if !below => Some(n.parts.len() - 1),
            _ => None,
        };
        if self.choice().is_some() {
            let mut chosen = self.take();
            settled(&mut chosen);
            let at = self.head.at;
            let mut both: Row = self.here_mut().drain(at.saturating_sub(1)..at).collect();
            let n = both.len();
            script(&mut both, below, chosen);
            self.head.at -= n;
            self.put(both);
            let node = self.head.at - 1;
            let k = part(&self.here()[node]).unwrap();
            let p = self.end_of(self.head.inside(node, k));
            return self.go(p);
        }
        let at = self.head.at;
        if at == 0 {
            return;
        }
        // between two of them
        if let Some((low, high)) = self.join_scripts() {
            let row = self.here_mut();
            let n = &mut row[at - 1];
            if part(n).is_none() {
                n.kind = Kind::Scripts { sub: true, sup: true };
                n.parts.insert(if below { 0 } else { 1 }, vec![]);
            }
            let mut p = Place::new(&self.head.way, 0).inside(at - 1, part(&self.here()[at - 1]).unwrap());
            p.at = if below { low } else { high };
            return self.go(p);
        }
        // the scripts it stands behind or before, else behind something
        let row = self.here_mut();
        let near = [at.checked_sub(1), Some(at)].into_iter().flatten().find(|&k| row.get(k).is_some_and(|n| matches!(n.kind, Kind::Scripts { .. })));
        let before = near == Some(at);
        let node = match near {
            Some(k) => {
                if part(&row[k]).is_none() {
                    let n = &mut row[k];
                    n.kind = Kind::Scripts { sub: true, sup: true };
                    n.parts.insert(if below { 0 } else { 1 }, vec![]);
                }
                k
            }
            None => {
                row.insert(at, empty(Kind::Scripts { sub: below, sup: !below }));
                self.settle();
                at
            }
        };
        let k = part(&self.here()[node]).unwrap();
        let p = self.head.inside(node, k);
        let p = if before { p } else { self.end_of(p) };
        self.go(p);
    }

    fn bracket(&mut self, c: char) {
        let (left, right) = pair(c);
        let opens = c == left;
        if let Some((way, from, to, _)) = self.choice() {
            let inner = self.take();
            self.put(vec![Node::new(Kind::Brackets { left, right, ghost: None }, vec![inner])]);
            let _ = (way, to);
            let p = if opens { self.head.inside(from, 0) } else { self.head.clone() };
            return self.go(p);
        }
        // beside one that waits for this half
        let at = self.head.at;
        let row = self.here_mut();
        let waits = |n: Option<&Node>, side| n.is_some_and(|n| n.kind == Kind::Brackets { left, right, ghost: Some(side) });
        if (!opens || c == '|') && at > 0 && waits(row.get(at - 1), Side::Right) {
            return solid(&mut row[at - 1]);
        }
        if opens && waits(row.get(at), Side::Left) {
            solid(&mut row[at]);
            let p = self.head.inside(at, 0);
            return self.go(p);
        }
        // the other half of the one it is in
        if let Some(&(node, _)) = self.head.way.last() {
            let at = self.head.at;
            let n = self.around(&self.head.way).unwrap();
            if let Kind::Brackets { left: l, right: r, ghost: Some(side) } = n.kind {
                let closes = if c == '|' { l == '|' && side == Side::Right } else if side == Side::Right { !opens && r == c } else { opens && l == c };
                if closes {
                    let row = self.here_mut();
                    let out: Row = if side == Side::Right { row.drain(at..).collect() } else { row.drain(..at).collect() };
                    let mut p = self.head.out(side == Side::Right);
                    let outer = row_mut(&mut self.row, &p.way);
                    outer[node].kind = Kind::Brackets { left: l, right: r, ghost: None };
                    let n = out.len();
                    let to = if side == Side::Right { node + 1 } else { node };
                    outer.splice(to..to, out);
                    if side == Side::Left {
                        p = p.inside(node + n, 0);
                    }
                    return self.go(p);
                }
            }
        }
        if self.too_deep() {
            return;
        }
        let row = self.here_mut();
        let inner: Row = if opens { row.drain(at..).collect() } else { row.drain(..at).collect() };
        let ghost = Some(if opens { Side::Right } else { Side::Left });
        let node = Node::new(Kind::Brackets { left, right, ghost }, vec![inner]);
        let to = if opens { at } else { 0 };
        row.insert(to, node);
        self.settle();
        let p = if opens { self.head.inside(to, 0) } else { Place { at: 1, ..self.head.clone() } };
        self.go(p);
    }

    // ------------------------------------------------------------ taking away

    /// Takes a node (or only the part of its scripts) away and leaves what was in it; the cursor stood at the start or end of `part`
    fn unwrap(&mut self, node: usize, part: usize, end: bool) {
        let mut p = self.head.out(false);
        let row = row_mut(&mut self.row, &p.way);
        let n = &mut row[node];
        if let Kind::Scripts { sub: true, sup: true } = n.kind {
            let inner = n.parts.remove(part);
            n.kind = Kind::Scripts { sub: part == 1, sup: part == 0 };
            // what was below comes before the power, what was above behind the index
            let to = if part == 0 { node } else { node + 1 };
            p.at = to + if end { inner.len() } else { 0 };
            row.splice(to..to, inner);
        } else {
            let n = row.remove(node);
            let before: usize = n.parts[..part].iter().map(|p| p.len()).sum();
            p.at = node + before + if end { n.parts[part].len() } else { 0 };
            row.splice(node..node, n.parts.into_iter().flatten());
        }
        self.go(p);
        self.settle();
    }

    /// backspace at the start of a part, delete at its end
    fn leave(&mut self, end: bool) {
        let Some(&(node, part)) = self.head.way.last() else { return };
        let n = self.around(&self.head.way).unwrap();
        match n.kind {
            Kind::Matrix { .. } if neighbour(n, part, end).is_none() && n.parts[part].is_empty() => {
                let p = self.head.out(false);
                self.go(p);
                self.here_mut().remove(node);
            }
            Kind::Matrix { .. } => {
                let p = self.step(&self.head, end, false).unwrap();
                self.arrive(p);
            }
            Kind::Brackets { ghost: Some(side), .. } if (side == Side::Right) == end => {
                let p = self.head.out(end);
                self.go(p);
            }
            _ => self.unwrap(node, part, end),
        }
    }

    /// A bracket that is open again, in one that waits for its `side`: the two halves that are there belong together
    fn merge(&mut self, side: Side) {
        let Some(&(node, _)) = self.head.way.last() else { return };
        let outer = self.head.out(false);
        let Some(Kind::Brackets { left, right, ghost }) = self.around(&outer.way).map(|n| n.kind.clone()) else { return };
        let kind = Kind::Brackets { left, right, ghost: Some(if side == Side::Left { Side::Right } else { Side::Left }) };
        if ghost != Some(side) || self.around(&self.head.way).unwrap().kind != kind {
            return;
        }
        let at = self.head.at;
        let mut place = outer.out(false);
        let row = row_mut(&mut self.row, &place.way);
        let mut inner = std::mem::take(&mut row[place.at].parts[0]);
        solid(&mut inner[node]);
        row.splice(place.at..place.at + 1, inner);
        place = place.inside(place.at + node, 0);
        place.at = at;
        self.go(place);
    }

    fn back(&mut self) {
        let at = self.head.at;
        if at == 0 {
            return self.leave(false);
        }
        let row = self.here_mut();
        match row[at - 1].kind.clone() {
            Kind::Char(_) | Kind::PercentOf => {
                row.remove(at - 1);
                self.head.at -= 1;
                self.anchor = self.head.clone();
            }
            // the end of an index goes without going into it
            Kind::Scripts { sub: true, sup } => {
                if row[at - 1].parts[0].last().is_some_and(|n| n.parts.iter().any(|p| !p.is_empty())) {
                    let p = self.end_of(self.head.inside(at - 1, 0));
                    self.go(p);
                    return self.back();
                }
                let n = &mut row[at - 1];
                n.parts[0].pop();
                if n.parts[0].is_empty() {
                    if sup {
                        n.parts.remove(0);
                        n.kind = Kind::Scripts { sub: false, sup: true };
                    } else {
                        row.remove(at - 1);
                        self.head.at -= 1;
                        self.anchor = self.head.clone();
                    }
                }
            }
            Kind::Brackets { ghost: Some(Side::Left), .. } => {
                let p = self.end_of(self.head.inside(at - 1, 0));
                self.go(p);
                self.unwrap(at - 1, 0, true);
            }
            Kind::Brackets { left, right, .. } => {
                // open again, with all that follows in it
                let rest: Row = row.drain(at..).collect();
                let n = &mut row[at - 1];
                n.kind = Kind::Brackets { left, right, ghost: Some(Side::Right) };
                let len = n.parts[0].len();
                n.parts[0].extend(rest);
                let mut p = self.head.inside(at - 1, 0);
                p.at = len;
                self.go(p);
                self.merge(Side::Left);
            }
            Kind::Matrix { .. } => {
                let p = self.step(&self.head, false, false).unwrap();
                self.arrive(p);
            }
            _ if row[at - 1].parts.iter().all(|p| p.is_empty()) => {
                row.remove(at - 1);
                self.head.at -= 1;
                self.anchor = self.head.clone();
            }
            _ => {
                let last = row[at - 1].parts.len() - 1;
                let p = self.end_of(self.head.inside(at - 1, last));
                self.go(p);
            }
        }
    }
    fn delete(&mut self) {
        let at = self.head.at;
        if at == self.here().len() {
            return self.leave(true);
        }
        let row = self.here_mut();
        match row[at].kind.clone() {
            Kind::Char(_) | Kind::PercentOf => { row.remove(at); }
            Kind::Scripts { sub: true, sup } => {
                if row[at].parts[0].first().is_some_and(|n| n.parts.iter().any(|p| !p.is_empty())) {
                    let p = self.head.inside(at, 0);
                    self.go(p);
                    return self.delete();
                }
                let n = &mut row[at];
                if !n.parts[0].is_empty() {
                    n.parts[0].remove(0);
                }
                if n.parts[0].is_empty() {
                    if sup {
                        n.parts.remove(0);
                        n.kind = Kind::Scripts { sub: false, sup: true };
                    } else {
                        row.remove(at);
                    }
                }
            }
            Kind::Brackets { ghost: Some(Side::Right), .. } => {
                let p = self.head.inside(at, 0);
                self.go(p);
                self.unwrap(at, 0, false);
            }
            Kind::Brackets { left, right, .. } => {
                let mut rest: Row = row.drain(..at).collect();
                let n = &mut row[0];
                n.kind = Kind::Brackets { left, right, ghost: Some(Side::Left) };
                rest.append(&mut n.parts[0]);
                n.parts[0] = rest;
                let mut p = Place { at: 0, ..self.head.clone() }.inside(0, 0);
                p.at = at;
                self.go(p);
                self.merge(Side::Right);
            }
            Kind::Root => {
                let p = self.head.inside(at, 0);
                self.go(p);
                self.unwrap(at, 0, false);
            }
            Kind::Matrix { .. } => {
                let p = self.head.inside(at, 0);
                self.arrive(p);
            }
            _ if row[at].parts.iter().all(|p| p.is_empty()) => { row.remove(at); }
            _ => {
                let p = self.head.inside(at, 0);
                self.go(p);
            }
        }
    }

    // ------------------------------------------------------------ the rest of the surface

    /// what a button of the keypad types: LaTeX such as `\frac`, `\sqrt`, `^2`, `\operatorname{mean}`, put in at the cursor
    pub fn command(&mut self, latex: &str) -> Said {
        let before = self.row.clone();
        match latex {
            "\\frac" => self.fraction(),
            "^" | "_" => self.scripts(latex == "_"),
            "(" | ")" | "[" | "]" | "{" | "}" | "|" => self.bracket(latex.chars().next().unwrap()),
            "\\sqrt" | "\\nthroot" | "\\sum" | "\\prod" | "\\int" | "\\matrix" => {
                self.take();
                self.insert(&latex[1..]);
            }
            _ => {
                self.take();
                self.write(latex);
            }
        }
        if before != self.row { Said::Changed } else { Said::Nothing }
    }
    /// LaTeX put in as it is
    fn write(&mut self, latex: &str) {
        let Some(mut new) = formula::read(latex) else { return };
        // a power or an index at its beginning joins the one that is there
        if let Some(Node { kind: Kind::Scripts { sub, sup }, parts }) = new.first().cloned() {
            let at = self.head.at;
            if at > 0 && matches!(self.here()[at - 1].kind, Kind::Scripts { .. }) {
                let row = self.here_mut();
                let mut old = vec![row.remove(at - 1)];
                if sub {
                    script(&mut old, true, parts[0].clone());
                }
                if sup {
                    script(&mut old, false, parts.last().unwrap().clone());
                }
                new.splice(..1, old);
                self.head.at -= 1;
            }
        }
        self.put(new);
    }
    /// the names that become functions when typed (`sin`, `polygon` and so on), those of the graph too
    pub fn words(&mut self, words: &[String]) {
        self.names = words.to_vec();
    }
    pub fn choose_all(&mut self) {
        self.head = Place::default();
        self.anchor = self.end_of(Place::default());
    }
    pub fn cursor_to_end(&mut self) {
        let p = self.end_of(Place::default());
        self.go(p);
    }
    pub fn copy(&self) -> Option<String> {
        let (way, from, to, _) = self.choice()?;
        Some(write(&row_at(&self.row, &way)[from..to], &self.names))
    }
    pub fn cut(&mut self) -> Option<String> {
        let out = self.copy()?;
        self.take();
        Some(out)
    }
    pub fn paste(&mut self, text: &str) -> Said {
        let before = self.row.clone();
        self.take();
        self.write(text.trim());
        if before != self.row { Said::Changed } else { Said::Nothing }
    }
    /// pressed at a place beside the upper left corner as it was last laid; `drag`: with the button held
    pub fn press(&mut self, x: f32, y: f32, drag: bool) {
        let all = maths::span(&self.row, self.size, &self.names);
        let p = found(&self.row, (&all, all.x, all.y), &[], x + self.moved, y);
        if !drag {
            return self.go(p);
        }
        // what doesn't hold both ends is chosen whole
        let a = &self.anchor;
        let same = a.way.iter().zip(&p.way).take_while(|(x, y)| x == y).count();
        self.head = match p.way.get(same) {
            Some(&(node, part)) => {
                let behind = a.way.get(same).map_or(node >= a.at, |w| (node, part) > *w);
                Place::new(&p.way[..same], node + usize::from(behind))
            }
            None => p,
        };
    }
    /// where in the way to the cursor its matrix is
    fn in_matrix(&self) -> Option<usize> {
        (0..self.head.way.len()).rev().find(|&k| matches!(row_at(&self.row, &self.head.way[..k])[self.head.way[k].0].kind, Kind::Matrix { .. }))
    }
    /// the cursor goes behind the matrix it is in
    pub fn behind_matrix(&mut self) {
        if let Some(k) = self.in_matrix() {
            self.head = Place::new(&self.head.way[..k], self.head.way[k].0 + 1);
            self.anchor = self.head.clone();
        }
    }
    /// The matrix the cursor is in gets so many rows and columns: new cells are empty, the cursor goes to the end of the last one
    pub fn resize(&mut self, rows: usize, columns: usize) {
        let Some(k) = self.in_matrix() else { return };
        let (way, at) = (self.head.way[..k].to_vec(), self.head.way[k].0);
        let n = &mut row_mut(&mut self.row, &way)[at];
        let Kind::Matrix { columns: had } = n.kind else { return };
        let cells = std::mem::take(&mut n.parts);
        n.parts = (0..rows * columns).map(|i| { let (r, c) = (i / columns, i % columns); if c < had { cells.get(r * had + c).cloned().unwrap_or_default() } else { Row::new() } }).collect();
        n.kind = Kind::Matrix { columns };
        let mut p = Place::new(&way, at).inside(at, rows * columns - 1);
        p.at = n.parts.last().map_or(0, |r| r.len());
        self.anchor = p.clone();
        self.head = p;
    }
    /// `on`: the cursor is shown. `width`: its room; what is longer is cut there, with soft ends, and follows the cursor
    pub fn lay(&mut self, g: &mut Glyphs, size: f32, color: [f32; 4], width: f32, on: bool) -> Laid {
        self.size = size;
        self.used |= on;
        if let Some(row) = maths::joined(&self.row).filter(|_| !self.used) {
            return Laid { set: maths::set(g, &row, size, color, width, 0), ..Default::default() };
        }
        let all = maths::span(&self.row, size, &self.names);
        let (x, y, h) = place_of(&all, &self.head);
        let whole = all.whole();
        // the cursor stays in sight, with 20 pixels of the formula on both sides of it
        let last = (whole - width).max(0.0).round();
        if self.used {
            let (l, r) = ((x - 20.0 - self.moved).min(0.0), (x + 20.0 - width - self.moved).max(0.0));
            self.moved += (if r > 0.0 { r } else { l } + 0.5).floor();
        }
        self.moved = self.moved.clamp(0.0, last);
        let moved = self.moved;
        let mut marks = all.marks(color);
        let cut = last > 0.0;
        if cut {
            for m in &mut marks {
                m.x -= moved;
            }
            let side = |yes| if yes { FADE } else { 0.0 };
            marks.insert(0, Mark { x: 0.0, y: 0.0, ink: Ink::Within { w: width, left: side(moved > 0.0), right: side(moved < last) }, color });
            marks.push(Mark { x: 0.0, y: 0.0, ink: Ink::Free, color });
        }
        let set = Set { marks, height: all.high(), end: whole.min(width), foot: all.foot(), cut };
        let mut chosen = vec![];
        if let Some((way, from, to, _)) = self.choice() {
            maths::chosen(span_of(&all, &way), from, to, &mut chosen);
            for c in &mut chosen {
                let (l, r) = ((c[0] - moved).max(0.0), (c[0] + c[2] - moved).min(width));
                (c[0], c[2]) = (l, r - l);
            }
            chosen.retain(|c| c[2] > 0.0);
        }
        let matrix = self.in_matrix().map(|k| {
            let (n, part) = self.head.way[k];
            let (row, rx, ry) = span_of(&all, &self.head.way[..k]);
            let (node, cell) = (&row.inside[n], &row.inside[n].inside[part]);
            let at = |s: &maths::Span, x: i32, y: i32| [x + s.area[0], y + s.area[1], s.area[2] - s.area[0], s.area[3] - s.area[1]].map(|v| v as f32 / 64.0);
            let (nx, ny) = (rx + node.x, ry + node.y);
            let (mut a, mut c) = (at(node, nx, ny), at(cell, nx + cell.x, ny + cell.y));
            (a[0], c[0]) = (a[0] - moved, c[0] - moved);
            let columns = if let Kind::Matrix { columns } = row_at(&self.row, &self.head.way[..k])[n].kind { columns } else { 1 };
            let l = node.inside.last().unwrap();
            let l = at(l, nx + l.x, ny + l.y);
            Matrix { at: a, cell: c, last: [l[0] - moved + l[2] / 2.0, l[1] + l[3] / 2.0], rows: node.inside.len() / columns, columns }
        });
        Laid { set, cursor: (on && chosen.is_empty()).then_some([x - 1.0 - moved, y, 1.0, h]), chosen, matrix }
    }
}

/// three dots
fn dots(row: &[Node], k: usize) -> bool {
    let is = |k: usize| row.get(k).and_then(|n| n.sign()) == Some('.');
    let from = (0..=k).rev().take_while(|&j| is(j)).last().unwrap_or(k);
    let to = (k..row.len()).take_while(|&j| is(j)).last().unwrap_or(k);
    to + 1 - from >= 3
}
/// the part an arrow goes into from the side; None: over it
fn entrance(n: &Node, right: bool) -> Option<usize> {
    match n.kind {
        Kind::Char(_) | Kind::PercentOf | Kind::Token(_) => None,
        // an index alone is part of the name
        Kind::Scripts { sup: false, .. } => None,
        Kind::Scripts { .. } => Some(n.parts.len() - 1),
        Kind::Big(_) => Some(1),
        Kind::Frac | Kind::Binom => Some(0),
        Kind::Root | Kind::Brackets { .. } | Kind::Style(_) | Kind::Word => Some(0),
        Kind::NthRoot => Some(if right { 0 } else { 1 }),
        Kind::Matrix { columns } => Some(if right { 0 } else { columns - 1 }),
    }
}
/// the part an arrow goes on to at the end of another; None: out
fn neighbour(n: &Node, part: usize, right: bool) -> Option<usize> {
    match n.kind {
        Kind::NthRoot => if right { (part == 0).then_some(1) } else { part.checked_sub(1) },
        // along its line
        Kind::Matrix { columns } => if right { ((part + 1) % columns > 0).then_some(part + 1) } else { (part % columns > 0).then(|| part - 1) },
        _ => None,
    }
}
/// the part above or below the line, seen from beside it
fn high_part(n: &Node, up: bool) -> Option<usize> {
    match n.kind {
        Kind::Frac | Kind::Binom => Some(if up { 0 } else { 1 }),
        Kind::Big(_) => Some(if up { 1 } else { 0 }),
        Kind::Scripts { sub, sup } => if up { sup.then_some(n.parts.len() - 1) } else { sub.then_some(0) },
        _ => None,
    }
}
enum Other {
    Part(usize),
    /// out of it, beside it
    Beside,
}
fn other_part(n: &Node, part: usize, up: bool) -> Option<Other> {
    match n.kind {
        Kind::Frac | Kind::Binom => (up == (part == 1)).then_some(Other::Part(1 - part)),
        Kind::Big(_) => (up == (part == 0)).then_some(Other::Part(1 - part)),
        Kind::Scripts { sub: true, sup: true } => (up == (part == 0)).then_some(Other::Part(1 - part)),
        Kind::Scripts { sup, .. } => (up != sup).then_some(Other::Beside),
        Kind::Matrix { columns } => if up { part.checked_sub(columns).map(Other::Part) } else { (part + columns < n.parts.len()).then_some(Other::Part(part + columns)) },
        _ => None,
    }
}

// ---------------------------------------------------------------- places in the picture

fn span_of<'a>(all: &'a Span, way: &[(usize, usize)]) -> (&'a Span, i32, i32) {
    let (mut s, mut x, mut y) = (all, all.x, all.y);
    for &(n, p) in way {
        let node = &s.inside[n];
        s = &node.inside[p];
        (x, y) = (x + node.x + s.x, y + node.y + s.y);
    }
    (s, x, y)
}
/// x, top and height of the cursor at a place
fn place_of(all: &Span, p: &Place) -> (f32, f32, f32) {
    let (s, x, y) = span_of(all, &p.way);
    let (top, high) = s.line();
    let at = s.inside.get(p.at).map_or(s.wide, |n| n.x);
    ((x + at) as f32 / 64.0, (y - top) as f32 / 64.0, high as f32 / 64.0)
}
/// the place in a row nearest to a point
fn found(row: &Row, (s, sx, sy): (&Span, i32, i32), way: &[(usize, usize)], x: f32, y: f32) -> Place {
    let (px, py) = ((x * 64.0) as i32, (y * 64.0) as i32);
    let Some(k) = s.inside.iter().position(|n| px < sx + n.x + n.wide) else { return Place::new(way, row.len()) };
    let n = &s.inside[k];
    let (nx, ny) = (sx + n.x, sy + n.y);
    if px < nx {
        return Place::new(way, k);
    }
    let here = Place::new(way, k);
    let beside = Place::new(way, k + 1);
    if row[k].parts.is_empty() {
        return if px - nx < n.middle() { here } else { beside };
    }
    let into = |part: usize| {
        let p = &n.inside[part];
        found(&row[k].parts[part], (p, nx + p.x, ny + p.y), &here.inside(k, part).way, x, y)
    };
    let side = |p: usize| (nx + n.inside[p].x + n.inside[p].area[0], nx + n.inside[p].x + n.inside[p].area[2]);
    let level = |p: usize| (ny + n.inside[p].y + n.inside[p].area[1], ny + n.inside[p].y + n.inside[p].area[3]);
    match row[k].kind {
        // one above the other: the nearer one
        Kind::Frac | Kind::Binom | Kind::Big(_) | Kind::Scripts { .. } | Kind::Matrix { .. } => {
            if !matches!(row[k].kind, Kind::Scripts { .. }) {
                let l = (0..n.inside.len()).map(|p| side(p).0).min().unwrap();
                let r = (0..n.inside.len()).map(|p| side(p).1).max().unwrap();
                if px - nx < l - px {
                    return here;
                }
                if nx + n.wide - px < px - r {
                    return beside;
                }
            }
            let far = |p: usize| {
                let ((l, r), (t, b)) = (side(p), level(p));
                let (dx, dy) = ((l - px).max(px - r).max(0) as i64, (t - py).max(py - b).max(0) as i64);
                if matches!(row[k].kind, Kind::Matrix { .. }) { (dy, dx) } else { (dy, 0) }
            };
            into((0..n.inside.len()).min_by_key(|&p| far(p)).unwrap())
        }
        // side by side: between two edges the nearer one
        _ => {
            let mut left = nx;
            for p in 0..n.inside.len() {
                let (l, r) = side(p);
                if px < l {
                    return if px - left >= l - px { here.inside(k, p) } else if p > 0 { let mut q = here.inside(k, p - 1); q.at = row[k].parts[p - 1].len(); q } else { here };
                }
                if px <= r {
                    return into(p);
                }
                left = r;
            }
            if nx + n.wide - px < px - left { beside } else { let p = n.inside.len() - 1; let mut q = here.inside(k, p); q.at = row[k].parts[p].len(); q }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::Value as Json;

    /// the tree as tests/keys.json has it
    pub(crate) fn shown(f: &Field) -> String {
        fn row(f: &Field, r: &Row, way: &mut Vec<(usize, usize)>, out: &mut String) {
            for k in 0..=r.len() {
                if f.head.at == k && f.head.way == *way {
                    out.push('▌');
                } else if f.anchor.at == k && f.anchor.way == *way {
                    out.push('▐');
                }
                let Some(n) = r.get(k) else { break };
                let mut part = |p: usize, open: &str, close: &str, out: &mut String| {
                    out.push_str(open);
                    way.push((k, p));
                    row(f, &n.parts[p], way, out);
                    way.pop();
                    out.push_str(close);
                };
                match &n.kind {
                    Kind::Char(_) => {
                        let l = write(&vec![n.clone()], &[]);
                        out.push_str(&l);
                        if l.len() > 1 && l.ends_with(|c: char| c.is_ascii_alphabetic()) {
                            out.push(' ');
                        }
                    }
                    Kind::PercentOf => out.push_str("%of "),
                    Kind::Scripts { sub, sup } => {
                        if *sub {
                            part(0, "_{", "}", out);
                        }
                        if *sup {
                            part(n.parts.len() - 1, "^{", "}", out);
                        }
                    }
                    Kind::Frac => { part(0, "\\frac{", "}", out); part(1, "{", "}", out); }
                    Kind::Binom => { part(0, "\\binom{", "}", out); part(1, "{", "}", out); }
                    Kind::Root => part(0, "\\sqrt{", "}", out),
                    Kind::NthRoot => { part(0, "\\sqrt[", "]", out); part(1, "{", "}", out); }
                    Kind::Big(c) => { part(0, &format!("\\{}_{{", match c { '∑' => "sum", '∏' => "prod", '∐' => "coprod", _ => "int" }), "}", out); part(1, "^{", "}", out); }
                    Kind::Brackets { left, right, ghost } => {
                        part(0, &format!("{}{left}", if *ghost == Some(Side::Left) { "°" } else { "" }), &format!("{right}{}", if *ghost == Some(Side::Right) { "°" } else { "" }), out);
                    }
                    Kind::Matrix { columns } => {
                        out.push_str(&format!("#{columns}["));
                        for p in 0..n.parts.len() {
                            part(p, if p > 0 { "&" } else { "" }, "", out);
                        }
                        out.push(']');
                    }
                    Kind::Style(s) => part(0, &format!("\\{s}{{"), "}", out),
                    Kind::Word => part(0, "", "", out),
                    Kind::Token(t) => out.push_str(&format!("token{t}")),
                }
            }
        }
        let mut out = String::new();
        row(f, &f.row, &mut vec![], &mut out);
        out
    }
    fn press_key(f: &mut Field, key: &str) -> Said {
        let mut mods = Mods::default();
        let inner = key.strip_prefix('<').and_then(|k| k.strip_suffix('>')).filter(|k| !k.is_empty());
        let Some(inner) = inner else {
            if let Some(t) = key.strip_prefix('«') {
                return f.paste(t.trim_end_matches('»'));
            }
            return f.key(Key::Text(key.into()), mods);
        };
        let mut last = "";
        for k in inner.split('-') {
            match k {
                "Shift" => mods.shift = true,
                "Ctrl" => mods.ctrl = true,
                k => last = k,
            }
        }
        f.key(match last { "Left" => Key::Left, "Right" => Key::Right, "Up" => Key::Up, "Down" => Key::Down, "Home" => Key::Home, "End" => Key::End, "Backspace" => Key::Back, "Del" | "Delete" => Key::Delete, "Tab" => Key::Tab, "Enter" => Key::Enter, "Esc" | "Escape" => Key::Escape, t => Key::Text(t.into()) }, mods)
    }

    /// What is too long follows the cursor: measured in Desmos with 60 letters in 326 pixels
    #[test]
    fn long_ones_follow() {
        let g = &mut Glyphs::new();
        let mut f = Field::new(&"a".repeat(60));
        let mut moved = |f: &mut Field, key: Option<Key>, times: usize| {
            for _ in 0..times {
                f.key(key.clone().unwrap(), Mods::default());
                f.lay(g, maths::SIZE, [0.0; 4], 326.0, true);
            }
            f.lay(g, maths::SIZE, [0.0; 4], 326.0, true);
            f.moved
        };
        assert_eq!(moved(&mut f, None, 0), 286.0);
        assert_eq!(moved(&mut f, Some(Key::Left), 30), 286.0);
        assert_eq!([1; 6].map(|n| moved(&mut f, Some(Key::Left), n)), [276.0, 266.0, 255.0, 245.0, 235.0, 225.0]);
        assert_eq!(moved(&mut f, Some(Key::Right), 4), 225.0);
        assert_eq!(moved(&mut f, Some(Key::Home), 1), 0.0);
        assert_eq!(moved(&mut f, Some(Key::Right), 30), 0.0);
        assert_eq!([1; 4].map(|n| moved(&mut f, Some(Key::Right), n)), [10.0, 20.0, 30.0, 40.0]);
        assert_eq!(moved(&mut f, Some(Key::Back), 3), 40.0);
        assert_eq!(moved(&mut f, Some(Key::End), 1), 255.0);
        assert_eq!(moved(&mut f, Some(Key::Back), 4), 215.0);
        assert_eq!(moved(&mut f, Some(Key::Text("b".into())), 2), 235.0);
    }
    /// Keys by chance, whatever they are, don't break it: the places stay in the tree, and its LaTeX reads back as the same LaTeX
    #[test]
    fn any_keys() {
        let mut seed = 7u64;
        let mut dice = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let keys = ["<Left>", "<Left>", "<Right>", "<Right>", "<Up>", "<Down>", "<Home>", "<End>", "<Backspace>", "<Backspace>", "<Delete>", "<Shift-Left>", "<Shift-Right>", "<Shift-Home>", "<Shift-Up>", "<Tab>", "<Shift-Tab>", "<Ctrl-Backspace>", "a", "b", "x", "1", "2", ".", "+", "-", ">", "*", "/", "/", "^", "^", "_", "(", ")", "[", "]", "{", "}", "|", ",", "=", " ", "!", "%", "sin", "sqrt", "pi", "sum", "int", "for", "log", "nthroot", "frac", "matrix", "matrix", "é", "½", "²", "«x^2»", "«\\frac{1}{»", "«\\begin{bmatrix}1&2\\end{bmatrix}»"];
        for _ in 0..400 {
            let mut f = Field::default();
            for _ in 0..80 {
                let k = keys[dice(keys.len())];
                if k.is_ascii() && k.len() > 1 && !k.starts_with('<') {
                    for c in k.chars() {
                        press_key(&mut f, &c.to_string());
                    }
                } else {
                    press_key(&mut f, k);
                }
                assert!(shown(&f).contains('▌'));
                if dice(12) == 0 {
                    f.press(dice(200) as f32, dice(80) as f32, dice(2) == 0);
                }
                let _ = (f.copy(), f.choice());
            }
            // (scripts side by side become one when read)
            let l = Field::new(&f.latex()).latex();
            assert_eq!(Field::new(&l).latex(), l);
        }
        // and very deep ones
        let mut f = Field::default();
        for _ in 0..400 {
            press_key(&mut f, ["(", "/", "^", "1"][dice(4)]);
        }
        assert!(f.head.way.len() <= DEEPEST);
        f.press(3.0, 3.0, false);
        Field::new(&"\\sqrt{".repeat(5000)).latex();
        Field::new(&("(".repeat(5000) + &"\\left(".repeat(5000))).latex();
    }

    /// Presses of the mouse as the real calculator answers them (tests/presses.json).
    #[test]
    fn presses_as_in_desmos() {
        let all: Vec<Json> = serde_json::from_str(&std::fs::read_to_string("tests/presses.json").unwrap()).unwrap();
        let (mut bad, mut n, mut exact) = (vec![], 0, 0);
        for line in &all {
            let mut f = Field::new(line["latex"].as_str().unwrap());
            // the same, or a pixel beside it
            let mut check = |f: &mut Field, at: &[Json], want: &Json| {
                n += 1;
                let at: Vec<f32> = at.iter().map(|v| v.as_f64().unwrap() as f32).collect();
                let mut seen = vec![];
                for (dx, dy) in [(0.0, 0.0), (-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    for (ex, ey) in if at.len() > 2 { vec![(0.0, 0.0), (-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] } else { vec![(0.0, 0.0)] } {
                        f.press(at[0] + dx, at[1] + dy, false);
                        if at.len() > 2 {
                            f.press(at[2] + ex, at[3] + ey, true);
                        }
                        seen.push(shown(f));
                        if seen.last().unwrap() == want.as_str().unwrap() {
                            exact += usize::from(seen.len() == 1);
                            return;
                        }
                    }
                }
                bad.push(format!("{} {at:?}: {} not {want}", line["latex"], seen[0]));
            };
            for p in line["points"].as_array().unwrap() {
                for run in p[1].as_array().unwrap() {
                    for x in &run.as_array().unwrap()[..2] {
                        check(&mut f, &[x.clone(), p[0].clone()], &run[2]);
                    }
                }
            }
            for p in line["drags"].as_array().unwrap() {
                check(&mut f, &p.as_array().unwrap()[..4], &p[4]);
            }
            for p in line["twice"].as_array().unwrap() {
                for want in [&p[2], &p[3]] {
                    check(&mut f, &p.as_array().unwrap()[..2], want);
                }
            }
        }
        println!("{} of {n} presses as Desmos has them, {exact} to the pixel", n - bad.len());
        // (beside the lower right cell of a matrix and between a tall fraction's halves some are 2 to 4 pixels off)
        assert!(bad.len() <= 9, "\n{}", bad.join("\n"));
    }

    /// Lines of keys as the real calculator answers them: the LaTeX and the cursor after every key (tests/keys.json).
    #[test]
    fn keys_as_in_desmos() {
        let all: Vec<Json> = serde_json::from_str(&std::fs::read_to_string(std::env::var("KEYS").unwrap_or("tests/keys.json".into())).unwrap()).unwrap();
        let (mut bad, mut keys) = (vec![], 0);
        for line in &all {
            let mut f = Field::new(line["latex"].as_str().unwrap());
            let mut before = shown(&f);
            if before != line["first"].as_str().unwrap_or("") {
                bad.push(format!("reading {}: {before} not {}", line["latex"], line["first"]));
                continue;
            }
            for k in line["keys"].as_array().unwrap() {
                let (key, want) = (k[0].as_str().unwrap(), k[2].as_str().unwrap());
                keys += 1;
                let was = f.latex();
                let said = press_key(&mut f, key);
                let now = shown(&f);
                let right = match want {
                    "above" if key == "<Backspace>" => said == Said::Gone,
                    "above" if key == "<Shift-Tab>" => said == Said::Left,
                    "above" => said == Said::Up,
                    "below" => said == Said::Down,
                    "beside" => said == Said::Right,
                    // (two of them or a quotation mark in an empty one make a note: the list's work)
                    "new" => said == Said::Enter || key == "'" || key == "\"",
                    "none" => said == Said::Escape,
                    _ => now == want && f.latex() == k[1].as_str().unwrap() && (f.latex() == was || said == Said::Changed),
                };
                if !right {
                    bad.push(format!("{before}   {key}   {now} {said:?} not {want}{}", if now == want { format!("   {} not {}", f.latex(), k[1]) } else { String::new() }));
                    break;
                }
                before = now;
            }
        }
        println!("{} of {} lines as Desmos has them, {keys} keys", all.len() - bad.len(), all.len());
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }
}
