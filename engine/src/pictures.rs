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
    use super::{address, Picture};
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
        url.starts_with("http") && !place(url, folder).exists()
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
        let bytes = if let Some(data) = url.strip_prefix("data:") {
            let (kind, text) = data.split_once(',').ok_or("a data address without data")?;
            if !kind.ends_with(";base64") {
                return Err(format!("a picture written as {kind} can't be read"));
            }
            base64(text)?
        } else if url.starts_with("https://") || url.starts_with("http://") {
            let file = place(url, folder);
            match std::fs::read(&file) {
                Ok(b) => b,
                Err(_) => {
                    let mut r = web.get(url).call().map_err(|e| e.to_string())?;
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

    fn base64(text: &str) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(text.len() * 3 / 4);
        let (mut held, mut bits) = (0u32, 0);
        for b in text.bytes().filter(|b| !b.is_ascii_whitespace() && *b != b'=') {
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
    use super::{address, Picture};
    use std::path::Path;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Blob, ImageBitmap, OffscreenCanvas, OffscreenCanvasRenderingContext2d as Paper};

    fn text(e: JsValue) -> String {
        e.dyn_ref::<js_sys::Error>().map_or_else(|| format!("{e:?}"), |e| e.message().into())
    }

    /// all of them come from the browser, also those that are written into the graph
    pub fn far(url: &str, _: &Path) -> bool {
        ["http://", "https://", "data:"].iter().any(|k| url.starts_with(k))
    }
    /// all of them, while the page goes on: `each` gets one after the other
    pub fn later(urls: Vec<String>, _: &Path, each: impl Fn(String, Result<Picture, String>) + 'static) {
        let each = std::rc::Rc::new(each);
        for url in urls {
            let each = each.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let mut p = one(&url).await;
                // a server may fail once: asked again a moment later, as Desmos does
                if p.is_err() && url.starts_with("http") {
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
        let answer: web_sys::Response = JsFuture::from(web_sys::window().unwrap().fetch_with_str(url)).await?.dyn_into()?;
        if !answer.ok() {
            return Err(js_sys::Error::new(&format!("the server answered {}", answer.status())).into());
        }
        let blob: Blob = JsFuture::from(answer.blob()?).await?.dyn_into()?;
        let b = bitmap(&blob).await?;
        let (width, height) = (b.width(), b.height());
        let paper = paper(width, height)?;
        paper.draw_image_with_image_bitmap(&b, 0.0, 0.0)?;
        b.close();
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
