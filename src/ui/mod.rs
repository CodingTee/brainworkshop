pub mod dashboard;
pub mod game_canvas;
pub mod graph;
pub mod hover;
pub mod scoring_guide;
pub mod settings;
pub mod setup;
pub mod theme;
pub mod user;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use iced::widget::image::Handle;

use crate::config::ResourcePaths;

/// Lazy-loaded & color-tinted GPU image handle cache.
/// Loads zero images at startup so cold launch stays under ~50ms!
#[derive(Default)]
pub struct SpriteCache {
    shaded_squares: HashMap<i32, Handle>,
    pack_thumbs: HashMap<(String, [u8; 3]), Vec<Handle>>,
    tinted_sprites: HashMap<(PathBuf, [u8; 3]), Handle>,
}

impl SpriteCache {
    pub fn shaded_square(&mut self, color_id: i32, res: &ResourcePaths) -> Option<Handle> {
        let id = color_id.clamp(1, 8);
        if let Some(h) = self.shaded_squares.get(&id) {
            return Some(h.clone());
        }
        let path = res.shaded_square_path(id)?;
        let handle = load_rgba_handle(path, None, None)?;
        self.shaded_squares.insert(id, handle.clone());
        Some(handle)
    }

    pub fn tinted_sprite(&mut self, path: &Path, tint: [u8; 3]) -> Option<Handle> {
        let key = (path.to_path_buf(), tint);
        if let Some(h) = self.tinted_sprites.get(&key) {
            return Some(h.clone());
        }
        let handle = load_rgba_handle(path, Some(tint), None)?;
        self.tinted_sprites.insert(key, handle.clone());
        Some(handle)
    }

    pub fn pack_thumbnails(
        &mut self,
        pack: &str,
        tint: [u8; 3],
        res: &ResourcePaths,
    ) -> Vec<Handle> {
        let key = (pack.to_string(), tint);
        if let Some(list) = self.pack_thumbs.get(&key) {
            return list.clone();
        }
        let mut handles = Vec::new();
        if let Some(paths) = res.sprites.get(pack) {
            let step = (paths.len() / 4).max(1);
            for p in paths.iter().step_by(step).take(4) {
                if let Some(h) = load_rgba_handle(p, Some(tint), Some(48)) {
                    handles.push(h);
                }
            }
        }
        self.pack_thumbs.insert(key, handles.clone());
        handles
    }
}

fn load_rgba_handle(path: &Path, tint: Option<[u8; 3]>, max_dim: Option<u32>) -> Option<Handle> {
    let img = image::open(path).ok()?;
    let img = if let Some(md) = max_dim {
        if img.width() > md || img.height() > md {
            img.thumbnail(md, md)
        } else {
            img
        }
    } else {
        img
    };
    let mut rgba = img.to_rgba8();
    if let Some([tr, tg, tb]) = tint {
        for px in rgba.pixels_mut() {
            px[0] = ((px[0] as u16 * tr as u16) / 255) as u8;
            px[1] = ((px[1] as u16 * tg as u16) / 255) as u8;
            px[2] = ((px[2] as u16 * tb as u16) / 255) as u8;
        }
    }
    let (w, h) = rgba.dimensions();
    Some(Handle::from_rgba(w, h, rgba.into_raw()))
}
