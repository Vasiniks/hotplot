//! SHA-1 (what a thing without a name is known by) and base64 (pictures inside a graph).

pub fn sha1_hex(text: &str) -> String {
    let mut data = text.as_bytes().to_vec();
    let bits = data.len() as u64 * 8;
    data.push(0x80);
    data.resize((data.len() + 8).next_multiple_of(64), 0);
    let end = data.len();
    data[end - 8..].copy_from_slice(&bits.to_be_bytes());
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    for block in data.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (n, four) in block.chunks_exact(4).enumerate() {
            w[n] = u32::from_be_bytes([four[0], four[1], four[2], four[3]]);
        }
        for n in 16..80 {
            w[n] = (w[n - 3] ^ w[n - 8] ^ w[n - 14] ^ w[n - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (n, word) in w.iter().enumerate() {
            let (f, k) = match n / 20 {
                0 => (b & c | !b & d, 0x5a827999),
                1 => (b ^ c ^ d, 0x6ed9eba1),
                2 => (b & c | b & d | c & d, 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6u32),
            };
            let next = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*word);
            (a, b, c, d, e) = (next, a, b.rotate_left(30), c, d);
        }
        for (old, new) in h.iter_mut().zip([a, b, c, d, e]) {
            *old = old.wrapping_add(new);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for three in data.chunks(3) {
        let n = three.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for k in 0..4 {
            out.push(if k <= three.len() { char::from(LETTERS[(n >> (18 - 6 * k)) as usize & 63]) } else { '=' });
        }
    }
    out
}

/// None: not base64 as `base64` writes it
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for four in text.as_bytes().chunks(4) {
        let given = four.iter().position(|&b| b == b'=').unwrap_or(four.len());
        let mut n = 0;
        for &b in &four[..given] {
            n = n << 6 | LETTERS.iter().position(|&l| l == b)? as u32;
        }
        n <<= 6 * (4 - given);
        out.extend_from_slice(&n.to_be_bytes()[1..given.max(1)]);
    }
    (base64(&out) == text).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_of_every_length() {
        assert_eq!(sha1_hex(""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(sha1_hex("abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        for (n, want) in [(55, "c1c8bbdc"), (56, "c2db330f"), (63, "03f09f5b"), (64, "0098ba82"), (65, "11655326"), (119, "ee971065"), (120, "f34c1488")] {
            assert_eq!(&sha1_hex(&"a".repeat(n))[..8], want, "{n}");
        }
    }

    #[test]
    fn base64_both_ways() {
        for (plain, coded) in [("", ""), ("a", "YQ=="), ("ab", "YWI="), ("abc", "YWJj"), ("abcd", "YWJjZA==")] {
            assert_eq!(base64(plain.as_bytes()), coded);
            assert_eq!(from_base64(coded).as_deref(), Some(plain.as_bytes()));
        }
        assert_eq!(from_base64("YQ="), None);
        assert_eq!(from_base64("Y!=="), None);
    }
}
