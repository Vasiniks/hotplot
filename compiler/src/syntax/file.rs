//! The lines of a source -> its declarations.
use super::lines::{Line, Lines, is_title, lines_and_groups, outside};
use super::reader::{OldLoops, Reader, bind, is_curve, summed, thousand_times};
use super::token::{Token, What};
use super::words::*;
use super::write::{show, runs};
use super::{Mistake, Result};
use crate::declaration::{Decl, Field, Kind, Var};
use crate::tree::{Binds, Node, Str, Tree, any, grouped, num, op, own_theta, set, thetas};
use Node::*;
use std::rc::Rc;

const NOTHING_INDENTED: &str = "nothing can stand indented here";
const NEEDS_LINES: &str = "this needs something indented under it";
const WHOSE_ELSE: &str = "this else could belong to either if: give the inner `if` a line of its own, further in than `then`, and put the else under the `if` it belongs to";

pub struct File {
    file: Str,
    /// the parameters of the part that is being read; None outside of parts
    given: Option<Vec<Str>>,
    old_loops: OldLoops,
    old_words: Vec<(usize, Str)>,
    /// in a construction, where everything is seen unless it says `show: no`
    building: bool,
}

pub fn read(text: &str, file: &Str) -> Result<Vec<Decl>> {
    let (lines, groups) = lines_and_groups(text, file)?;
    let mut out = File { file: file.clone(), given: None, old_loops: OldLoops::default(), old_words: vec![], building: false }.declarations(&lines)?;
    if let Some(d) = out.first_mut() {
        d.words.extend(groups.iter().flat_map(|g| g.old.iter().map(|&sign| (g.first, sign.into()))));
    }
    Ok(out)
}

/// what stands behind `name =`, when its value stands in the lines under it
enum Under {
    Nothing,
    Steps,
    Sum(Str),
    Cases(Tree),
}

impl File {
    fn reader(&self, line: &Line) -> Reader {
        Reader::new(line.tokens.clone(), &self.file, line.number, &self.old_loops)
    }

    fn fail<T>(&self, line: &Line, message: impl Into<String>) -> Result<T> {
        Err(Mistake { message: message.into(), file: self.file.clone(), line: line.number })
    }

    /// nothing may stand under this line
    fn alone(&self, line: &Line) -> Result<()> {
        self.none_of(&line.under)
    }

    fn none_of(&self, lines: &[Rc<Line>]) -> Result<()> {
        lines.first().map_or(Ok(()), |x| self.fail(x, NOTHING_INDENTED))
    }

    fn declarations(&mut self, lines: &[Rc<Line>]) -> Result<Vec<Decl>> {
        lines.iter().map(|x| self.declaration(x)).collect()
    }

    fn declaration(&mut self, x: &Line) -> Result<Decl> {
        let (n, w) = (self.old_loops.borrow().len(), self.old_words.len());
        let mut d = self.declared(x)?;
        d.loops = self.old_loops.borrow()[n..].to_vec();
        d.loops.sort_unstable();
        d.loops.dedup();
        d.words = self.old_words[w..].to_vec();
        let own = if d.is(Kind::Part) { vec![] } else { d.params().to_vec() };
        for x in d.formulas_mut() {
            if any(x, |y| **y == Word("theta")) {
                *x = own_theta(&thetas(x), &own, "theta");
            }
        }
        Ok(d)
    }

    fn declared(&mut self, x: &Line) -> Result<Decl> {
        let mut d = Decl::new(Kind::Note, &self.file, x.number);
        d.type_word = x.said.clone();
        if let Some(new) = x.said.as_deref().and_then(today) {
            d.type_word = Some(new.into());
            self.old_words.extend(x.said.clone().map(|word| (x.number, word)));
        }
        if let Some(note) = &x.note {
            if let Some(under) = x.under.first() {
                return self.fail(under, "nothing can stand indented under a note");
            }
            d.text = unwrap(note).into();
            return Ok(d);
        }
        if matches!(&x.tokens[..], [one] if one.is_word("quote")) {
            return self.fail(x, "write the text in quotes: quote \"text\", or under it if it has several lines");
        }
        if let (true, Some(under)) = (x.said.as_deref() == Some("quote"), x.under.first()) {
            return self.fail(under, "nothing can stand indented under a quote");
        }
        if let [part, n] = &x.tokens[..]
            && part.is("part")
            && !x.under.is_empty()
            && n.text.starts_with(|c: char| c.is_ascii_lowercase())
        {
            let n = &n.text;
            return self.fail(x, format!("a part needs brackets, also when it takes no values: part {n}()   (a folder with this title: \"part {n}\")"));
        }
        if matches!(&x.tokens[..], [one] if one.is_word("construction")) && !x.under.is_empty() {
            return self.construction(d, x);
        }
        let mut tokens = x.tokens.clone();
        if is_title(&tokens) && x.under.iter().any(|y| y.is_quote() || !y.tokens.first().is_some_and(Token::is_name) || !y.tokens.get(1).is_some_and(|t| t.is(":"))) {
            let title = if tokens[0].what == What::Text {
                tokens[0].clone()
            } else {
                let words: Vec<&str> = tokens.iter().map(|t| &*t.text).collect();
                Token::new(What::Text, &format!("\"{}\"", words.join(" ")), x.number)
            };
            tokens = vec![Token::new(What::Name, "folder", x.number), title]; // a title with things under it: folder "title"
        }
        let mut r = Reader::new(tokens, &self.file, x.number, &self.old_loops);
        if r.what() == What::Text && r.what_at(1) == What::End {
            // "a text by itself" is a note, as in Desmos
            if let Some(under) = x.under.first() {
                return self.fail(under, "nothing can stand indented under a quote");
            }
            if x.said.is_none() {
                self.old_words.push((x.number, "\"".into()));
            }
            d.type_word = None;
            d.text = r.string()?.into();
            return Ok(d);
        }
        let word: Str = r.peek_at(0).unwrap_or("").into();
        if &*word == "part" && x.said.is_none() && r.what_at(1) == What::Name {
            r.i += 1;
            return self.part(d, r, x);
        }
        if !r.sees_at(1, "=") {
            r.i += 1;
            match &*word {
                "enum" => return self.listed(Decl { kind: Kind::Enum, ..d }, r, x),
                "record" => return self.listed(Decl { kind: Kind::Record, ..d }, r, x),
                "table" => return self.table(d, r, x),
                "when" => return self.when(d, r, x),
                "sequence" => return self.sequence(d, r, x),
                _ => r.i -= 1,
            }
        }
        if let Some(used) = self.used(&d, &mut r, x)? {
            return Ok(used);
        }
        if r.what() == What::Name
            && r.what_at(1) == What::Name
            && let Some(say) = other_word(&word)
        {
            return r.fail(say.replace("NAME", &r.t[r.i + 1].text));
        }
        if matches!(&*word, "draw" | "folder" | "image" | "include" | "raw") && r.sees_at(1, "=") {
            r.ident("a name")?; // says that it can't be a name
        }
        let mut below = Under::Nothing;
        self.head(&mut d, &mut r, x, &word, &mut below)?;
        if matches!(d.kind, Kind::Note | Kind::Include | Kind::Raw) {
            r.end()?;
        } else if r.properties_next() {
            return r.fail(format!("write options on lines of their own underneath, without brackets: {}: ...", r.t[r.i + 1].text));
        }
        r.end()?;
        self.body(d, x, below)
    }

    /// the line of a declaration itself
    fn head(&mut self, d: &mut Decl, r: &mut Reader, x: &Line, word: &str, below: &mut Under) -> Result<()> {
        if matches!(word, "folder" | "image" | "include" | "raw") {
            r.i += 1;
            d.kind = match word {
                "folder" => Kind::Folder,
                "image" => Kind::Image,
                "include" => Kind::Include,
                _ => Kind::Raw,
            };
            d.name = Some(r.string()?.into());
            if word == "raw" {
                if r.take("(") {
                    while !r.take(")") {
                        d.defines.push(r.ident("a name")?);
                        if !r.sees(")") {
                            r.need(",")?;
                        }
                    }
                }
                r.need("=")?;
                let Some(serde_json::Value::Object(json)) = r.literal()? else { return r.fail("expected json \"{...}\"") };
                d.json = json;
            }
        } else if word == "every" || word == "ticker" && r.what_at(1) == What::End {
            r.i += 1;
            if word == "every" {
                r.need("tick")?; // `every tick`: how it was written before; tidy writes it anew
            }
            d.kind = Kind::Every;
        } else if word == "action" {
            r.i += 1;
            d.kind = Kind::Action;
            if r.what() == What::Text {
                d.name = Some(r.string()?.into());
                d.nameless = true;
            } else {
                d.name = Some(r.ident("the name of the action")?);
                if r.sees("(") && !r.properties_next() {
                    d.params = Some(params(r)?);
                }
            }
        } else if r.what() == What::Text && r.sees_at(1, ":") {
            // "flower": ...   a drawing with a title, which no formula can read
            self.titled(d, r)?;
        } else if word == "draw" {
            // how it was written before `show: yes`; tidy writes it anew
            r.i += 1;
            d.kind = Kind::Draw;
            d.old = true;
            let (var, fcn) = (r.take("var"), r.take("fcn"));
            if r.what() == What::Text {
                self.titled(d, r)?;
            } else if r.what() == What::Name && !r.sees_any(&["x", "y", "r"]) && defines(r) {
                d.shown = true;
                d.var = if var { Var::Yes } else { Var::No };
                *below = self.definition(d, r, fcn)?;
            } else {
                d.body = Some(r.drawn()?);
            }
            if (var || fcn) && !d.is(Kind::Define) {
                return r.fail("var and fcn need a name: draw var place = (0, 0)");
            }
        } else {
            let (var, fcn) = (r.take("var"), r.take("fcn")); // both may be left out: they only help the reader
            if var || fcn || defines(r) && (x.said.is_some() || !is_curve(&r.t)) {
                d.bare = !(x.said.is_some() || var || fcn);
                d.var = if var { Var::Yes } else { Var::No };
                *below = self.definition(d, r, fcn)?;
                return Ok(());
            }
            // y = sin(x)   x^2 + y^2 = 4   (1, 2): there to be seen
            if r.t.iter().any(|t| t.is_sign("->")) {
                return r.fail("something that happens needs a name: go = money -> 1");
            }
            if r.what() == What::Name && r.sees_at(1, ":") {
                return r.fail(format!("{word}: ... is an option: it stands indented under what it belongs to"));
            }
            let starts_value = matches!(r.what(), What::Name | What::Num) || r.sees_any(&["(", "[", "-"]);
            if !starts_value || is_syntax(word) && !matches!(word, "if" | "yes" | "no" | "not" | "latex") {
                return r.fail(format!("expected a definition (name = value), something to show, image, action, folder ..., found '{}'", r.here()));
            }
            d.kind = Kind::Draw;
            d.body = Some(r.drawn()?);
        }
        Ok(())
    }

    fn titled(&mut self, d: &mut Decl, r: &mut Reader) -> Result<()> {
        d.kind = Kind::Draw;
        d.name = Some(r.string()?).filter(|s| !s.is_empty()).map(Str::from);
        r.need(":")?;
        d.body = Some(r.drawn()?);
        Ok(())
    }

    /// the lines under a declaration: its value, its options, what stands in it
    fn body(&mut self, mut d: Decl, x: &Line, below: Under) -> Result<Decl> {
        let mut under: Lines = x.under.clone();
        if x.does {
            if !d.is(Kind::Define) || d.shown {
                return self.fail(x, "a drawing can't do something: give it `click: name -> value` instead");
            }
            d.kind = Kind::Action;
        }
        match below {
            Under::Steps if !x.does => (d.body, under) = some_first(self.steps(under, x)?),
            Under::Sum(word) => (d.body, under) = some_first(self.sum_under(&word, &under, x)?),
            Under::Cases(of) => {
                d.body = Some(self.cases(of, &under, x, false)?);
                under = vec![];
            }
            _ => {}
        }
        if matches!(d.kind, Kind::Include | Kind::Raw) {
            self.alone(x)?;
        }
        let (mut rest, mut seen): (Lines, Vec<Str>) = (vec![], vec![]);
        for y in &under {
            if y.is_option() && rest.is_empty() {
                self.option(&mut d, y, &mut seen)?;
            } else {
                rest.push(y.clone());
            }
        }
        let asks = |n: &Str| self.given.as_ref().is_some_and(|given| given.contains(n));
        if self.building {
            d.object = true;
            if d.is(Kind::Define) && !d.has_params() {
                d.fields.entry("show".into()).or_insert(Field::yes(true));
            }
        }
        if matches!(d.kind, Kind::Define | Kind::Draw | Kind::Image)
            && let Some(Field::Tree(show)) = d.fields.get("show")
            && matches!(&**show, Name(n) if asks(n))
        {
            d.shown = true; // show: visible   with a parameter of the part: each use says it
            d.later = true;
        } else {
            settle(&mut d).or_else(|message| self.fail(under.iter().find(|y| y.starts("show")).map_or(x, |y| y), message))?;
        }
        if d.is(Kind::Folder) {
            d.items = self.declarations(&rest)?;
        } else if d.is(Kind::Action) && d.body.is_some() || d.is(Kind::Define) && !rest.is_empty() && !d.shown && d.slider.is_empty() {
            d.kind = Kind::Action; // name = go   and more actions in the lines under it
            let mut does: Vec<Tree> = d.body.take().into_iter().collect();
            if !rest.is_empty() {
                does.push(self.block(rest, x)?);
            }
            d.body = Some(flat_group(does));
        } else if matches!(d.kind, Kind::Action | Kind::Every) {
            d.body = Some(self.block(rest, x)?);
        } else if let Some(y) = rest.first() {
            return self.fail(y, "expected a property here, like `color: red`");
        }
        Ok(d)
    }

    /// the objects of Desmos Geometry: a folder of its own there, which can hold nothing else
    fn construction(&mut self, d: Decl, x: &Line) -> Result<Decl> {
        self.building = true;
        let items = self.declarations(&x.under)?;
        self.building = false;
        for (y, line) in items.iter().zip(&x.under) {
            if y.is(Kind::Draw) {
                return self.fail(line, "an object of a construction needs a name: shape side = segment(P, Q)");
            }
            if !matches!(y.kind, Kind::Define | Kind::Note | Kind::Raw) {
                return self.fail(line, "only objects stand in a construction, like `point P = (1, 2)` or `shape side = segment(P, Q)`");
            }
        }
        Ok(Decl { kind: Kind::Folder, name: Some("geometry".into()), object: true, items, ..d })
    }

    /// a line `word: value` under a declaration
    fn option(&mut self, d: &mut Decl, y: &Line, seen: &mut Vec<Str>) -> Result<()> {
        let mut r = self.reader(y);
        let option = y.tokens[0].text.clone();
        if &*option != "click" && r.sees_at(2, "match") {
            r.i += 3;
            let of = r.sum()?;
            r.end()?;
            if seen.contains(&option) {
                return self.fail(y, format!("{option} is written twice"));
            }
            seen.push(option.clone());
            let value = self.cases(of, &y.under, y, false)?;
            d.fields.insert(option, Field::Tree(value));
            return Ok(());
        }
        if d.is(Kind::Every) && &*option == "period" {
            r.t = period(r.t);
        }
        r.property(d, seen)?;
        r.end()?;
        if &*option == "click" && !d.fields.contains_key("click") {
            let does = self.block(y.under.clone(), y)?;
            d.fields.insert(option, Field::Tree(does));
            return Ok(());
        }
        self.alone(y)
    }

    /// part button(text, place, size = 1):   and under it what it is made of
    fn part(&mut self, mut d: Decl, mut r: Reader, x: &Line) -> Result<Decl> {
        d.kind = Kind::Part;
        let own = r.ident("the name of the part")?;
        if !r.sees("(") {
            return r.fail(format!("a part needs brackets, also when it takes no values: part {own}()   (a folder with this title needs quotes)"));
        }
        d.name = Some(own);
        r.need("(")?;
        while !r.take(")") {
            let n = r.ident("a parameter")?;
            if d.takes.iter().any(|(m, _)| *m == n) {
                return r.fail("two parameters have the same name");
            }
            let v = if r.take("=") { Some(argument(&mut r)?) } else { None };
            if v.is_none() && matches!(d.takes.last(), Some((_, Some(_)))) {
                return r.fail(format!("{n} needs a value, too (= ...): after a parameter that may be left out, all may"));
            }
            d.takes.push((n, v));
            if !r.sees(")") {
                r.need(",")?;
            }
        }
        r.end()?;
        if x.under.is_empty() {
            return self.fail(x, "what the part is made of stands under it, indented by four spaces");
        }
        if self.given.is_some() {
            return self.fail(x, "a part can't be written inside a part: write it beside it, and use it here");
        }
        self.given = Some(d.takes.iter().map(|(n, _)| n.clone()).collect());
        d.items = self.declarations(&x.under)?;
        self.given = None;
        Ok(d)
    }

    /// button("Buy", place: (0, 1)) or part sell = button(...). None when this can be something else: parts.rs knows which
    /// names are parts
    fn used(&mut self, d: &Decl, r: &mut Reader, x: &Line) -> Result<Option<Decl>> {
        let t = &r.t[..r.t.len() - 1];
        let named = t.len() > 1 && t[0].is_name() && t[1].is("=");
        let at = if named { 2 } else { 0 };
        let wanted = x.said.as_deref() == Some("part");
        let mut whole = t.len() > at + 2 && t[at].is_name() && !is_reserved(&t[at].text) && t[at + 1].is("(");
        let (mut depth, mut special) = (0, false);
        for n in if whole { at..t.len() } else { 0..0 } {
            depth += t[n].opens();
            if n > at && depth == 0 && n < t.len() - 1 {
                whole = false;
                break;
            }
            special |= t[n].what == What::Text && !t[n - 1].is_any(&["latex", ".", "json"]) || t[n].is_sign("->") || t[n].is_sign(":") && depth == 1;
        }
        if !whole || !(wanted || special) {
            if wanted {
                let n = if named { &t[0].text } else { "sell" };
                return r.fail(format!("a part stands here with its values in brackets, like: part {n} = button(...)"));
            }
            return Ok(None);
        }
        let mut out = Decl { kind: Kind::Use, ..d.clone() };
        r.i = at;
        out.of = r.ident("the name of a part")?;
        if named {
            r.i = 0;
            out.name = Some(r.ident("a name")?);
            out.bare = !wanted;
            r.i = at + 1;
        }
        r.need("(")?;
        while !r.take(")") {
            let mut n = None;
            if r.what() == What::Name && r.sees_at(1, ":") {
                n = r.peek_at(0).map(Str::from);
                r.i += 2;
            }
            out.args.push((n, argument(r)?));
            if !r.sees(")") {
                r.need(",")?;
            }
        }
        r.end()?;
        match x.under.first() {
            Some(y) => self.fail(y, format!("nothing can stand under a use of a part: give {} a parameter for it", out.of)),
            None => Ok(Some(out)),
        }
    }

    /// sequence payCards   with actions under it and `wait 350 ms` between them
    fn sequence(&mut self, mut d: Decl, mut r: Reader, x: &Line) -> Result<Decl> {
        d.kind = Kind::Sequence;
        d.name = Some(r.ident("the name of the sequence")?);
        if r.sees("(") {
            return r.fail("a sequence takes no values: write them to a variable before you start it");
        }
        r.end()?;
        let (mut now, mut wait): (Lines, Option<Tree>) = (vec![], None);
        for y in &x.under {
            if y.is_quote() {
                return self.fail(y, "a quote can't stand inside a sequence: write it above");
            }
            let mut r = self.reader(y);
            if r.sees("repeat") && r.sees_at(1, ":") {
                if d.repeat.is_some() {
                    return self.fail(y, "repeat is written twice");
                }
                r.i += 2;
                d.repeat = Some(r.value()?);
            } else if r.sees("wait") && r.what_at(1) != What::End && !["->", ".", ","].iter().any(|s| r.sees_at(1, s)) {
                self.step(&mut d, &mut now, &mut wait, y)?;
                r.i += 1;
                let many = r.t.len();
                let seconds = many > 3 && {
                    let (last, before) = (&r.t[many - 2], &r.t[many - 3]);
                    let counted = matches!(before.what, What::Num | What::Name) || before.is_any(&[")", "]"]);
                    let has_unit = counted && (last.is_word("ms") || last.is_word("s"));
                    let seconds = has_unit && last.is("s");
                    if has_unit {
                        r.t.remove(many - 2);
                    }
                    seconds
                };
                let v = r.value()?;
                wait = Some(match &*v {
                    _ if !seconds => v,
                    Num(n) => thousand_times(n),
                    _ => op('*', v, num("1000")),
                });
            } else {
                now.push(y.clone());
                continue;
            }
            r.end()?;
            self.alone(y)?;
        }
        self.step(&mut d, &mut now, &mut wait, x)?;
        if d.steps.is_empty() { self.fail(x, NEEDS_LINES) } else { Ok(d) }
    }

    /// what stood before a `wait` (or the end) as one step
    fn step(&mut self, d: &mut Decl, now: &mut Lines, wait: &mut Option<Tree>, line: &Line) -> Result<()> {
        if !now.is_empty() || wait.is_some() {
            let does = if now.is_empty() { None } else { Some(self.block(std::mem::take(now), line)?) };
            d.steps.push((wait.take(), does));
        }
        Ok(())
    }

    fn when(&mut self, mut d: Decl, mut r: Reader, x: &Line) -> Result<Decl> {
        d.kind = Kind::When;
        d.cond = Some(r.logic()?);
        r.end()?;
        if x.under.is_empty() {
            return self.fail(x, NEEDS_LINES);
        }
        d.items = self.declarations(&x.under)?;
        for (y, line) in d.items.iter().zip(&x.under) {
            if matches!(y.kind, Kind::Every | Kind::Include | Kind::Folder | Kind::Raw | Kind::Part) {
                return self.fail(line, format!("{} can't stand in a when", if y.is(Kind::Every) { "the ticker" } else { y.kind.word() }));
            }
            if y.is(Kind::Draw) && matches!(y.body.as_deref(), Some(Compare(..))) {
                return self.fail(line, "a drawn equation or inequality can't stand in a when");
            }
        }
        Ok(d)
    }

    /// enum screen: start, shop = 5   record held: id, price = [3]   or one to a line under it, with notes
    fn listed(&mut self, mut d: Decl, mut r: Reader, x: &Line) -> Result<Decl> {
        let kind = d.kind.word();
        d.name = Some(r.ident(&format!("the name of the {kind}"))?);
        if r.take(":") {
            self.listed_names(&mut d, &mut r, x.number)?;
        }
        r.end()?;
        for y in &x.under {
            if y.is_quote() {
                let note = self.declaration(y)?;
                d.items.push(note);
                continue;
            }
            self.listed_names(&mut d, &mut self.reader(y), y.number)?;
            self.alone(y)?;
        }
        if d.items.iter().any(|y| y.is(Kind::Define)) { Ok(d) } else { self.fail(x, format!("this {kind} is empty")) }
    }

    fn listed_names(&self, d: &mut Decl, r: &mut Reader, line: usize) -> Result<()> {
        loop {
            if r.what() != What::Name {
                return r.fail(format!("expected a name, found '{}'", r.here()));
            }
            let n = r.t[r.i].text.clone();
            if d.items.iter().any(|y| y.name.as_ref() == Some(&n)) {
                return r.fail(format!("{n} stands twice in this {}", d.kind.word()));
            }
            r.i += 1;
            let given = if r.take("=") { Some(r.value()?) } else { None };
            let whole = |v: &Tree| matches!(&**v, Num(n) if n.bytes().all(|b| b.is_ascii_digit()));
            let value = match given {
                Some(v) if d.is(Kind::Enum) && !whole(&v) => return r.fail("a name in an enum stands for a whole number"),
                Some(v) => v,
                None if d.is(Kind::Record) => Tree::new(List(vec![])),
                None => match d.items.iter().rfind(|y| y.is(Kind::Define)).and_then(|y| y.body.as_deref()) {
                    Some(Num(before)) => num(&one_more(before)),
                    _ => num("1"),
                },
            };
            let var = if d.is(Kind::Record) { Var::Yes } else { Var::No };
            d.items.push(Decl { name: Some(n), body: Some(value), var, ..Decl::new(Kind::Define, &self.file, line) });
            if !r.take(",") {
                return r.end();
            }
        }
    }

    fn table(&mut self, mut d: Decl, mut r: Reader, x: &Line) -> Result<Decl> {
        d.kind = Kind::Table;
        d.name = Some(r.ident("the name of the table")?);
        r.end()?;
        if let Some(y) = x.under.iter().find(|y| y.is_quote() || !y.under.is_empty()) {
            return self.fail(y, "only rows stand in a table, all indented alike");
        }
        let [head, below @ ..] = &x.under[..] else { return self.fail(x, "a table needs a line with the names of its columns and rows under it") };
        if below.is_empty() {
            return self.fail(x, "a table needs a line with the names of its columns and rows under it");
        }
        if !head.tokens.iter().all(Token::is_name) {
            return self.fail(head, "the first line of a table names its columns");
        }
        let columns: Vec<Str> = head.tokens.iter().map(|t| t.text.clone()).collect();
        if let Some(n) = twice(&columns) {
            return self.fail(head, format!("two columns are called {n}"));
        }
        let rows = below.iter().map(|y| self.cells(y, columns.len())).collect::<Result<Vec<_>>>()?;
        let is_text = |x: &Tree| matches!(**x, Text(_));
        let named = is_text(&rows[0][0]);
        for (y, cells) in below.iter().zip(&rows) {
            if cells.iter().enumerate().any(|(n, c)| is_text(c) != (named && n == 0)) {
                return self.fail(y, "a text names the row: it stands in the first column, in every row or in none (Desmos has no text values)");
            }
        }
        if columns.len() == usize::from(named) {
            return self.fail(head, "a table needs a column with numbers");
        }
        if named {
            let names: Vec<Str> = rows.iter().filter_map(|cells| if let Text(s) = &*cells[0] { Some(s.clone()) } else { None }).collect();
            if let Some(n) = twice(&names) {
                let line = names.iter().position(|m| *m == n).unwrap_or(0);
                return self.fail(&below[line], format!("two rows are called \"{n}\""));
            }
            d.rows = Some(names);
            d.title = Some(columns[0].clone());
        }
        for (n, column) in columns.into_iter().enumerate().skip(usize::from(named)) {
            let list = Tree::new(List(rows.iter().map(|cells| cells[n].clone()).collect()));
            d.items.push(Decl { name: Some(column), body: Some(list), ..Decl::new(Kind::Define, &self.file, head.number) });
        }
        Ok(d)
    }

    /// a row of a table
    fn cells(&self, y: &Line, columns: usize) -> Result<Vec<Tree>> {
        let (mut r, mut cells) = (self.reader(y), vec![]);
        while r.what() != What::End {
            let minus = r.take("-");
            if r.what() == What::Text && !minus {
                cells.push(Tree::new(Text(r.string()?.into())));
            } else if r.what() == What::Num || !minus && r.sees_any(&["(", "yes", "no"]) {
                let value = r.atom()?;
                cells.push(if minus { Tree::new(Neg(value)) } else { value });
            } else {
                return r.fail(format!("a cell is a number, yes, no, a text or a formula in brackets, not '{}'", r.here()));
            }
        }
        if cells.len() != columns {
            return self.fail(y, format!("this row has {} cells, but the table has {columns} columns", cells.len()));
        }
        Ok(cells)
    }

    fn definition(&mut self, d: &mut Decl, r: &mut Reader, fcn: bool) -> Result<Under> {
        d.kind = Kind::Define;
        if fcn && is_curve(&r.t[r.i..]) {
            return r.fail(format!("{}(...) = ... is a curve, which defines no function: leave out fcn", r.t[r.i].text));
        }
        let n = r.ident("a name")?;
        d.name = Some(n.clone());
        if r.sees("(") {
            d.params = Some(params(r)?);
        }
        if d.var != Var::No && d.has_params() {
            return r.fail(format!("{n}(...) takes values, so it is a function: write fcn, or neither"));
        }
        if fcn && !d.has_params() {
            return r.fail(format!("{n} takes no values in brackets, so it is not a function: write what it is (number, point ...)"));
        }
        d.fcn = fcn;
        r.need("=")?;
        if let Some(of) = r.matched()? {
            return Ok(Under::Cases(of));
        }
        if r.what_at(1) == What::End
            && let Some(word) = r.peek_at(0).filter(|w| is_sum(w)).map(Str::from)
        {
            r.i += 1; // name = sum   with lower, upper and of under it
            return Ok(Under::Sum(word));
        }
        if r.what() == What::End {
            return Ok(Under::Steps);
        }
        let at = r.i;
        let does = (at..r.t.len()).any(|n| {
            r.t[n].is_sign("->") || r.t[n].is_any(&["add", "keep"]) && r.t[n - 1].is(".") && r.t.get(n + 1).is_some_and(|t| t.is("("))
        });
        if !does {
            d.body = Some(r.value()?);
        }
        if does || r.sees(",") {
            // name = a -> 1, b -> 2   or  name = go, stop
            if d.shown {
                return r.fail("a drawing can't do something: give it `click: name -> value` instead");
            }
            r.i = at;
            d.kind = Kind::Action;
            d.body = Some(r.actions()?);
        }
        Ok(Under::Nothing)
    }

    /// lower: k = 1, upper: 10, of: k^2, each in its line under `sum`: (the sum, the other lines)
    fn sum_under(&mut self, word: &str, lines: &Lines, head: &Line) -> Result<(Tree, Lines)> {
        let (mut lower, mut upper, mut of, mut rest) = (None, None, None, vec![]);
        for x in lines {
            let mut r = self.reader(x);
            if !(r.sees_any(&["lower", "upper", "of"]) && r.sees_at(1, ":")) {
                rest.push(x.clone());
                continue;
            }
            let part = x.tokens[0].text.clone();
            r.i += 2;
            let there = match &*part {
                "lower" => lower.is_some(),
                "upper" => upper.is_some(),
                _ => of.is_some(),
            };
            if there {
                return self.fail(x, format!("{part} is written twice"));
            }
            match &*part {
                "lower" => lower = Some(r.first()?),
                "upper" => upper = Some(r.value()?),
                _ => of = Some(r.value()?),
            }
            r.end()?;
            self.alone(x)?;
        }
        let missing = |part: &str, like: &str| self.fail(head, format!("this {word} needs a line `{part}: {like}` under it"));
        let Some((n, low)) = lower else { return missing("lower", "k = 1") };
        let Some(high) = upper else { return missing("upper", "10") };
        let Some(body) = of else { return missing("of", "k^2") };
        Ok((summed(word, &n, &low, &high, &body), rest))
    }

    /// v with the lines `for ...` and `with ...` at the front of these; (it, the other lines)
    fn loops<'a>(&self, mut v: Tree, mut lines: &'a [Rc<Line>]) -> Result<(Tree, &'a [Rc<Line>])> {
        while let [x, rest @ ..] = lines
            && (x.starts("for") || x.starts("with"))
        {
            let mut r = self.reader(x);
            let (is_for, binds) = r.bindings()?;
            r.end()?;
            v = bind(is_for, v, binds);
            lines = rest;
        }
        Ok((v, lines))
    }

    /// a value in a line of its own, with what stands under it: (the value, the lines after it)
    fn value_here<'a>(&mut self, r: &mut Reader, x: &Line, after: &'a [Rc<Line>]) -> Result<(Tree, &'a [Rc<Line>])> {
        if let Some(of) = r.matched()? {
            let v = self.cases(of, &x.under, x, false)?;
            r.end()?;
            return Ok((v, after));
        }
        if r.what_at(1) == What::End
            && let Some(word) = r.peek_at(0).filter(|w| is_sum(w)).map(Str::from)
        {
            let (v, more) = self.sum_under(&word, &x.under, x)?;
            self.none_of(&more)?;
            return self.loops(v, after);
        }
        let v = r.value()?;
        r.end()?;
        self.alone(x)?;
        Ok((v, after))
    }

    /// names for parts, one a line, then the value: (the value, the lines after it)
    fn steps(&mut self, lines: Lines, head: &Line) -> Result<(Tree, Lines)> {
        let (mut binds, mut left): (Binds, &[Rc<Line>]) = (vec![], &lines);
        let mut last = head;
        while let [x, after @ ..] = left {
            last = x;
            if x.is_quote() {
                return self.fail(x, "a quote can't stand between steps: write it above");
            }
            let mut r = self.reader(x);
            if r.sees("return")
                && r.what_at(1) != What::End
                && let Some(say) = other_word("return")
            {
                return r.fail(say);
            }
            if r.what() == What::Name && r.sees_at(1, "=") {
                let n = r.own("a name")?;
                r.need("=")?;
                let v;
                (v, left) = self.value_here(&mut r, x, after)?;
                binds.push((n, v));
                continue;
            }
            if r.what() == What::Name && r.sees_at(1, ":") {
                break;
            }
            let (value, after) = self.value_here(&mut r, x, after)?;
            return Ok((with_names(value, binds), after.to_vec()));
        }
        // the `for` under a sum belongs to the step it stands under
        self.fail(left.last().map_or(last, |x| x), "the last line of the steps must be the value itself, without a name")
    }

    /// the lines under `match x`:  1, 2: value  ...  else: value
    fn cases(&mut self, of: Tree, lines: &[Rc<Line>], head: &Line, act: bool) -> Result<Tree> {
        let (mut out, mut other, mut seen): (Vec<(Vec<Tree>, Tree)>, Option<Tree>, Vec<Tree>) = (vec![], None, vec![]);
        for x in lines {
            if x.is_quote() {
                return self.fail(x, "a quote can't stand inside a match: write it above");
            }
            if other.is_some() {
                return self.fail(x, "nothing comes after the else of a match");
            }
            let mut r = self.reader(x);
            let (last, mut keys) = (r.take("else"), vec![]);
            while !last {
                let key = r.sum()?;
                if seen.contains(&key) {
                    return self.fail(x, format!("{} stands twice in this match", show(&key)));
                }
                seen.push(key.clone());
                keys.push(key);
                if !r.take(",") {
                    break;
                }
            }
            r.need(":")?;
            let v = self.case(r, x, act)?;
            if last {
                other = Some(v);
            } else {
                out.push((keys, v));
            }
        }
        if out.is_empty() { self.fail(head, "a match needs its cases under it, like `1: money`") } else { Ok(Tree::new(Match(of, out, other))) }
    }

    /// what stands behind the : of a case, or under it
    fn case(&mut self, mut r: Reader, x: &Line, act: bool) -> Result<Tree> {
        let bare = r.what() == What::End;
        if act {
            if bare {
                return self.block(x.under.clone(), x);
            }
            let v = r.statement()?;
            r.end()?;
            self.alone(x)?;
            return Ok(v);
        }
        let mut x = x;
        if bare {
            let [only] = &x.under[..] else { return self.fail(x, "one value stands under this") };
            if only.is_quote() {
                return self.fail(x, "one value stands under this");
            }
            x = only;
            r = self.reader(x);
        } else if let Some(inner) = r.matched()? {
            let v = self.cases(inner, &x.under, x, false)?;
            r.end()?;
            return Ok(v);
        }
        let v = r.value()?;
        r.end()?;
        self.alone(x)?;
        Ok(v)
    }

    // ---- actions
    /// the if ... else if ... else at the start of these lines, each branch in its line or under it: (tree, the lines after it)
    fn chosen(&mut self, mut lines: Lines) -> Result<(Tree, Lines)> {
        let (mut cases, mut other): (Vec<(Tree, Tree)>, Option<Tree>) = (vec![], None);
        let mut skip = 0; // the word `else` in front
        loop {
            let x = lines.remove(0);
            let mut r = self.reader(&x);
            r.i = skip;
            self.whose_else(&x)?;
            if r.take("if") {
                let c = r.condition()?;
                if r.take("then") {
                    cases.push((c, r.actions()?));
                    while other.is_none() && r.take("else") {
                        if r.take("if") {
                            let c = r.condition()?;
                            r.need("then")?;
                            cases.push((c, r.actions()?));
                        } else {
                            other = Some(r.actions()?);
                        }
                    }
                    r.end()?;
                    if !x.under.is_empty() {
                        let more = self.block(x.under.clone(), &x)?; // more of the last branch
                        let last = other.as_mut().unwrap_or_else(|| &mut cases.last_mut().expect("a case was just added").1);
                        *last = flat_group(vec![last.clone(), more]);
                    }
                } else {
                    r.end()?;
                    let mut under = x.under.clone();
                    if under.first().is_some_and(|y| y.tokens.first().is_some_and(|t| t.is_word("then"))) {
                        // then and else side by side under the if
                        let (n, inner) = own_else(&under);
                        let goes_on = lines.first().is_some_and(|y| starts_with_else(y));
                        if let Some(inner) = inner.filter(|_| !goes_on) {
                            return self.fail(&under[inner], WHOSE_ELSE);
                        }
                        if n < under.len() && open_ifs(&under[0]) {
                            return self.fail(&under[n], WHOSE_ELSE);
                        }
                        lines.splice(0..0, under.split_off(n));
                    }
                    cases.push((c, self.block(then_on(under), &x)?));
                }
            } else {
                let mut does = if r.what() == What::End { vec![] } else { vec![r.actions()?] };
                r.end()?;
                if !x.under.is_empty() || does.is_empty() {
                    does.push(self.block(x.under.clone(), &x)?);
                }
                other = Some(flat_group(does));
            }
            if other.is_some() || !lines.first().is_some_and(|y| starts_with_else(y)) {
                return Ok((Tree::new(When(cases, other)), lines));
            }
            skip = 1;
        }
    }

    /// `if a then if b then go` and an else in the next row: it stands under the first if and would belong to the second
    fn whose_else(&self, x: &Line) -> Result<()> {
        let (mut depth, mut ifs) = (0, vec![]); // the rows of the ifs that have no else yet
        for t in &x.tokens {
            depth += t.opens();
            if depth != 0 || !t.is_name() {
                continue;
            }
            if t.is("if") {
                ifs.push(t.line);
            } else if t.is("else")
                && let Some(last) = ifs.pop()
                && ifs.last() == Some(&last)
                && last < t.line
            {
                return self.fail(x, WHOSE_ELSE);
            }
        }
        Ok(())
    }

    /// the statements under a line: one stands for itself, several are a group
    fn block(&mut self, mut lines: Lines, head: &Line) -> Result<Tree> {
        if lines.is_empty() {
            return self.fail(head, NEEDS_LINES);
        }
        let mut out = vec![];
        while let Some(x) = lines.first().cloned() {
            if x.is_quote() {
                return self.fail(&x, "a quote can't stand inside an action: write it above");
            }
            let mut r = self.reader(&x);
            if r.sees("if") {
                let y;
                (y, lines) = self.chosen(lines)?;
                out.push(y);
                continue;
            }
            if r.sees("else") {
                return self.fail(&x, "this else has no if");
            }
            lines.remove(0);
            let mut written = None;
            if r.what() == What::Name && r.sees_at(1, "->") && r.sees_at(2, "match") {
                written = Some(r.ident("a name")?);
            }
            if r.what() == What::Name && r.sees_at(1, ".") && r.sees_at(3, "->") && r.sees_at(4, "match") {
                let group = r.ident("a name")?;
                written = Some(format!("{group}.{}", r.t[r.i + 1].text).into());
                r.i += 2;
            }
            if written.is_some() {
                r.need("->")?;
            }
            if let Some(of) = r.matched()? {
                r.end()?;
                let y = self.cases(of, &x.under, &x, written.is_none())?;
                out.push(written.map_or(y.clone(), |n| set(n, y)));
                continue;
            }
            if r.take("with") {
                let mut binds = vec![r.binding(false)?];
                while r.take(",") {
                    binds.push(r.binding(false)?);
                }
                r.end()?;
                out.push(Tree::new(With(self.block(x.under.clone(), &x)?, binds)));
                continue;
            }
            if r.what() == What::Name && r.sees_at(1, "=") {
                lines.insert(0, x);
                out.push(self.named_steps(lines)?);
                break;
            }
            out.push(r.actions()?);
            r.end()?;
            self.alone(&x)?;
        }
        Ok(flat_group(out))
    }

    /// `half = money / 2` in an action: a name for the lines after it
    fn named_steps(&mut self, lines: Lines) -> Result<Tree> {
        let names = lines.iter().take_while(|x| x.tokens.len() > 1 && x.tokens[0].is_name() && x.tokens[1].is("=")).count();
        let mut binds: Binds = vec![];
        for x in &lines[..names] {
            let mut r = self.reader(x);
            let n = r.ident("a name")?;
            r.need("=")?;
            binds.push((n, r.value()?));
            r.end()?;
            self.alone(x)?;
        }
        if names == lines.len() {
            let n = &binds[names - 1].0;
            return self.fail(&lines[names - 1], format!("`{n} = ...` only names a part for the lines after it. To change {n}, write `{n} -> ...`"));
        }
        let body = self.block(lines[names..].to_vec(), &lines[names - 1])?;
        Ok(with_names(body, binds))
    }
}

/// x with names given one after the other, as the `with`s they become
fn with_names(x: Tree, binds: Binds) -> Tree {
    if binds.is_empty() { x } else { runs(&binds).into_iter().rev().fold(x, |x, run| Tree::new(With(x, run))) }
}

fn some_first<T>((a, b): (Tree, T)) -> (Option<Tree>, T) {
    (Some(a), b)
}

fn twice(names: &[Str]) -> Option<Str> {
    names.iter().enumerate().find(|(n, name)| names.iter().enumerate().any(|(m, other)| m != *n && other == *name)).map(|(_, name)| name.clone())
}

/// the whole number after this one, however long it is
pub fn one_more(digits: &str) -> String {
    let mut out: Vec<u8> = digits.trim_start_matches('0').bytes().collect();
    for d in out.iter_mut().rev() {
        if *d < b'9' {
            *d += 1;
            return String::from_utf8_lossy(&out).into_owned();
        }
        *d = b'0';
    }
    format!("1{}", String::from_utf8_lossy(&out))
}

fn params(r: &mut Reader) -> Result<Vec<Str>> {
    let mut out = vec![];
    r.need("(")?;
    while !r.take(")") {
        out.push(r.own("a parameter")?);
        if !r.sees(")") {
            r.need(",")?;
        }
    }
    Ok(out)
}

/// does `name =` or `name(a, b) =` stand here?
fn defines(r: &Reader) -> bool {
    if r.what() != What::Name {
        return false;
    }
    if r.sees_at(1, "=") {
        return true;
    }
    if !r.sees_at(1, "(") {
        return false;
    }
    let mut k = 2;
    while r.what_at(k) == What::Name && r.sees_at(k + 1, ",") {
        k += 2;
    }
    r.what_at(k) == What::Name && r.sees_at(k + 1, ")") && r.sees_at(k + 2, "=")
}

/// a value for a part: also a text or something that happens
fn argument(r: &mut Reader) -> Result<Tree> {
    if r.what() == What::Text {
        return Ok(Tree::new(Text(r.string()?.into())));
    }
    let mut depth = 0;
    for t in &r.t[r.i..] {
        depth += t.opens();
        if depth < 0 || depth == 0 && t.is_sign(",") || t.what == What::End {
            break;
        }
        if t.is_sign("->") {
            return r.one_action();
        }
    }
    r.value()
}

/// `period: 20` of the ticker, in milliseconds; also `20 ms` and `0.5 s`. Desmos calls it minStep
fn period(mut t: Vec<Token>) -> Vec<Token> {
    t[0].text = "minStep".into();
    let end = t.len() - 1;
    if end <= 3 {
        return t;
    }
    let (unit, before) = (t[end - 1].clone(), &t[end - 2]);
    let counted = matches!(before.what, What::Num | What::Name) || before.is_any(&[")", "]"]);
    if !counted || !(unit.is_word("ms") || unit.is_word("s")) {
        return t;
    }
    t.remove(end - 1);
    if unit.is("s") && end == 4 && t[2].what == What::Num {
        if let Num(n) = &*thousand_times(&t[2].text) {
            t[2].text = n.clone();
        }
    } else if unit.is("s") {
        let token = |what, text| Token::new(what, text, unit.line); // pause / 2 s
        t.splice(end - 1..end - 1, [token(What::Sign, ")"), token(What::Sign, "*"), token(What::Num, "1000")]);
        t.insert(2, token(What::Sign, "("));
    }
    t
}

/// `show` and `label` of a declaration: is it seen, is only its text seen? Err: what is wrong with its `show`
pub fn settle(d: &mut Decl) -> std::result::Result<(), &'static str> {
    if d.is(Kind::Folder) {
        return Ok(());
    }
    if std::mem::take(&mut d.later) {
        d.shown = false;
    }
    if let Some(show) = d.fields.shift_remove("show") {
        if matches!(d.kind, Kind::Action | Kind::Every) {
            return Err("something that happens can't be shown: give what is seen `click: name -> value` instead");
        }
        if show.is_yes() {
            d.shown |= d.is(Kind::Define);
        } else if show.is_no() {
            d.fields.insert("hidden".into(), Field::yes(true));
        } else {
            // show: money > 3   only then, as in a `when` (groups.rs)
            if !show.tree().is_some_and(|x| !matches!(**x, Text(_) | Num(_) | List(_) | Group(_))) {
                return Err("show is yes, no or a condition, like `show: money > 3`");
            }
            if d.is(Kind::Draw) && matches!(d.body.as_deref(), Some(Compare(..))) {
                return Err("a curve is shown by yes or no; to show it only sometimes write `y = (if money > 3 then ...)`");
            }
            d.fields.insert("show".into(), show);
            d.shown |= d.is(Kind::Define);
        }
    }
    if d.is(Kind::Define) {
        // a label by itself: the text is seen, the point isn't
        let text = d.fields.contains_key("label") && !d.fields.get("showLabel").is_some_and(Field::is_no);
        if text && !d.shown {
            d.shown = true;
            d.fields.insert("hidden".into(), Field::yes(true));
        } else if !text && d.fields.get("hidden").is_some_and(Field::is_yes) {
            d.shown = false;
            d.fields.shift_remove("hidden");
        }
    }
    Ok(())
}

fn starts_with_else(line: &Line) -> bool {
    line.tokens.first().is_some_and(|t| t.is_word("else"))
}

/// of the lines under `if c`, the first one a `then`: (the place of the else that belongs to c, the place of the first one that
/// stands right under another `if` and could belong to that)
fn own_else(under: &[Rc<Line>]) -> (usize, Option<usize>) {
    let (mut inner, mut last) = (None, false); // last: an `if` is open in this column
    for (n, y) in under.iter().enumerate() {
        let words: Vec<&str> = y.tokens.iter().take(2).filter(|t| t.is_name()).map(|t| &*t.text).collect();
        if words.first() != Some(&"else") {
            last = words.first() == Some(&"if");
        } else if last {
            inner = inner.filter(|&n| n > 0).or(Some(n));
            last = words.get(1) == Some(&"if");
        } else {
            return (n, inner);
        }
    }
    (under.len(), inner)
}

/// `then if b` ...: has the if behind this `then` no else of its own, in its line or under it?
fn open_ifs(line: &Line) -> bool {
    let words = outside(&line.tokens);
    if words.len() < 2 || words[..2] != ["then", "if"] {
        return false;
    }
    if let Some(last) = line.under.iter().rfind(|y| y.starts("else")) {
        // else if ... is no end: one more else could follow
        return last.tokens.len() > 1 && last.tokens[1].is("if") && !outside(&last.tokens).iter().skip(2).any(|w| *w == "else");
    }
    let many = |word: &str| words.iter().filter(|w| **w == word).count();
    many("if") > many("else")
}

/// the lines under `if c`, where the first one may say `then`
fn then_on(mut lines: Lines) -> Lines {
    let Some(first) = lines.first().filter(|x| x.tokens.len() > 1 && x.tokens[0].is_word("then")) else { return lines };
    let mut x = Line::clone(first);
    x.tokens.remove(0);
    let under = if x.tokens[0].is("if") { vec![] } else { std::mem::take(&mut x.under) }; // what stands under it is more of the same branch
    lines[0] = Rc::new(x);
    lines.splice(1..1, under);
    lines
}

/// actions one after another; a group inside a group is the same as its actions (formula.rs, rule 6)
pub fn flat_group(xs: Vec<Tree>) -> Tree {
    let mut out = vec![];
    for x in xs {
        match &*x {
            Group(ys) => out.extend(ys.iter().cloned()),
            _ => out.push(x),
        }
    }
    grouped(out)
}

/// note lines -> text: lines run on; a \n at the end of one breaks the line
pub fn unwrap<S: AsRef<str>>(rows: &[S]) -> String {
    let mut out = String::new();
    for (n, row) in rows.iter().enumerate() {
        let row = row.as_ref();
        let row = row.strip_prefix(' ').unwrap_or(row);
        if n > 0 && rows[n - 1].as_ref().ends_with("\\n") {
            out.truncate(out.len() - 2);
            out.push('\n');
        } else if n > 0 {
            out.push(' ');
        }
        out.push_str(row);
    }
    out
}
