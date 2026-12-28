//! The pictures of a graph: from the web or written into it, kept in a folder once they are here.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// red, green, blue (already multiplied by the opacity), opacity
    pub pixels: Vec<u8>,
}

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
    let mut pixels = i.into_raw();
    for p in pixels.chunks_exact_mut(4) {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
    Ok(Picture { width, height, pixels })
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
    let letters = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut url = format!("data:{};base64,", kind.to_mime_type());
    for part in bytes.chunks(3) {
        let v = (0..3).fold(0u32, |v, k| v << 8 | *part.get(k).unwrap_or(&0) as u32);
        (0..4).for_each(|k| url.push(if k <= part.len() { letters[(v >> (18 - 6 * k) & 63) as usize] as char } else { '=' }));
    }
    Ok((url, (i.width(), i.height())))
}
