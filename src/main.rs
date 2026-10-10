use macroquad::prelude::*;

mod entities;
mod game;
mod grid;
mod pathfinding;
mod render;

use game::Game;

fn window_conf() -> Conf {
    Conf {
        window_title: "Torment — The Trial Grounds".to_owned(),
        window_width: 1100,
        window_height: 760,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut game = Game::new();
    loop {
        let dt = get_frame_time().min(0.1);
        game.update(dt);
        game.draw();
        next_frame().await;
    }
}
