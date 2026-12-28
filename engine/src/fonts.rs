//! Where letters come from: files of the system. A web page can't read those; there the browser draws them and `traced.rs` finds their outlines.
use ab_glyph::FontVec;

#[cfg(not(target_arch = "wasm32"))]
pub type AnyFont = FontVec;
#[cfg(target_arch = "wasm32")]
pub type AnyFont = ab_glyph::FontArc;

/// one font: its files on different systems, and how a page asks for it (behind it those of `SPARE`, or signs would come as coloured pictures)
pub struct Source {
    pub files: &'static [&'static str],
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub css: &'static str,
}
/// Desmos writes in Arial; the others are as wide
pub const ARIAL: Source = Source {
    css: "SIZE Arial, 'Liberation Sans', Helvetica, 'Times New Roman', 'Cambria Math', 'Segoe UI Symbol', sans-serif",
    files: &[
        "C:/Windows/Fonts/arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "/usr/share/fonts/truetype/msttcorefonts/Arial.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ],
};
pub const BOLD: Source = Source {
    css: "bold SIZE Arial, 'Liberation Sans', Helvetica, 'Times New Roman', 'Cambria Math', 'Segoe UI Symbol', sans-serif",
    files: &["C:/Windows/Fonts/arialbd.ttf", "/System/Library/Fonts/Supplemental/Arial Bold.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"],
};
pub const LEANING: Source = Source {
    css: "italic SIZE Arial, 'Liberation Sans', Helvetica, 'Times New Roman', 'Cambria Math', 'Segoe UI Symbol', sans-serif",
    files: &["C:/Windows/Fonts/ariali.ttf", "/System/Library/Fonts/Supplemental/Arial Italic.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Italic.ttf"],
};
pub const TIMES: Source = Source {
    css: "SIZE 'Times New Roman', 'Liberation Serif', Times, Arial, 'Cambria Math', 'Segoe UI Symbol', serif",
    files: &["C:/Windows/Fonts/times.ttf", "/System/Library/Fonts/Supplemental/Times New Roman.ttf", "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf"],
};
pub const SLANTED: Source = Source {
    css: "italic SIZE 'Times New Roman', 'Liberation Serif', Times, Arial, 'Cambria Math', 'Segoe UI Symbol', serif",
    files: &[
        "C:/Windows/Fonts/timesi.ttf",
        "/System/Library/Fonts/Supplemental/Times New Roman Italic.ttf",
        "/Library/Fonts/Times New Roman Italic.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSerif-Italic.ttf",
        "/usr/share/fonts/liberation-serif/LiberationSerif-Italic.ttf",
    ],
};
/// for signs the others don't have
#[cfg(not(target_arch = "wasm32"))]
pub const SPARE: &[&str] = &["C:/Windows/Fonts/cambria.ttc", "C:/Windows/Fonts/seguisym.ttf", "C:/Windows/Fonts/seguiemj.ttf", "C:/Windows/Fonts/segoeui.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/System/Library/Fonts/Apple Symbols.ttf"];
/// a browser looks through all it has by itself
#[cfg(target_arch = "wasm32")]
pub const SPARE: &[&str] = &[];

impl Source {
    pub fn font(&self) -> Option<AnyFont> {
        #[cfg(not(target_arch = "wasm32"))]
        return self.files.iter().find_map(|f| file(f));
        #[cfg(target_arch = "wasm32")]
        return Some(AnyFont::new(crate::traced::Traced::new(self.css)));
    }
}
pub fn file(f: &str) -> Option<AnyFont> {
    // (in the first of the spare files the second font is the one for formulas)
    FontVec::try_from_vec_and_index(std::fs::read(f).ok()?, f.ends_with(".ttc") as u32).ok().map(AnyFont::from)
}
pub fn stored(data: &'static [u8]) -> Option<AnyFont> {
    FontVec::try_from_vec(data.to_vec()).ok().map(AnyFont::from)
}
