//! The pictures of a graph: from the web or written into it, kept in a folder once they are here. In a web page the browser fetches, keeps and reads them.
#[cfg(not(target_arch = "wasm32"))]
pub use files::*;
#[cfg(target_arch = "wasm32")]
pub use page::*;

pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// red, green, blue (already multiplied by the opacity), opacity
    pub pixels: Vec<u8>,
}
impl Picture {
    /// `pixels`: the colours not yet multiplied
    fn of(width: u32, height: u32, mut pixels: Vec<u8>) -> Picture {
        for p in pixels.chunks_exact_mut(4) {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
        Picture { width, height, pixels }
    }
    /// halved until no side is longer than `most`: the graphics card takes no larger ones
    pub fn within(mut self, most: u32) -> Picture {
        while self.width.max(self.height) > most.max(1) {
            let (w, h) = (self.width as usize, self.height as usize);
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let mut out = Vec::with_capacity(nw * nh * 4);
            for (y, x) in (0..nh).flat_map(|y| (0..nw).map(move |x| (y, x))) {
                let at = |x: usize, y: usize| (y.min(h - 1) * w + x.min(w - 1)) * 4;
                let four = [at(2 * x, 2 * y), at(2 * x + 1, 2 * y), at(2 * x, 2 * y + 1), at(2 * x + 1, 2 * y + 1)];
                out.extend((0..4).map(|c| ((four.iter().map(|a| self.pixels[a + c] as u32).sum::<u32>() + 2) / 4) as u8));
            }
            self = Picture { width: nw as u32, height: nh as u32, pixels: out };
        }
        self
    }
}

/// An address as Desmos's page takes it: blanks around it don't count, and without a kind or with http: it is https:
fn tidy(url: &str) -> std::borrow::Cow<'_, str> {
    let url = url.trim();
    let starts = |s: &str| url.get(..s.len()).is_some_and(|u| u.eq_ignore_ascii_case(s));
    if starts("//") {
        format!("https:{url}").into()
    } else if starts("http://") && !open_page() {
        format!("https://{}", &url[7..]).into()
    } else {
        url.into()
    }
}
/// a page that came by http: itself, as when somebody tries things out, may load others that way
fn open_page() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web_sys::window().and_then(|w| w.location().protocol().ok()).is_some_and(|p| p == "http:");
    #[cfg(not(target_arch = "wasm32"))]
    false
}
fn from_web(url: &str) -> bool {
    ["https://", "http://"].iter().any(|k| url.get(..k.len()).is_some_and(|u| u.eq_ignore_ascii_case(k)))
}

/// a file as an address with everything in it
fn address(kind: &str, bytes: &[u8]) -> String {
    let letters = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut url = format!("data:{kind};base64,");
    for part in bytes.chunks(3) {
        let v = (0..3).fold(0u32, |v, k| v << 8 | *part.get(k).unwrap_or(&0) as u32);
        (0..4).for_each(|k| url.push(if k <= part.len() { letters[(v >> (18 - 6 * k) & 63) as usize] as char } else { '=' }));
    }
    url
}

#[cfg(not(target_arch = "wasm32"))]
mod files {
    use super::{address, from_web, tidy, Picture};
    use std::io::Read;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    fn web() -> ureq::Agent {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        ureq::Agent::config_builder().tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build()).build().into()
    }

    /// where a picture of the web is kept. The address decides the file: a picture that changes on the web needs a new address (or an emptied folder)
    fn place(url: &str, folder: &Path) -> PathBuf {
        folder.join(format!("{:016x}", url.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))))
    }

    /// whether it has to come from the web first
    pub fn far(url: &str, folder: &Path) -> bool {
        let url = tidy(url);
        from_web(&url) && !place(&url, folder).exists()
    }

    /// all of them, while the program goes on: `each` gets one after the other, on another thread
    pub fn later(urls: Vec<String>, folder: &Path, each: impl Fn(String, Result<Picture, String>) + Send + Sync + 'static) {
        let all = Arc::new((web(), urls, folder.to_path_buf(), AtomicUsize::new(0), each));
        for _ in 0..all.1.len().min(8) {
            let all = all.clone();
            std::thread::spawn(move || {
                let (web, urls, folder, next, each) = &*all;
                while let Some(url) = urls.get(next.fetch_add(1, Ordering::Relaxed)) {
                    each(url.clone(), one(web, url, folder));
                }
            });
        }
    }

    /// all of them, a few at a time; each that can't be had comes with the reason
    pub fn all(urls: &[String], folder: &Path) -> Vec<Result<Picture, String>> {
        let web = web();
        let (next, out) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
        std::thread::scope(|s| {
            for _ in 0..urls.len().min(8) {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(url) = urls.get(i) else { break };
                    let p = one(&web, url, folder);
                    out.lock().unwrap().push((i, p));
                });
            }
        });
        let mut out = out.into_inner().unwrap();
        out.sort_by_key(|p| p.0);
        out.into_iter().map(|p| p.1).collect()
    }

    fn one(web: &ureq::Agent, url: &str, folder: &Path) -> Result<Picture, String> {
        let url = &*tidy(url);
        let bytes = if let Some(data) = url.get(..5).filter(|k| k.eq_ignore_ascii_case("data:")).map(|_| &url[5..]) {
            let (kind, text) = data.split_once(',').ok_or("a data address without data")?;
            let bytes = plain(text);
            if kind.trim_end().to_ascii_lowercase().ends_with(";base64") { base64(&bytes)? } else { bytes }
        } else if from_web(url) {
            let file = place(url, folder);
            match std::fs::read(&file) {
                Ok(b) => b,
                Err(_) => {
                    // a server may fail once
                    let mut r = web.get(url).call().or_else(|_| web.get(url).call()).map_err(|e| e.to_string())?;
                    let mut b = vec![];
                    r.body_mut().as_reader().take(100 << 20).read_to_end(&mut b).map_err(|e| e.to_string())?;
                    // under another name until all of it is there: the program may end at any time
                    let part = file.with_extension(format!("{}", std::process::id()));
                    std::fs::create_dir_all(folder).and_then(|_| std::fs::write(&part, &b)).and_then(|_| std::fs::rename(&part, &file)).map_err(|e| format!("{}: {e}", file.display()))?;
                    b
                }
            }
        } else {
            return Err("neither a web address nor a picture written into the graph".into());
        };
        let i = image::load_from_memory(&bytes).map_err(|e| e.to_string())?.into_rgba8();
        let (width, height) = i.dimensions();
        Ok(Picture::of(width, height, i.into_raw()))
    }

    /// the bytes of an address, those that are written as %2B among them
    fn plain(text: &str) -> Vec<u8> {
        let (t, mut out, mut i) = (text.as_bytes(), Vec::with_capacity(text.len()), 0);
        while i < t.len() {
            let code = (t[i] == b'%').then(|| text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
            out.push(code.unwrap_or(t[i]));
            i += if code.is_some() { 3 } else { 1 };
        }
        out
    }
    fn base64(text: &[u8]) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(text.len() * 3 / 4);
        let (mut held, mut bits) = (0u32, 0);
        for b in text.iter().copied().filter(|b| !b.is_ascii_whitespace() && *b != b'=') {
            let v = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' | b'-' => 62,
                b'/' | b'_' => 63,
                _ => return Err("not base64".into()),
            };
            held = held << 6 | v as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((held >> bits) as u8);
            }
        }
        Ok(out)
    }

    /// a file as an address with the picture in it, and its size
    pub fn written(file: &Path) -> Result<(String, (u32, u32)), String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let kind = image::guess_format(&bytes).map_err(|_| format!("{} is no picture this can read", file.display()))?;
        let i = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
        let url = address(kind.to_mime_type(), &bytes);
        Ok((url, (i.width(), i.height())))
    }
}

#[cfg(target_arch = "wasm32")]
mod page {
    use super::{address, from_web, tidy, Picture};
    use std::path::Path;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Blob, ImageBitmap, OffscreenCanvas, OffscreenCanvasRenderingContext2d as Paper};

    fn text(e: JsValue) -> String {
        e.dyn_ref::<js_sys::Error>().map_or_else(|| format!("{e:?}"), |e| e.message().into())
    }

    thread_local! {
        /// Fetches what this page can't have but the one around it can: gets the address, promises an ImageBitmap or null
        static OTHER: std::cell::RefCell<Option<js_sys::Function>> = const { std::cell::RefCell::new(None) };
    }
    pub fn from(f: Option<js_sys::Function>) {
        OTHER.set(f);
    }

    /// all of them come from the browser, also those that are written into the graph
    pub fn far(url: &str, _: &Path) -> bool {
        let url = tidy(url);
        from_web(&url) || url.get(..5).is_some_and(|k| k.eq_ignore_ascii_case("data:"))
    }
    /// all of them, while the page goes on: `each` gets one after the other
    pub fn later(urls: Vec<String>, _: &Path, each: impl Fn(String, Result<Picture, String>) + 'static) {
        let each = std::rc::Rc::new(each);
        for url in urls {
            let each = each.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let mut p = one(&url).await;
                // a server may fail once: asked again a moment later, as Desmos does
                if p.is_err() && from_web(&tidy(&url)) {
                    crate::web::pause(500).await;
                    p = one(&url).await;
                }
                each(url, p.map_err(text));
            });
        }
    }
    /// those that are none of the web's
    pub fn all(urls: &[String], _: &Path) -> Vec<Result<Picture, String>> {
        urls.iter().map(|_| Err("neither a web address nor a picture written into the graph".into())).collect()
    }
    async fn one(url: &str) -> Result<Picture, JsValue> {
        let url = tidy(url);
        let why = match element(&url).await {
            Ok(p) => return Ok(p),
            Err(e) => e,
        };
        // the server may allow it to Desmos's page alone
        let other = OTHER.with_borrow(|f| f.clone()).filter(|_| from_web(&url));
        let Some(f) = other else { return Err(why) };
        let answer = JsFuture::from(js_sys::Promise::resolve(&f.call1(&JsValue::NULL, &JsValue::from_str(&url))?)).await?;
        let b: ImageBitmap = answer.dyn_into().map_err(|_| why)?;
        let (width, height) = (b.width(), b.height());
        let paper = paper(width, height)?;
        paper.draw_image_with_image_bitmap(&b, 0.0, 0.0)?;
        b.close();
        read(&paper, width, height)
    }
    /// As Desmos has them, in an element of the page: it reads every kind the browser knows, whatever the server calls it
    async fn element(url: &str) -> Result<Picture, JsValue> {
        let e = web_sys::HtmlImageElement::new()?;
        e.set_cross_origin(Some("anonymous"));
        e.set_src(url);
        JsFuture::from(e.decode()).await?;
        let (w, h) = (e.natural_width(), e.natural_height());
        if w == 0 || h == 0 {
            return Err(js_sys::Error::new("a picture without a size").into());
        }
        // lines and areas are sharp at any size in Desmos: they are read larger than they say
        let drawn = url.get(..url.len().min(200)).unwrap_or(url).contains("image/svg") || url.split(['?', '#']).next().is_some_and(|u| u.ends_with(".svg"));
        let by = if drawn { (SHARP / w.max(h) as f64).max(1.0) } else { 1.0 };
        let (width, height) = ((w as f64 * by).round() as u32, (h as f64 * by).round() as u32);
        let paper = paper(width, height)?;
        paper.draw_image_with_html_image_element_and_dw_and_dh(&e, 0.0, 0.0, width as f64, height as f64)?;
        read(&paper, width, height)
    }
    const SHARP: f64 = 1024.0;
    fn read(paper: &Paper, width: u32, height: u32) -> Result<Picture, JsValue> {
        Ok(Picture::of(width, height, paper.get_image_data(0.0, 0.0, width as f64, height as f64)?.data().0))
    }
    /// read beside the page, with the colours as they are written
    async fn bitmap(blob: &Blob) -> Result<ImageBitmap, JsValue> {
        let how = web_sys::ImageBitmapOptions::new();
        how.set_color_space_conversion(web_sys::ColorSpaceConversion::None);
        JsFuture::from(web_sys::window().unwrap().create_image_bitmap_with_blob_and_image_bitmap_options(blob, &how)?).await?.dyn_into()
    }
    fn paper(width: u32, height: u32) -> Result<Paper, JsValue> {
        let how = web_sys::ContextAttributes2d::new();
        how.set_will_read_frequently(true);
        OffscreenCanvas::new(width, height)?.get_context_with_context_options("2d", &how)?.ok_or("no canvas to read a picture with")?.dyn_into().map_err(JsValue::from)
    }

    /// a file as an address with the picture in it, and its size
    pub async fn written(file: &web_sys::File) -> Result<(String, (u32, u32)), String> {
        let b = bitmap(file).await.map_err(|_| format!("{} is no picture this can read", file.name()))?;
        let size = (b.width(), b.height());
        b.close();
        let bytes = JsFuture::from(file.array_buffer()).await.map_err(text)?;
        Ok((address(&file.type_(), &js_sys::Uint8Array::new(&bytes).to_vec()), size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn addresses_as_desmos_takes_them() {
        for (url, want) in [(" https://a.b/c.png\n", "https://a.b/c.png"), ("//a.b/c.png", "https://a.b/c.png"), ("http://a.b/c.png", "https://a.b/c.png"), ("HTTP://a.b/c.png", "https://a.b/c.png"), ("data:,x", "data:,x"), ("", "")] {
            assert_eq!(tidy(url), want);
        }
    }
    /// a picture in the file itself, however it is written: 2 x 1, red and half blue
    #[test]
    fn pictures_in_the_graph() {
        let mut png = vec![];
        image::RgbaImage::from_raw(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 128]).unwrap().write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let url = address("image/png", &png);
        let data = url.split_once(',').unwrap().1;
        let percent: String = png.iter().map(|b| format!("%{b:02X}")).collect();
        let good = [url.clone(), format!(" {url}\n"), format!("data:;base64,{data}"), format!("data:image/jpeg;base64,{data}"), format!("DATA:image/png;charset=utf-8;BASE64,{data}"), format!("data:image/png;base64,{}\n{}", &data[..9], &data[9..]), format!("data:image/png;base64,{}", data.replace('+', "%2B").replace('=', "%3D")), format!("data:image/png,{percent}")];
        let bad = ["", "hello.png", "blob:x", "data:image/png;base64,AAAA", "data:image/png;base64", "data:image/png;base64,"].map(String::from);
        for p in all(&good, Path::new("")) {
            let p = p.unwrap();
            assert_eq!((p.width, p.height, p.pixels), (2, 1, vec![255, 0, 0, 255, 0, 0, 128, 128]));
        }
        assert!(all(&bad, Path::new("")).iter().all(|p| p.is_err()));
    }
    #[test]
    fn large_ones_become_smaller() {
        let p = Picture { width: 10, height: 3, pixels: [0, 0, 0, 255, 100, 100, 100, 255].repeat(15) }.within(4);
        assert_eq!((p.width, p.height, p.pixels.len()), (2, 1, 8));
        assert_eq!(p.pixels[..4], [50, 50, 50, 255]);
    }
}
