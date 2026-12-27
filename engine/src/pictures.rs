//! The pictures of a graph: from the web or written into it, kept in a folder once they are here.
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// red, green, blue (already multiplied by the opacity), opacity
    pub pixels: Vec<u8>,
}

/// all of them, a few at a time; each that can't be had comes with the reason
pub fn all(urls: &[String], folder: &Path) -> Vec<Result<Picture, String>> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let web: ureq::Agent = ureq::Agent::config_builder().tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build()).build().into();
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
        // the address decides the file: a picture that changes on the web needs a new address (or an emptied folder)
        let hash = url.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        let file = folder.join(format!("{hash:016x}"));
        match std::fs::read(&file) {
            Ok(b) => b,
            Err(_) => {
                let mut r = web.get(url).call().map_err(|e| e.to_string())?;
                let mut b = vec![];
                r.body_mut().as_reader().take(100 << 20).read_to_end(&mut b).map_err(|e| e.to_string())?;
                std::fs::create_dir_all(folder).and_then(|_| std::fs::write(&file, &b)).map_err(|e| format!("{}: {e}", file.display()))?;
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
