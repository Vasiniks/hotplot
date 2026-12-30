//! Random numbers as Desmos draws them: a number comes from a text that says which graph, which place in it, which round of a loop, and which
//! of several draws. The same text always gives the same number.

use std::fmt::Write;

/// RFC 1321
pub fn md5(text: &[u8]) -> [u8; 16] {
    const TURNS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    static SINES: std::sync::OnceLock<[u32; 64]> = std::sync::OnceLock::new();
    let sines = SINES.get_or_init(|| std::array::from_fn(|i| (((i + 1) as f64).sin().abs() * 4294967296.0) as u32));
    let mut state = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476];
    let mut block = |b: &[u8]| {
        let word: [u32; 16] = std::array::from_fn(|i| u32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]));
        let [mut a, mut b, mut c, mut d] = state;
        for i in 0..64 {
            let (mix, at) = match i / 16 {
                0 => (b & c | !b & d, i),
                1 => (b & d | c & !d, (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), 7 * i % 16),
            };
            let sum = a.wrapping_add(mix).wrapping_add(word[at]).wrapping_add(sines[i]);
            (a, d, c, b) = (d, c, b, b.wrapping_add(sum.rotate_left(TURNS[i / 16][i % 4])));
        }
        for (s, x) in state.iter_mut().zip([a, b, c, d]) {
            *s = s.wrapping_add(x);
        }
    };
    let whole = text.chunks_exact(64);
    let rest = whole.remainder();
    whole.for_each(&mut block);
    let mut end = [0u8; 128];
    end[..rest.len()].copy_from_slice(rest);
    end[rest.len()] = 0x80;
    let size = if rest.len() < 56 { 64 } else { 128 };
    end[size - 8..size].copy_from_slice(&(text.len() as u64 * 8).to_le_bytes());
    end[..size].chunks_exact(64).for_each(&mut block);
    let mut out = [0; 16];
    for (o, s) in out.chunks_exact_mut(4).zip(state) {
        o.copy_from_slice(&s.to_le_bytes());
    }
    out
}

/// a number from 0 up to 1 for a text
pub fn draw(text: &str) -> f64 {
    let h = md5(text.as_bytes());
    let word = |k: usize| u32::from_be_bytes([h[k], h[k + 1], h[k + 2], h[k + 3]]);
    ((word(0) & 0x1FFFFF) as f64 * 4294967296.0 + word(4) as f64) / 9007199254740992.0
}

/// a number as JavaScript writes it
pub fn written(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if x.is_nan() || (1e-6..1e21).contains(&x.abs()) {
        return format!("{x}");
    }
    let s = format!("{x:e}");
    if s.contains("e-") { s } else { s.replace('e', "e+") }
}

/// what stands behind the item in the text for one of its parts
pub fn part(name: &str, item: &str) -> String {
    let tag = match name {
        "colorLatex" => "ac",
        "lineWidth" => "lw",
        "lineOpacity" => "lo",
        "center" => "ic",
        "angle" => "ia",
        "width" => "iw",
        "height" => "ih",
        "opacity" => "io",
        "fillOpacity" => "fo",
        "pointOpacity" => "po",
        "pointSize" => "ps",
        "labelSize" => "ls",
        "labelAngle" => "la",
        "from" | "least" => "lm",
        "to" | "most" => "lM",
        "chance" => "pv",
        "offset" => "vo",
        "breadth" => "vb",
        "level" => "co",
        "against" => "hy",
        _ => return String::new(),
    };
    format!("::{tag}{item}")
}

/// a parameter of a function, as it is part of the text
pub fn value(v: &crate::value::Val, ty: crate::value::Ty) -> String {
    fn all(j: &serde_json::Value) -> String {
        match j {
            serde_json::Value::Array(l) => format!("[{}]", l.iter().map(all).collect::<Vec<_>>().join(",")),
            serde_json::Value::Number(n) => written(n.as_f64().unwrap_or(f64::NAN)),
            serde_json::Value::String(s) if s == "nan" => "NaN".into(),
            serde_json::Value::String(s) => if s == "inf" { "Infinity".into() } else { "-Infinity".into() },
            j => j.to_string(),
        }
    }
    match v {
        crate::value::Val::Num(n) => written(n.v()),
        v => format!("t{}:{}", crate::print::code_of(ty), all(&crate::print::to_json(v))),
    }
}

/// the text of one draw, and what is drawn with it
pub struct Dice {
    text: String,
}
impl Dice {
    pub fn new(text: String) -> Dice {
        Dice { text }
    }
    /// one more thing that the numbers hang on
    pub fn mix(&mut self, tag: &str, value: impl std::fmt::Display) {
        let _ = write!(self.text, "::{tag}{value}");
    }
    /// the k-th of a list of draws
    pub fn of(&mut self, k: usize) -> Dice {
        Dice { text: format!("{}::lc{k}", self.text) }
    }
    pub fn number(&self) -> f64 {
        draw(&self.text)
    }
    /// ... of several that are needed for one
    pub fn part(&mut self, k: usize) -> f64 {
        let own = self.text.len();
        self.mix("sc", k);
        let y = draw(&self.text);
        self.text.truncate(own);
        y
    }
    /// a place in a unit circle, not its middle: x, x²+y², and how many draws that took
    fn circle(&mut self, edge: bool) -> (f64, f64, usize) {
        let mut k = 0;
        loop {
            let [x, y] = [k, k + 1].map(|k| 2.0 * self.part(k) - 1.0);
            let s = x * x + y * y;
            k += 2;
            if s != 0.0 && (s < 1.0 || edge && s == 1.0) {
                return (x, s, k);
            }
        }
    }
    /// of a normal distribution around 0 with a width of 1
    pub fn normal(&mut self) -> f64 {
        let (x, s, _) = self.circle(false);
        x * (-2.0 * s.ln() / s).sqrt()
    }
    /// of a t-distribution
    pub fn student(&mut self, free: f64) -> f64 {
        if free.is_nan() || free <= 0.0 {
            return f64::NAN;
        }
        let (x, s, k) = self.circle(true);
        let far = (x * x / s * free * (s.powf(-2.0 / free) - 1.0)).sqrt();
        if self.part(k) < 0.5 { -far } else { far }
    }
    /// the places of a list in another order
    pub fn order(&mut self, n: usize) -> Vec<usize> {
        let mut all: Vec<usize> = (0..n).collect();
        for r in (1..n).rev() {
            all.swap(r, (self.part(r) * (r + 1) as f64) as usize);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md5_of_the_rfc() {
        let hex = |s: &str| md5(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>();
        for (s, want) in [
            ("", "d41d8cd98f00b204e9800998ecf8427e"),
            ("a", "0cc175b9c0f1b6a831c399e269772661"),
            ("abc", "900150983cd24fb0d6963f7d28e17f72"),
            ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
            ("abcdefghijklmnopqrstuvwxyz", "c3fcd3d76192e4007dfb496cca67e13b"),
            ("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789", "d174ab98d277d9f5a5611c2c9f419d9f"),
            ("12345678901234567890123456789012345678901234567890123456789012345678901234567890", "57edf4a22be3c955ac49da2e2107b67a"),
        ] {
            assert_eq!(hex(s), want, "{s}");
        }
    }

    /// recorded from the real Desmos (tests/edges.json), every digit
    #[test]
    fn numbers_as_in_desmos() {
        let dice = |item: u32, seed: &str| {
            let mut d = Dice::new(format!("0123456789abcdef0123456789abcdef::id{item}::vc0"));
            if !seed.is_empty() {
                d.mix("us", seed);
            }
            d
        };
        let many = |mut d: Dice, n: usize| (0..n).map(|k| d.of(k).number()).collect::<Vec<_>>();
        assert_eq!(many(dice(0, ""), 5), [0.5096711552537883, 0.3525347854703784, 0.07385385324965843, 0.15099650106596862, 0.9059238884403056]);
        assert_eq!(many(dice(4, "5"), 3), [0.36122122739793816, 0.38990495898164124, 0.11773210999294137]);
        assert_eq!(many(dice(7, ""), 2), [0.7185979202310093, 0.16749319671625185]);
        assert_eq!(dice(12, "").number(), 0.03403159403957179);
        let mut d = dice(12, "1");
        assert_eq!([0, 1, 2].map(|k| d.of(k).normal()), [-0.7537872444077863, 1.2143563895413552, 0.4156422044828438]);
        assert_eq!(dice(2, "").order(5), [0, 3, 1, 2, 4]);
        assert_eq!(dice(1, "5").order(3), [2, 1, 0]);
    }

    #[test]
    fn numbers_as_javascript_writes_them() {
        for (x, want) in [(0.1 + 0.2, "0.30000000000000004"), (-0.0, "0"), (1e21, "1e+21"), (1.5e-7, "1.5e-7"), (123456789012345680000.0, "123456789012345680000"), (1e-6, "0.000001"), (f64::NAN, "NaN"), (f64::NEG_INFINITY, "-Infinity")] {
            assert_eq!(written(x), want);
        }
    }
}
