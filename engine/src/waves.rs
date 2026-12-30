//! Sines and cosines of many numbers at once, for pictures: in a page each one would be a call of the browser's. They are rounded as well as the
//! browser's own, so nearly all of them are the same to the last digit (test below).
use std::f64::consts::PI;
use std::sync::OnceLock;

/// The circle has 256 steps. The length of one in three parts: whole multiples of the first two are exact.
const STEP: [f64; 3] = [0.024543692590668797, 1.550146209311487e-11, 8.939357384546612e-20];
const STEPS: f64 = 40.74366543152521;
/// beyond that a number has too many of them
const FAR: f64 = 1.6e6;
/// adding and taking away this rounds to a whole number, and leaves it in the lowest digits
const ROUND: f64 = 6755399441055744.0;
/// the sine at each step of the first quarter: a number, and what is missing to it
#[rustfmt::skip]
const QUARTER: [[u64; 2]; 65] = [
    [0x0000000000000000, 0x0000000000000000], [0x3f992155f7a3667e, 0xbbfb1d63091a0130],
    [0x3fa91f65f10dd814, 0xbc2912bd0d569a90], [0x3fb2d52092ce19f6, 0xbc49a088a8bf6b2c],
    [0x3fb917a6bc29b42c, 0xbc3e2718d26ed688], [0x3fbf564e56a9730e, 0x3c4a2704729ae56d],
    [0x3fc2c8106e8e613a, 0x3c513000a89a11e0], [0x3fc5e214448b3fc6, 0x3c6531ff779ddac6],
    [0x3fc8f8b83c69a60b, 0xbc626d19b9ff8d82], [0x3fcc0b826a7e4f63, 0xbc1af1439e521935],
    [0x3fcf19f97b215f1b, 0xbc642deef11da2c4], [0x3fd111d262b1f677, 0x3c7824c20ab7aa9a],
    [0x3fd294062ed59f06, 0xbc75d28da2c4612d], [0x3fd4135c94176601, 0x3c70c97c4afa2518],
    [0x3fd58f9a75ab1fdd, 0xbc1efdc0d58cf620], [0x3fd7088530fa459f, 0xbc744b19e0864c5d],
    [0x3fd87de2a6aea963, 0xbc672cedd3d5a610], [0x3fd9ef7943a8ed8a, 0x3c66da81290bdbab],
    [0x3fdb5d1009e15cc0, 0x3c65b362cb974183], [0x3fdcc66e9931c45e, 0x3c56850e59c37f8f],
    [0x3fde2b5d3806f63b, 0x3c5e0d891d3c6841], [0x3fdf8ba4dbf89aba, 0xbc32ec1fc1b776b8],
    [0x3fe073879922ffee, 0xbc8a5a014347406c], [0x3fe11eb3541b4b23, 0xbc8ef23b69abe4f1],
    [0x3fe1c73b39ae68c8, 0x3c8b25dd267f6600], [0x3fe26d054cdd12df, 0xbc85da743ef3770c],
    [0x3fe30ff7fce17035, 0xbc6efcc626f74a6f], [0x3fe3affa292050b9, 0x3c7e3e25e3954964],
    [0x3fe44cf325091dd6, 0x3c68076a2cfdc6b3], [0x3fe4e6cabbe3e5e9, 0x3c63c293edceb327],
    [0x3fe57d69348ceca0, 0xbc875720992bfbb2], [0x3fe610b7551d2cdf, 0xbc7251b352ff2a37],
    [0x3fe6a09e667f3bcd, 0xbc8bdd3413b26456], [0x3fe72d0837efff96, 0x3c80d4ef0f1d915c],
    [0x3fe7b5df226aafaf, 0xbc70f537acdf0ad7], [0x3fe83b0e0bff976e, 0xbc76f420f8ea3475],
    [0x3fe8bc806b151741, 0xbc82c5e12ed1336d], [0x3fe93a22499263fb, 0x3c83d419a920df0b],
    [0x3fe9b3e047f38741, 0xbc830ee286712474], [0x3fea29a7a0462782, 0xbc7128bb015df175],
    [0x3fea9b66290ea1a3, 0x3c39f630e8b6dac8], [0x3feb090a58150200, 0xbc8926da300ffcce],
    [0x3feb728345196e3e, 0xbc8bc69f324e6d61], [0x3febd7c0ac6f952a, 0xbc8825a732ac700a],
    [0x3fec38b2f180bdb1, 0xbc76e0b1757c8d07], [0x3fec954b213411f5, 0xbc52fb761e946603],
    [0x3feced7af43cc773, 0xbc5e7b6bb5ab58ae], [0x3fed4134d14dc93a, 0xbc84ef5295d25af2],
    [0x3fed906bcf328d46, 0x3c7457e610231ac2], [0x3feddb13b6ccc23c, 0x3c883c37c6107db3],
    [0x3fee212104f686e5, 0xbc8014c76c126527], [0x3fee6288ec48e112, 0xbc616b56f2847754],
    [0x3fee9f4156c62dda, 0x3c8760b1e2e3f81e], [0x3feed740e7684963, 0x3c7e82c791f59cc2],
    [0x3fef0a7efb9230d7, 0x3c752c7adc6b4989], [0x3fef38f3ac64e589, 0xbc7d7bafb51f72e6],
    [0x3fef6297cff75cb0, 0x3c7562172a361fd3], [0x3fef8764fa714ba9, 0x3c7ab256778ffcb6],
    [0x3fefa7557f08a517, 0xbc87a0a8ca13571f], [0x3fefc26470e19fd3, 0x3c81ec8668ecacee],
    [0x3fefd88da3d12526, 0xbc887df6378811c7], [0x3fefe9cdad01883a, 0x3c6521ecd0c67e35],
    [0x3feff621e3796d7e, 0xbc6c57bc2e24aa15], [0x3feffd886084cd0d, 0xbc81354d4556e4cb],
    [0x3ff0000000000000, 0x0000000000000000],
];
/// how many are worked out side by side
const SIDE: usize = 64;

fn table() -> &'static [[f64; 2]; 256] {
    static ALL: OnceLock<[[f64; 2]; 256]> = OnceLock::new();
    ALL.get_or_init(|| std::array::from_fn(|k| {
        let half = k % 128;
        let v = QUARTER[if half > 64 { 128 - half } else { half }].map(f64::from_bits);
        if k < 128 { v } else { v.map(|x| -x) }
    }))
}

/// `turn`: so many steps are added, 0 for the sine and 64 for the cosine
fn all<const TURN: usize>(xs: &[f64], out: &mut [f64], one: impl Fn(f64) -> f64) {
    let table = table();
    for (xs, out) in xs.chunks(SIDE).zip(out.chunks_mut(SIDE)) {
        let mut a = [0.0; SIDE];
        a[..xs.len()].copy_from_slice(xs);
        // (in whole eights: the processor takes some of them at once)
        let many = xs.len().next_multiple_of(8).min(SIDE);
        let (mut n, mut r, mut rest) = ([0.0; SIDE], [0.0; SIDE], [0.0; SIDE]);
        for k in 0..many {
            let m = a[k] * STEPS + ROUND;
            n[k] = m;
            let m = m - ROUND;
            let first = a[k] - m * STEP[0];
            let second = m * STEP[1];
            let near = first - second;
            // what got lost there, also where the second is the larger one
            let back = near - first;
            r[k] = near;
            rest[k] = (first - (near - back)) - (second + back) - m * STEP[2];
        }
        let (mut s, mut s2, mut c, mut c2) = ([0.0; SIDE], [0.0; SIDE], [0.0; SIDE], [0.0; SIDE]);
        for k in 0..many {
            let at = n[k].to_bits() as usize + TURN;
            [s[k], s2[k]] = table[at % 256];
            [c[k], c2[k]] = table[(at + 64) % 256];
        }
        let mut y = [0.0; SIDE];
        for k in 0..many {
            let z = r[k] * r[k];
            // sin(r) - r and cos(r) - 1: r is at most 1/80
            let sine = r[k] * z * (-1.0 / 6.0 + z * (1.0 / 120.0 - z * (1.0 / 5040.0)));
            let cosine = z * (-0.5 + z * (1.0 / 24.0 - z * (1.0 / 720.0)));
            // c * r as two numbers: the halves of both multiply without loss
            let (p, q) = (c[k] * 134217729.0, r[k] * 134217729.0);
            let (ch, rh) = (p - (p - c[k]), q - (q - r[k]));
            let (cl, rl) = (c[k] - ch, r[k] - rh);
            let product = c[k] * r[k];
            let lost = ((ch * rh - product) + ch * rl + cl * rh) + cl * rl;
            let sum = s[k] + product;
            let back = sum - s[k];
            let lost = lost + ((s[k] - (sum - back)) + (product - back));
            y[k] = sum + (lost + (s2[k] + c2[k] * r[k] + s[k] * cosine + c[k] * (sine + (rest[k] + rest[k] * cosine)) - s[k] * r[k] * rest[k]));
        }
        for (k, o) in out.iter_mut().enumerate() {
            // multiples of a half turn are nothing, as Desmos has them
            let turns = a[k] / PI - if TURN == 0 { 0.0 } else { 0.5 };
            *o = if a[k].abs() < FAR && turns != turns.round() { y[k] } else { one(a[k]) };
        }
    }
}
pub fn sines(xs: &[f64], out: &mut [f64]) {
    all::<0>(xs, out, crate::num::sin)
}
pub fn cosines(xs: &[f64], out: &mut [f64]) {
    all::<64>(xs, out, crate::num::cos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Vec<f64> {
        let mut seed = 5u64;
        (0..400_000).map(|k| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let part = (seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
            match k % 8 {
                0 => part,
                1..=3 => part * 10.0,
                4 | 5 => part * 1000.0,
                6 => part * 1.7e6,
                // close to a multiple of a quarter turn
                _ => (seed % 2000) as f64 * (PI / 2.0) * (1.0 + part * 2f64.powi(-(k % 50))),
            }
        }).chain([0.0, -0.0, PI, PI / 2.0, 3.0 * PI, 1e-300, -1e-20, 1.6e6, 1e22, f64::INFINITY, f64::NAN]).collect()
    }
    /// The last digit may differ where the library's isn't the nearest number either.
    #[test]
    fn waves_are_right() {
        let xs = places();
        let (mut s, mut c) = (vec![0.0; xs.len()], vec![0.0; xs.len()]);
        sines(&xs, &mut s);
        cosines(&xs, &mut c);
        if let Ok(to) = std::env::var("WAVES") {
            let lines: Vec<String> = xs.iter().zip(&s).zip(&c).map(|((x, s), c)| format!("{:016x} {:016x} {:016x}", x.to_bits(), s.to_bits(), c.to_bits())).collect();
            std::fs::write(to, lines.join("\n")).unwrap();
        }
        for (own, one) in [(&s, crate::num::sin as fn(f64) -> f64), (&c, crate::num::cos)] {
            let mut same = 0;
            for (x, y) in xs.iter().zip(own) {
                let z = one(*x);
                same += (y.to_bits() == z.to_bits() || y.is_nan() && z.is_nan()) as usize;
                assert!(y.is_nan() && z.is_nan() || (y - z).abs() <= z.abs() * 2.3e-16, "{x}: {y} and {z}");
            }
            assert!(same * 100 > xs.len() * 80, "{same} of {} are the same", xs.len());
        }
    }
    #[test]
    fn waves_are_fast() {
        let (xs, mut out) = (places(), vec![0.0; 400_011]);
        let t = std::time::Instant::now();
        sines(&xs, &mut out);
        let own = t.elapsed().as_secs_f64() * 1e9 / xs.len() as f64;
        let t = std::time::Instant::now();
        xs.iter().zip(&mut out).for_each(|(x, o)| *o = crate::num::sin(*x));
        println!("a sine: {own:.1} ns, by the library {:.1}", t.elapsed().as_secs_f64() * 1e9 / xs.len() as f64);
    }
}
