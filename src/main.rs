use macroquad::prelude::*;

mod entities;
mod game;
mod game_icons;
mod grid;
mod render;
mod turns;

use game::Game;
use game_icons::IconColor;

fn window_conf() -> Conf {
    Conf {
        window_title: "Torment — Aislinn's Trial".to_owned(),
        window_width: 1100,
        window_height: 760,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let dash_icon = game_icons::load_image(
        "tarot-07-the-chariot.svg",
        IconColor::Black,
        IconColor::White,
    )
    .await;
    let spell_icon = game_icons::load_image(
        "tarot-01-the-magician.svg",
        IconColor::Red,
        IconColor::White,
    )
    .await;
    let mut game = Game::new(dash_icon, spell_icon);
    loop {
        let dt = get_frame_time().min(0.1);
        game.update(dt);
        game.draw();
        next_frame().await;
    }
}
