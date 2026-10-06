use macroquad::prelude::*;

mod game_icons;

#[macroquad::main("Torment")]
async fn main() {
    let icon = game_icons::load_image(
        "abstract-119.svg",
        game_icons::IconColor::Black,
        game_icons::IconColor::Red,
    )
    .await;

    loop {
        clear_background(Color::from_rgba(35, 35, 35, 255));

        let scale = (screen_width() / icon.width())
            .min(screen_height() / icon.height())
            .min(1.0);
        let size = vec2(icon.width() * scale, icon.height() * scale);
        draw_texture_ex(
            &icon,
            (screen_width() - size.x) / 2.0,
            (screen_height() - size.y) / 2.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size),
                ..Default::default()
            },
        );

        next_frame().await;
    }
}
