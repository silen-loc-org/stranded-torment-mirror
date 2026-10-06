use std::path::Path;

use macroquad::file::load_file;
use macroquad::{prelude::ImageFormat, texture::Texture2D};
use resvg::{tiny_skia, usvg};

pub enum IconColor {
    Red,
    Black,
    White,
}

impl IconColor {
    fn as_svg_color(&self) -> &'static str {
        match self {
            Self::Red => "#f00",
            Self::Black => "#000",
            Self::White => "#fff",
        }
    }
}

pub async fn load_image(icon: &str, background: IconColor, fill: IconColor) -> Texture2D {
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
    texture
}

async fn load_svg(icon: &str) -> Vec<u8> {
    let root = Path::new("assets");
    let game_icons = Path::new("game_icons");
    let icon = Path::new(icon);
    let path = root.join(game_icons).join(icon);
    let as_str = path.to_str().unwrap();
    load_file(as_str).await.unwrap()
}
