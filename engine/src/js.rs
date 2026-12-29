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
