//! `film`: a film into a file. GIF and PNG are written here, everything else by an ffmpeg that is installed; it gets the pictures one after the other, none is kept.
use crate::film::Film;
use crate::gpu::Gpu;
use crate::graph::Graph;
use crate::scene::{Scene, Sheet};
use crate::stage::Pictures;
use image::codecs::gif::{GifEncoder, Repeat};
use serde_json::{json, Value as Json};
use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};

pub struct Options<'a> {
    pub folder: &'a Path,
    pub size: (u32, u32),
    /// pixels of the film for one of the graph
    pub scale: f64,
    pub fps: f64,
    pub range: Option<[f64; 4]>,
    pub what: What,
}
pub enum What {
    Ticks(usize),
    Slider { name: String, from: f64, to: f64, by: f64 },
    Action(String, usize),
}

/// the values of a slider from one end to the other, the last one too if a step ends there
pub fn values(from: f64, to: f64, by: f64) -> Result<Vec<f64>, String> {
    let count = ((to - from) / by).abs();
    if by == 0.0 || !count.is_finite() || count > 1e6 {
        return Err(format!("from {from} to {to} in steps of {by} is no way to go"));
    }
    // (3 steps of 0.1 are a little more than 0.3)
    let count = (count + 1e-9).floor() as usize;
    Ok((0..=count).map(|k| { let v = from + (to - from).signum() * by.abs() * k as f64; format!("{v:.12}").parse().unwrap_or(v) }).collect())
}

pub fn film(g: &Graph, state: &Json, file: &str, o: Options) -> Result<(), String> {
    if !(o.fps > 0.0 && o.fps <= 1000.0) {
        return Err("--fps is a number of pictures a second".into());
    }
    let mut film = Film::new(state, g, o.size, o.scale, o.range)?;
    // the first picture is the graph as it is, or the slider at its beginning
    let steps: Vec<Json> = match &o.what {
        What::Ticks(n) if g.ticker.is_none() && !film.desk.moves() && *n > 1 => return Err("nothing runs in this graph: it has neither a ticker nor a slider that plays".into()),
        What::Ticks(n) => (0..*n).map(|k| if k == 0 { json!({}) } else { json!({ "tick": 1000.0 / o.fps }) }).collect(),
        What::Slider { name, from, to, by } => {
            let name = crate::film::slider(&mut film.g, name).ok_or(format!("the graph has no slider {name}"))?;
            values(*from, *to, *by)?.into_iter().map(|v| json!({ "set": { &name: format!("{v}") } })).collect()
        }
        What::Action(name, n) => (0..*n).map(|k| if k == 0 { json!({}) } else { json!({ "act": name }) }).collect(),
    };
    if steps.is_empty() {
        return Err("a film has one picture or more".into());
    }
    let (w, h) = o.size;
    let mut to = Out::open(file, w, h, o.fps, steps.len())?;
    let (mut gpu, _) = pollster::block_on(Gpu::new(&wgpu::Instance::default(), None))?;
    let most = gpu.device.limits().max_texture_dimension_2d;
    if w > most || h > most {
        return Err(format!("this graphics card draws pictures of up to {most} x {most} pixels"));
    }
    let p = Pictures::new(o.folder.into(), None).of(&film.g, &mut gpu, None);
    let mut scene = Scene::new(&film.g, p, o.scale);
    let (mut sheet, mut told) = (Sheet::default(), None);
    for (k, s) in steps.iter().enumerate() {
        let said = film.step(s)?;
        if said.is_some() && said != told {
            eprintln!("picture {}: the action is in error: {}", k + 1, said.as_deref().unwrap_or(""));
            told = said;
        }
        scene.draw(&mut film.g, &mut sheet);
        to.add(k, gpu.picture_of(&mut sheet, None, w, h))?;
        eprint!("\r{} of {}", k + 1, steps.len());
    }
    eprintln!();
    to.close()?;
    println!("{file}: {} pictures, {w} x {h}, {:.2} s", steps.len(), steps.len() as f64 / o.fps);
    Ok(())
}

/// where the pictures go
enum Out {
    /// one file, or one for each: name-0001.png
    Png { file: String, many: usize, size: (u32, u32) },
    Gif { file: String, to: GifEncoder<std::io::BufWriter<std::fs::File>>, fps: f64, size: (u32, u32) },
    Ffmpeg { file: String, run: Child },
}
impl Out {
    fn open(file: &str, w: u32, h: u32, fps: f64, many: usize) -> Result<Out, String> {
        let kind = Path::new(file).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let codec: &[&str] = match kind.as_str() {
            "png" => return Ok(Out::Png { file: file.into(), many, size: (w, h) }),
            "gif" => {
                if fps > 50.0 {
                    return Err("a GIF has at most 50 pictures a second: say --fps 50 or less".into());
                }
                let f = std::fs::File::create(file).map_err(|e| format!("{file}: {e}"))?;
                let mut to = GifEncoder::new_with_speed(std::io::BufWriter::new(f), 10);
                to.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
                return Ok(Out::Gif { file: file.into(), to, fps, size: (w, h) });
            }
            "mp4" | "mov" | "mkv" => &["-c:v", "libx264", "-crf", "18", "-movflags", "+faststart"],
            "webm" => &["-c:v", "libvpx-vp9", "-crf", "24", "-b:v", "0", "-row-mt", "1"],
            _ => return Err(format!("{file}: a film is written as .mp4, .mov, .mkv, .webm, .gif or .png")),
        };
        if w % 2 == 1 || h % 2 == 1 {
            return Err(format!("the sides of a video are even numbers, not {w}x{h}"));
        }
        let mut c = Command::new("ffmpeg");
        c.args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-"]);
        // the colours as screens expect them of a video
        c.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"]);
        // (a name that begins with - would be an option)
        c.args(codec).arg(Path::new(".").join(file)).stdin(Stdio::piped()).stdout(Stdio::null());
        let run = c.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => format!("a .{kind} is written by ffmpeg, and there is none on the PATH. Install it (https://ffmpeg.org), or write a .gif or .png: those need nothing else"),
            _ => format!("ffmpeg didn't start: {e}"),
        })?;
        Ok(Out::Ffmpeg { file: file.into(), run })
    }
    fn add(&mut self, k: usize, pixels: Vec<u8>) -> Result<(), String> {
        match self {
            Out::Png { file, many, size } => {
                let name = if *many == 1 { file.clone() } else { format!("{}-{:0wide$}.png", &file[..file.len() - 4], k + 1, wide = many.to_string().len().max(4)) };
                image::save_buffer(&name, &pixels, size.0, size.1, image::ColorType::Rgba8).map_err(|e| format!("{name}: {e}"))
            }
            Out::Gif { file, to, fps, size } => {
                let i = image::RgbaImage::from_raw(size.0, size.1, pixels).ok_or("a picture of another size")?;
                // hundredths of a second, so that all of them together are as long as they should be
                let at = |k: usize| (k as f64 * 100.0 / *fps).round() as u32;
                let delay = image::Delay::from_numer_denom_ms((at(k + 1) - at(k)) * 10, 1);
                to.encode_frame(image::Frame::from_parts(i, 0, 0, delay)).map_err(|e| format!("{file}: {e}"))
            }
            Out::Ffmpeg { run, .. } => {
                // it ended early: what it said stands above, `close` says the rest
                let _ = run.stdin.as_mut().ok_or("ffmpeg listens no more")?.write_all(&pixels);
                match run.try_wait() {
                    Ok(Some(s)) if !s.success() => Err(format!("ffmpeg has stopped ({s})")),
                    _ => Ok(()),
                }
            }
        }
    }
    fn close(self) -> Result<(), String> {
        if let Out::Ffmpeg { file, mut run } = self {
            drop(run.stdin.take());
            let s = run.wait().map_err(|e| e.to_string())?;
            if !s.success() {
                return Err(format!("{file}: ffmpeg couldn't write it ({s})"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_way_in_steps() {
        assert_eq!(super::values(0.0, 0.3, 0.1).unwrap(), [0.0, 0.1, 0.2, 0.3]);
        assert_eq!(super::values(2.0, -1.0, 1.0).unwrap(), [2.0, 1.0, 0.0, -1.0]);
        assert_eq!(super::values(0.0, 1.0, 0.4).unwrap(), [0.0, 0.4, 0.8]);
        assert!(super::values(0.0, 1.0, 0.0).is_err());
    }
}
