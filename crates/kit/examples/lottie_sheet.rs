//! Contact sheet of Lottie animations, for reviewing them without running an app.
//!
//! Each animation gets two rows (light and dark theme, neutral base with the sky accent)
//! of evenly spaced frames, drawn at twice their size over the card color.
//!
//! ```sh
//! cargo run -p kit --example lottie_sheet -- sheet.png a.json b.json
//! ```

use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

use kit::{BaseColor, LottieAsset, ThemeColor, ThemeConfig, Tokens};

const FRAMES_PER_ROW: usize = 8;
const SCALE: f32 = 2.0;
const GAP: usize = 16;

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

impl Canvas {
    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, color: [u8; 4]) {
        for row in y..(y + h).min(self.height) {
            for col in x..(x + w).min(self.width) {
                self.pixels[row * self.width + col] = color;
            }
        }
    }

    /// Draws a premultiplied image over the canvas.
    fn blend(&mut self, x: usize, y: usize, image: &egui::ColorImage) {
        let [w, h] = image.size;
        for row in 0..h {
            for col in 0..w {
                let (cx, cy) = (x + col, y + row);
                if cx >= self.width || cy >= self.height {
                    continue;
                }
                let src = image.pixels[row * w + col].to_array();
                let dst = &mut self.pixels[cy * self.width + cx];
                let inverse = 255 - u16::from(src[3]);
                for channel in 0..3 {
                    let below = u16::from(dst[channel]) * inverse / 255;
                    dst[channel] = (u16::from(src[channel]) + below).min(255) as u8;
                }
                dst[3] = 255;
            }
        }
    }
}

fn rgba(color: egui::Color32) -> [u8; 4] {
    color.to_srgba_unmultiplied()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let output = PathBuf::from(
        args.next()
            .expect("usage: lottie_sheet <out.png> <file.json>..."),
    );
    let assets: Vec<(String, LottieAsset)> = args
        .map(|path| {
            let json = std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}"));
            let asset =
                LottieAsset::from_slice(&json).unwrap_or_else(|err| panic!("{path}: {err:?}"));
            (path, asset)
        })
        .collect();
    assert!(!assets.is_empty(), "no animations given");

    let config = ThemeConfig {
        base: BaseColor::Neutral,
        color: ThemeColor::Sky,
        radius: 10.0,
    };
    let themes = [
        Tokens::resolve(&config, false),
        Tokens::resolve(&config, true),
    ];

    let cell = |asset: &LottieAsset| {
        let size = asset.size() * SCALE;
        (size.x.round() as usize, size.y.round() as usize)
    };
    let width = assets
        .iter()
        .map(|(_, a)| GAP + FRAMES_PER_ROW * (cell(a).0 + GAP))
        .max()
        .unwrap_or(0);
    let height: usize = assets
        .iter()
        .map(|(_, a)| themes.len() * (cell(a).1 + GAP))
        .sum::<usize>()
        + GAP;
    let mut canvas = Canvas {
        width,
        height,
        pixels: vec![[128, 128, 128, 255]; width * height],
    };

    let mut y = GAP;
    for (path, asset) in &assets {
        let (cell_w, cell_h) = cell(asset);
        let frames = asset.frames();
        for tokens in &themes {
            canvas.fill(0, y - GAP / 2, width, cell_h + GAP, rgba(tokens.background));
            for index in 0..FRAMES_PER_ROW {
                let frame = frames.start
                    + ((frames.end - frames.start) * index as f64 / FRAMES_PER_ROW as f64).floor();
                let x = GAP + index * (cell_w + GAP);
                canvas.fill(x, y, cell_w, cell_h, rgba(tokens.card));
                let image = asset.render_frame(frame, [cell_w as u16, cell_h as u16], tokens);
                canvas.blend(x, y, &image);
            }
            y += cell_h + GAP;
        }
        println!("{path}: frames {:?}", frames);
    }

    let file = BufWriter::new(File::create(&output).expect("create output"));
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("png header");
    writer
        .write_image_data(canvas.pixels.as_flattened())
        .expect("png data");
    println!("wrote {}", output.display());
}
