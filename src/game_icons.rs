use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use macroquad::file::load_file;
use macroquad::{prelude::ImageFormat, texture::Texture2D};
use resvg::{tiny_skia, usvg};

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum IconColor {
    Red,
    Black,
    White,
}

type IconCacheKey = (String, IconColor, IconColor);

static ICON_CACHE: OnceLock<Mutex<HashMap<IconCacheKey, Texture2D>>> = OnceLock::new();

impl IconColor {
    fn as_svg_color(self) -> &'static str {
        match self {
            Self::Red => "#f00",
            Self::Black => "#000",
            Self::White => "#fff",
        }
    }
}

pub async fn load_image(icon: &str, background: IconColor, fill: IconColor) -> Texture2D {
    let cache = ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (icon.to_owned(), background, fill);

    if let Some(texture) = cache.lock().unwrap().get(&key).cloned() {
        return texture;
    }

    let raw = load_svg(icon).await;
    let svg = String::from_utf8(raw).expect("SVG asset must be valid UTF-8");
    let svg = svg
        .replace(
            "<path d=\"M0 0h512v512H0z\"/>",
            &format!(
                "<path fill=\"{}\" d=\"M0 0h512v512H0z\"/>",
                background.as_svg_color()
            ),
        )
        .replace(
            "fill=\"#fff\"",
            &format!("fill=\"{}\"", fill.as_svg_color()),
        );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    let png = pixmap.encode_png().unwrap();
    let texture = Texture2D::from_file_with_format(&png, Some(ImageFormat::Png));
    cache
        .lock()
        .unwrap()
        .entry(key)
        .or_insert_with(|| texture.clone())
        .clone()
}

async fn load_svg(icon: &str) -> Vec<u8> {
    let root = Path::new("assets");
    let game_icons = Path::new("game_icons");
    let icon = Path::new(icon);
    let path = root.join(game_icons).join(icon);
    let as_str = path.to_str().unwrap();
    load_file(as_str).await.unwrap()
}
