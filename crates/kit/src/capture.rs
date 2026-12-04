//! Capture mode for documentation and visual review (a development tool).
//!
//! With the chosen environment variable pointing at a folder, the app walks through a
//! list of screens, saves a BMP of each one from the GPU framebuffer, and exits.
//! It does not depend on window focus or keyboard shortcuts, and the window stays hidden.
//! Turn off `NativeOptions::persist_window` while capturing, so it doesn't save geometry.
//!
//! ```ignore
//! // on creation: self.capture = kit::capture::Capture::from_env("MYAPP_CAPTURE");
//! // every frame:
//! if let Some(c) = &mut self.capture
//!     && let Tick::Setup(i) = c.tick(ctx, &["home", "menu"]) { /* build screen i */ }
//! ```

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::ColorImage;

/// Set while a capture runs, so animations show a fixed frame (see [`is_active`]).
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Whether a capture is running. Animated components draw a fixed frame meanwhile, so
/// screenshots are the same on every run.
pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

/// Delay between setting up a screen and capturing it, so animations can settle.
/// It is time-based, not frame-based: with the window occluded, frames run without vsync.
const SETTLE_SECS: f64 = 0.9;

pub struct Capture {
    dir: PathBuf,
    step: usize,
    frames: u32,
    started: f64,
    pending: Option<Arc<AtomicBool>>,
    size: Option<egui::Vec2>,
}

pub enum Tick {
    /// Set up the screen at index `i`.
    Setup(usize),
    Wait,
}

impl Capture {
    /// Enables capture if the variable `var` is set (value = output folder).
    pub fn from_env(var: &str) -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os(var)?);
        std::fs::create_dir_all(&dir).ok()?;
        ACTIVE.store(true, Ordering::Relaxed);
        Some(Self {
            dir,
            step: 0,
            frames: 0,
            started: 0.0,
            pending: None,
            size: None,
        })
    }

    /// Forces the window size on every screen (eframe restores the saved geometry even
    /// with `persist_window` turned off; this keeps captures always the same size).
    pub fn with_size(mut self, size: impl Into<egui::Vec2>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// Called once per frame with the screen names.
    pub fn tick(&mut self, ctx: &egui::Context, names: &[&str]) -> Tick {
        // Capture runs with the window hidden (eframe shows it after the first frame,
        // so the request is repeated) so it doesn't show up on the user's screen.
        // A hidden or occluded window isn't painted; `RequestPaintWhileHidden` keeps the
        // capture moving. It lasts for one frame, so it is sent every frame.
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint();
        if let Some(done) = &self.pending {
            if !done.load(Ordering::Acquire) {
                return Tick::Wait;
            }
            self.pending = None;
            self.step += 1;
            self.frames = 0;
        }
        if self.step >= names.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return Tick::Wait;
        }
        self.frames += 1;
        let now = ctx.input(|i| i.time);
        if self.frames == 1 {
            self.started = now;
            if let Some(size) = self.size {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            }
            return Tick::Setup(self.step);
        }
        // On the first screen the resize may arrive after the settle time:
        // wait for the requested size, but give up after 3 s (the system may refuse the size).
        // `viewport_rect` tracks the rendered surface; the viewport's `inner_rect`
        // already reports the new size before the surface changes.
        let size_ok = self
            .size
            .is_none_or(|want| (ctx.viewport_rect().size() - want).length() < 1.5);
        let elapsed = now - self.started;
        if !size_ok && let Some(size) = self.size {
            // The request made while the window was being created can get lost: repeat it.
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            if elapsed >= SETTLE_SECS + 3.0 {
                eprintln!(
                    "capture: size {:?} not applied (window is {:?})",
                    size,
                    ctx.viewport_rect().size()
                );
            }
        }
        if self.frames >= 3 && elapsed >= SETTLE_SECS && (size_ok || elapsed >= SETTLE_SECS + 3.0) {
            let done = Arc::new(AtomicBool::new(false));
            let flag = done.clone();
            let path = self
                .dir
                .join(format!("{:02}_{}.bmp", self.step + 1, names[self.step]));
            let repaint = ctx.clone();
            ctx.request_screenshot(move |image| {
                match write_bmp(&path, &image) {
                    Ok(()) => eprintln!("capture saved: {}", path.display()),
                    Err(err) => eprintln!("failed to save {}: {err}", path.display()),
                }
                flag.store(true, Ordering::Release);
                repaint.request_repaint();
            });
            self.pending = Some(done);
        }
        Tick::Wait
    }
}

/// 24-bit BMP (no dependencies): rows bottom-up, padded to 4 bytes.
fn write_bmp(path: &Path, image: &ColorImage) -> std::io::Result<()> {
    let [w, h] = image.size;
    let row = (w * 3).div_ceil(4) * 4;
    let data_size = row * h;
    let mut out = Vec::with_capacity(54 + data_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + data_size) as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    for y in (0..h).rev() {
        let start = out.len();
        for p in &image.pixels[y * w..(y + 1) * w] {
            out.extend_from_slice(&[p.b(), p.g(), p.r()]);
        }
        out.resize(start + row, 0);
    }
    std::fs::File::create(path)?.write_all(&out)
}
