//! The mathematical functions as the browser has them. Desmos calls the browser's own, whose last digits differ from other
//! libraries' and between browsers. In a page they are asked here, too, so both say the same number to the last bit.
//! On the desktop there is no browser: there a last digit may differ.
macro_rules! functions {
    ($($name:ident $js:ident ($($x:ident),+) $here:expr;)+) => {$(
        #[inline]
        pub fn $name($($x: f64),+) -> f64 {
            #[cfg(target_arch = "wasm32")]
            return js_sys::Math::$js($($x),+);
            #[cfg(not(target_arch = "wasm32"))]
            return $here;
        }
    )+};
}

functions! {
    sin sin(x) libm::sin(x);
    cos cos(x) libm::cos(x);
    tan tan(x) libm::tan(x);
    asin asin(x) libm::asin(x);
    acos acos(x) libm::acos(x);
    atan atan(x) libm::atan(x);
    atan2 atan2(y, x) libm::atan2(y, x);
    exp exp(x) libm::exp(x);
    ln log(x) libm::log(x);
    log2 log2(x) libm::log2(x);
    log10 log10(x) x.log10();
    sinh sinh(x) libm::sinh(x);
    cosh cosh(x) libm::cosh(x);
    tanh tanh(x) libm::tanh(x);
    asinh asinh(x) libm::asinh(x);
    acosh acosh(x) libm::acosh(x);
    atanh atanh(x) libm::atanh(x);
    pow pow(x, y) x.powf(y);
    hypot hypot(x, y) libm::hypot(x, y);
}

/// One of these for a whole row. Each call out of WebAssembly costs more than a sine: this way there is one for all of them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Row { Sin, Cos, Exp, Ln }
pub fn row(f: Row, a: &mut [f64]) {
    #[cfg(target_arch = "wasm32")]
    match f { Row::Sin => page::sines(a), Row::Cos => page::cosines(a), Row::Exp => page::powers(a), Row::Ln => page::logarithms(a) }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let f = match f { Row::Sin => sin, Row::Cos => cos, Row::Exp => exp, Row::Ln => ln };
        a.iter_mut().for_each(|x| *x = f(*x));
    }
}
#[cfg(target_arch = "wasm32")]
mod page {
    #[wasm_bindgen::prelude::wasm_bindgen(inline_js = "
export function sines(a) { for (let i = 0; i < a.length; i++) a[i] = Math.sin(a[i]); }
export function cosines(a) { for (let i = 0; i < a.length; i++) a[i] = Math.cos(a[i]); }
export function powers(a) { for (let i = 0; i < a.length; i++) a[i] = Math.exp(a[i]); }
export function logarithms(a) { for (let i = 0; i < a.length; i++) a[i] = Math.log(a[i]); }
")]
    extern "C" {
        pub fn sines(a: &mut [f64]);
        pub fn cosines(a: &mut [f64]);
        pub fn powers(a: &mut [f64]);
        pub fn logarithms(a: &mut [f64]);
    }
}
