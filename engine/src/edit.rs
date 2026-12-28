//! Plain text being typed: notes, titles, labels.
use crate::field::{Key, Mods, Said};
use crate::glyphs::{Face, Glyphs};

#[derive(Clone, Default, Debug)]
pub struct Line {
    pub text: String,
    /// both are places between letters, in bytes; what lies between them is chosen
    pub at: usize,
    pub from: usize,
    /// where the lines began when it was last laid: byte, and how wide each letter's left side is
    lines: Vec<(usize, usize)>,
    size: f32,
    high: f32,
}

/// text in lines so wide, broken at blanks: from which byte to which
pub fn wrap(g: &mut Glyphs, text: &str, size: f32, width: f32) -> Vec<(usize, usize)> {
    let mut lines = vec![];
    let mut base = 0;
    for part in text.split('\n') {
        let (mut from, mut x, mut blank) = (0, 0.0, None);
        for (k, c) in part.char_indices() {
            let w = g.wide(Face::Plain, c, size);
            if c == ' ' {
                blank = Some(k + 1);
            } else if x + w > width && k > from {
                let to = blank.filter(|&b| b > from).unwrap_or(k);
                lines.push((base + from, base + to));
                from = to;
                blank = None;
                x = g.width(Face::Plain, &part[from..k], size);
            }
            x += w;
        }
        lines.push((base + from, base + part.len()));
        base += part.len() + 1;
    }
    lines
}

impl Line {
    pub fn new(text: &str) -> Line {
        Line { text: text.into(), at: text.len(), from: text.len(), ..Default::default() }
    }
    fn chosen(&self) -> (usize, usize) {
        (self.at.min(self.from), self.at.max(self.from))
    }
    fn put(&mut self, new: &str) {
        let (a, b) = self.chosen();
        self.text.replace_range(a..b, new);
        self.at = a + new.len();
        self.from = self.at;
    }
    pub fn copy(&self) -> Option<String> {
        let (a, b) = self.chosen();
        (a < b).then(|| self.text[a..b].to_string())
    }
    pub fn cut(&mut self) -> Option<String> {
        let c = self.copy()?;
        self.put("");
        Some(c)
    }
    pub fn paste(&mut self, text: &str, lines: bool) {
        let text = text.replace("\r\n", "\n");
        self.put(&if lines { text } else { text.replace('\n', " ") });
    }
    pub fn choose_all(&mut self) {
        (self.from, self.at) = (0, self.text.len());
    }
    fn before(&self, at: usize, word: bool) -> usize {
        let all: Vec<(usize, char)> = self.text[..at].char_indices().collect();
        if !word {
            return all.last().map_or(0, |c| c.0);
        }
        let mut k = all.len();
        while k > 0 && all[k - 1].1.is_whitespace() { k -= 1 }
        while k > 0 && !all[k - 1].1.is_whitespace() { k -= 1 }
        all.get(k).map_or(at.min(self.text.len()), |c| c.0)
    }
    fn after(&self, at: usize, word: bool) -> usize {
        let rest = &self.text[at..];
        if !word {
            return at + rest.chars().next().map_or(0, char::len_utf8);
        }
        let begun = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
        at + rest[begun..].find(char::is_whitespace).map_or(rest.len(), |k| begun + k)
    }
    /// which line the cursor is in
    fn row(&self) -> usize {
        self.lines.iter().rposition(|l| l.0 <= self.at).unwrap_or(0)
    }

    pub fn key(&mut self, g: &mut Glyphs, key: Key, m: Mods) -> Said {
        let (a, b) = self.chosen();
        let row = self.row();
        let to = match key {
            Key::Text(t) => {
                self.put(&t);
                return Said::Changed;
            }
            Key::Back | Key::Delete if a < b => {
                self.put("");
                return Said::Changed;
            }
            Key::Back | Key::Delete => {
                if self.text.is_empty() {
                    return Said::Gone;
                }
                self.from = if key == Key::Back { self.before(self.at, m.ctrl) } else { self.after(self.at, m.ctrl) };
                if self.from == self.at {
                    return Said::Nothing;
                }
                self.put("");
                return Said::Changed;
            }
            Key::Enter if m.shift => {
                self.put("\n");
                return Said::Changed;
            }
            Key::Enter => return Said::Enter,
            Key::Tab => return if m.shift { Said::Left } else { Said::Right },
            Key::Escape => return Said::Escape,
            Key::Left if a < b && !m.shift => a,
            Key::Right if a < b && !m.shift => b,
            Key::Left => self.before(self.at, m.ctrl),
            Key::Right => self.after(self.at, m.ctrl),
            Key::Home if m.ctrl => 0,
            Key::End if m.ctrl => self.text.len(),
            Key::Home => self.lines.get(row).map_or(0, |l| l.0),
            Key::End => self.lines.get(row).map_or(self.text.len(), |l| l.1),
            Key::Up | Key::Down => {
                if key == Key::Up && row == 0 {
                    return Said::Up;
                }
                if key == Key::Down && row + 1 >= self.lines.len() {
                    return Said::Down;
                }
                let x = self.lines.get(row).map_or(0.0, |l| g.width(Face::Plain, &self.text[l.0..self.at.min(l.1)], self.size));
                self.place(g, x, if key == Key::Up { row - 1 } else { row + 1 })
            }
        };
        self.at = to;
        if !m.shift {
            self.from = to;
        }
        Said::Nothing
    }
    /// the letter nearest to x in a line
    fn place(&self, g: &mut Glyphs, x: f32, row: usize) -> usize {
        let Some(&(from, to)) = self.lines.get(row) else { return self.text.len() };
        let mut left = 0.0;
        for (k, c) in self.text[from..to].char_indices() {
            let w = g.wide(Face::Plain, c, self.size);
            if x < left + w / 2.0 {
                return from + k;
            }
            left += w;
        }
        to
    }
    /// pressed beside the upper left corner
    pub fn press(&mut self, g: &mut Glyphs, x: f32, y: f32, drag: bool) {
        let row = ((y / self.high.max(1.0)).floor().max(0.0) as usize).min(self.lines.len().saturating_sub(1));
        self.at = self.place(g, x, row);
        if !drag {
            self.from = self.at;
        }
    }
    /// broken into lines for this width; the cursor (x, y, line) and what is chosen (x, y, w), line by line
    #[allow(clippy::type_complexity)]
    pub fn lay(&mut self, g: &mut Glyphs, size: f32, high: f32, width: f32) -> (Vec<(usize, usize)>, [f32; 2], Vec<[f32; 3]>) {
        self.lines = wrap(g, &self.text, size, width);
        (self.size, self.high) = (size, high);
        let row = self.row();
        let mut wide = |a: usize, b: usize| g.width(Face::Plain, &self.text[a..b], size);
        let line = self.lines[row];
        let cursor = [wide(line.0, self.at.clamp(line.0, line.1.max(line.0))), row as f32 * high];
        let (a, b) = (self.at.min(self.from), self.at.max(self.from));
        let mut chosen = vec![];
        for (k, l) in self.lines.iter().enumerate() {
            let (p, q) = (a.max(l.0), b.min(l.1));
            if p < q {
                chosen.push([wide(l.0, p), k as f32 * high, wide(p, q)]);
            }
        }
        (self.lines.clone(), cursor, chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing() {
        let mut g = Glyphs::new();
        let mut l = Line::new("one two");
        let plain = Mods::default();
        let (ctrl, shift) = (Mods { ctrl: true, ..plain }, Mods { shift: true, ..plain });
        l.lay(&mut g, 16.0, 18.0, 1000.0);
        assert_eq!(l.key(&mut g, Key::Back, ctrl), Said::Changed);
        assert_eq!(l.text, "one ");
        l.key(&mut g, Key::Text("ü3".into()), plain);
        l.key(&mut g, Key::Left, plain);
        l.key(&mut g, Key::Left, shift);
        assert_eq!(l.copy().as_deref(), Some("ü"));
        l.paste("a\nb", false);
        assert_eq!((l.text.as_str(), l.at), ("one a b3", 7));
        l.choose_all();
        assert_eq!(l.cut().as_deref(), Some("one a b3"));
        assert_eq!(l.key(&mut g, Key::Back, plain), Said::Gone);
    }
    #[test]
    fn lines() {
        let mut g = Glyphs::new();
        let mut l = Line::new("aaa bbb ccc\nd");
        let wide = g.width(Face::Plain, "aaa bbb ", 16.0);
        let (lines, cursor, _) = l.lay(&mut g, 16.0, 18.0, wide);
        assert_eq!(lines, [(0, 8), (8, 11), (12, 13)]);
        assert_eq!(cursor[1], 36.0);
        assert_eq!(l.key(&mut g, Key::Down, Mods::default()), Said::Down);
        l.key(&mut g, Key::Up, Mods::default());
        assert_eq!(l.at, 9);
        l.key(&mut g, Key::Up, Mods::default());
        assert_eq!((l.at, l.key(&mut g, Key::Up, Mods::default())), (1, Said::Up));
        l.press(&mut g, 500.0, 20.0, false);
        assert_eq!(l.at, 11);
    }
}
