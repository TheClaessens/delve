// Turns the frames of a run into a video and an overview picture.
use super::scenario::root;
use super::stage::Stage;
use super::*;
use bevy::render::{
    render_asset::RenderAssetUsages,
    render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const COLUMNS: usize = 4;
const MOST_THUMBNAILS: usize = 24;
// A third of the normal window.
const THUMBNAIL: UVec2 = UVec2::new(384, 240);

pub struct Film {
    encoder: Child,
    size: UVec2,
    // Film one in so many frames. A GIF plays at a third of the frame rate.
    interval: u32,
    pub speed: u32,
    frame: u32,
    // Requested pictures that have not been written yet.
    waiting: VecDeque<u64>,
    written: usize,
    thumbnails: Vec<Vec<u8>>,
    thumbnail_interval: usize,
    fps: u32,
}

fn encoder() -> Result<PathBuf, String> {
    let source = root().join("tools/encode.swift");
    let program = root().join("target/encode");
    let changed = |path: &Path| path.metadata().and_then(|m| m.modified()).ok();
    if changed(&program) < changed(&source) {
        let status = Command::new("swiftc")
            .args([
                "-O".as_ref(),
                source.as_os_str(),
                "-o".as_ref(),
                program.as_os_str(),
            ])
            .status()
            .map_err(|e| format!("Videos need macOS with the Xcode command line tools: {e}"))?;
        if !status.success() {
            return Err("The video encoder did not compile.".into());
        }
    }
    Ok(program)
}

impl Film {
    pub fn new(path: &Path, size: Vec2) -> Result<Self, String> {
        let size = size.as_uvec2();
        let interval = if path.extension().is_some_and(|e| e == "gif") {
            3
        } else {
            1
        };
        let fps = 60 / interval;
        let encoder = Command::new(encoder()?)
            .args([size.x, size.y, fps].map(|n| n.to_string()))
            .arg(path)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("The video encoder did not start: {e}"))?;
        Ok(Self {
            encoder,
            size,
            interval,
            speed: 1,
            frame: 0,
            waiting: default(),
            written: 0,
            thumbnails: vec![],
            thumbnail_interval: 1,
            fps,
        })
    }

    // Call before a frame. It asks for a picture when one is due.
    pub fn roll(&mut self, stage: &mut Stage) {
        if self.frame.is_multiple_of(self.interval * self.speed) {
            self.waiting.push_back(stage.request());
        }
        self.frame += 1;
    }

    // Writes the pictures that are ready, and waits while more than `most` are not.
    pub fn develop(&mut self, stage: &mut Stage, most: usize) -> Outcome {
        while let Some(&id) = self.waiting.front() {
            if let Some(image) = stage.arrived(id) {
                self.waiting.pop_front();
                self.write(image)?;
            } else if self.waiting.len() > most {
                stage.still();
            } else {
                break;
            }
        }
        Ok(())
    }

    fn write(&mut self, image: Image) -> Outcome {
        let image = image.try_into_dynamic().map_err(|e| e.to_string())?;
        if self.written.is_multiple_of(self.thumbnail_interval) {
            let small = image.thumbnail_exact(THUMBNAIL.x, THUMBNAIL.y);
            self.thumbnails.push(small.to_rgba8().into_raw());
            if self.thumbnails.len() > MOST_THUMBNAILS {
                let mut i = 0;
                self.thumbnails.retain(|_| {
                    i += 1;
                    i % 2 == 1
                });
                self.thumbnail_interval *= 2;
            }
        }
        self.written += 1;
        let size = UVec2::new(image.width(), image.height());
        let mut pixels = image.to_rgba8().into_raw();
        if size != self.size {
            // A video cannot change size, so a resized window is cut off or padded.
            let mut fitted = vec![0; (self.size.x * self.size.y * 4) as usize];
            let width = size.x.min(self.size.x) as usize * 4;
            let rows = pixels.chunks(size.x as usize * 4);
            for (to, from) in fitted.chunks_mut(self.size.x as usize * 4).zip(rows) {
                to[..width].copy_from_slice(&from[..width]);
            }
            pixels = fitted;
        }
        let pipe = self.encoder.stdin.as_mut().ok_or("the encoder is closed")?;
        pipe.write_all(&pixels)
            .map_err(|e| format!("The video encoder stopped: {e}"))
    }

    // Finishes the video and saves the overview: pictures in reading order, evenly spaced.
    pub fn finish(mut self, stage: &mut Stage, overview: &Path) -> Result<f32, String> {
        self.develop(stage, 0)?;
        drop(self.encoder.stdin.take());
        let status = self.encoder.wait().map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("The video encoder failed.".into());
        }
        let row = THUMBNAIL.x as usize * 4;
        let (width, height) = (row * COLUMNS, THUMBNAIL.y as usize);
        let lines = self.thumbnails.len().div_ceil(COLUMNS);
        let mut sheet = vec![0; width * height * lines];
        for (i, thumbnail) in self.thumbnails.iter().enumerate() {
            let corner = i / COLUMNS * height * width + i % COLUMNS * row;
            for (y, pixels) in thumbnail.chunks(row).enumerate() {
                let start = corner + y * width;
                sheet[start..start + row].copy_from_slice(pixels);
            }
        }
        let size = Extent3d {
            width: THUMBNAIL.x * COLUMNS as u32,
            height: THUMBNAIL.y * lines as u32,
            depth_or_array_layers: 1,
        };
        let format = TextureFormat::Rgba8UnormSrgb;
        let usage = RenderAssetUsages::default();
        Image::new(size, TextureDimension::D2, sheet, format, usage)
            .try_into_dynamic()
            .map_err(|e| e.to_string())?
            .to_rgb8()
            .save(overview)
            .map_err(|e| e.to_string())?;
        Ok(self.thumbnail_interval as f32 / self.fps as f32)
    }
}
