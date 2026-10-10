use macroquad::prelude::*;

use super::{Game, Phase};

fn centered_pair() -> [Rect; 2] {
    let width = 142.0;
    let height = 58.0;
    let gap = 12.0;
    let total = width * 2.0 + gap;
    let x = (screen_width() - total) * 0.5;
    let y = screen_height() - height - 14.0;
    [
        Rect::new(x, y, width, height),
        Rect::new(x + width + gap, y, width, height),
    ]
}

pub(super) fn setup_button_rects() -> [Rect; 2] {
    centered_pair()
}

pub(super) fn result_button_rects() -> [Rect; 2] {
    centered_pair()
}

pub(super) fn shop_back_button() -> Rect {
    Rect::new(
        (screen_width() - 180.0) * 0.5,
        screen_height() - 82.0,
        180.0,
        58.0,
    )
}

pub(super) fn bench_slot_rects(count: usize) -> Vec<Rect> {
    let width = 170.0;
    let height = 72.0;
    let gap = 12.0;
    let cards_width = (0..count).fold(0.0, |total, _| total + width);
    let gaps_width = (0..count.saturating_sub(1)).fold(0.0, |total, _| total + gap);
    let mut x = (screen_width() - cards_width - gaps_width) * 0.5;
    let y = screen_height() - 180.0;
    let mut rects = Vec::with_capacity(count);
    for _ in 0..count {
        rects.push(Rect::new(x, y, width, height));
        x += width + gap;
    }
    rects
}

pub(super) fn draw_hud(game: &Game) {
    let is_result = matches!(game.phase, Phase::Victory | Phase::Defeat);
    if is_result {
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::from_rgba(8, 10, 15, 120),
        );
    }

    draw_rectangle(16.0, 14.0, 290.0, 106.0, Color::from_rgba(13, 18, 24, 225));
    draw_text(
        "T H E   T R I A L   G R O U N D S",
        30.0,
        39.0,
        18.0,
        Color::from_rgba(225, 221, 189, 255),
    );
    draw_text(
        "YOUR SIDE",
        30.0,
        68.0,
        16.0,
        Color::from_rgba(125, 225, 156, 255),
    );
    draw_text(
        "ENEMY SIDE",
        30.0,
        94.0,
        16.0,
        Color::from_rgba(235, 135, 131, 255),
    );

    let status = match game.phase {
        Phase::Setup => "SETUP — CHOOSE FROM THE BENCH, THEN PLACE",
        Phase::Combat => "BATTLE IN PROGRESS — UNITS FIGHT AUTOMATICALLY",
        Phase::Shop => "SHOP",
        Phase::Victory => "VICTORY — ENEMY TEAM DEFEATED",
        Phase::Defeat => "DEFEAT — YOUR TEAM HAS FALLEN",
    };
    let status_w = measure_text(status, None, 18, 1.0).width;
    let status_x = (screen_width() - status_w - 38.0).max(330.0);
    draw_rectangle(
        status_x,
        17.0,
        status_w + 24.0,
        34.0,
        Color::from_rgba(13, 18, 24, 225),
    );
    draw_text(
        status,
        status_x + 12.0,
        40.0,
        18.0,
        Color::from_rgba(241, 221, 161, 255),
    );

    if game.phase == Phase::Setup {
        draw_bench(game);
    }
    draw_controls(game);

    if game.message_timer > 0.0 {
        let width = measure_text(&game.message, None, 18, 1.0).width;
        let x = (screen_width() - width - 34.0) * 0.5;
        draw_rectangle(
            x,
            screen_height() - 100.0,
            width + 26.0,
            32.0,
            Color::from_rgba(13, 18, 24, 235),
        );
        draw_text(&game.message, x + 13.0, screen_height() - 79.0, 18.0, WHITE);
    }

    if is_result {
        let label = if game.phase == Phase::Victory {
            "VICTORY"
        } else {
            "DEFEAT"
        };
        let color = if game.phase == Phase::Victory {
            Color::from_rgba(160, 255, 178, 255)
        } else {
            Color::from_rgba(255, 142, 138, 255)
        };
        let width = measure_text(label, None, 48, 1.0).width;
        draw_text(
            label,
            (screen_width() - width) * 0.5,
            screen_height() * 0.5,
            48.0,
            color,
        );
    }
}

fn draw_controls(game: &Game) {
    match game.phase {
        Phase::Setup => {
            let [start, shop] = setup_button_rects();
            draw_button(start, "START BATTLE", !game.heroes.is_empty());
            draw_button(shop, "SHOP", false);
        }
        Phase::Combat | Phase::Shop => {}
        Phase::Victory | Phase::Defeat => {
            let [shop, next] = result_button_rects();
            draw_button(shop, "SHOP", false);
            draw_button(next, "NEXT LEVEL", true);
        }
    }
}

fn draw_bench(game: &Game) {
    let slots = bench_slot_rects(game.bench.len());
    if slots.is_empty() {
        let label = "ALL UNITS DEPLOYED";
        let width = measure_text(label, None, 14, 1.0).width + 28.0;
        let rect = Rect::new(
            (screen_width() - width) * 0.5,
            screen_height() - 180.0,
            width,
            72.0,
        );
        draw_rectangle(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            Color::from_rgba(13, 18, 24, 220),
        );
        draw_text(label, rect.x + 14.0, rect.y + 42.0, 14.0, WHITE);
        return;
    }

    let heading = "BENCH — SELECT A UNIT, THEN PLACE IT";
    let heading_width = measure_text(heading, None, 13, 1.0).width;
    draw_text(
        heading,
        (screen_width() - heading_width) * 0.5,
        slots[0].y - 9.0,
        13.0,
        Color::from_rgba(215, 222, 210, 255),
    );

    for (index, (rect, unit)) in slots.iter().zip(&game.bench).enumerate() {
        draw_rectangle(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            Color::from_rgba(13, 18, 24, 235),
        );
        let selected = game.selected_unit == Some(super::UnitSelection::Bench(index));
        draw_rectangle_lines(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            if selected { 3.0 } else { 1.0 },
            if selected {
                Color::from_rgba(255, 232, 157, 255)
            } else {
                Color::from_rgba(100, 119, 116, 255)
            },
        );
        let color = if unit.name == "FINELLA" {
            Color::from_rgba(91, 203, 218, 255)
        } else {
            Color::from_rgba(83, 222, 115, 255)
        };
        draw_circle(rect.x + 30.0, rect.y + rect.h * 0.5, 15.0, color);
        draw_text(unit.name, rect.x + 55.0, rect.y + 34.0, 15.0, WHITE);
        draw_text(
            format!("HP {}/{}", unit.hp, unit.max_hp),
            rect.x + 55.0,
            rect.y + 54.0,
            13.0,
            Color::from_rgba(184, 201, 190, 255),
        );
    }
}

pub(super) fn draw_shop_screen() {
    draw_rectangle(
        0.0,
        0.0,
        screen_width(),
        screen_height(),
        Color::from_rgba(25, 30, 35, 255),
    );
    let panel_width = screen_width().min(620.0);
    let panel_x = (screen_width() - panel_width) * 0.5;
    let panel_y = screen_height() * 0.22;
    draw_rectangle(
        panel_x,
        panel_y,
        panel_width,
        screen_height() * 0.48,
        Color::from_rgba(13, 18, 24, 235),
    );
    draw_rectangle_lines(
        panel_x,
        panel_y,
        panel_width,
        screen_height() * 0.48,
        2.0,
        Color::from_rgba(135, 157, 144, 255),
    );

    draw_centered("THE SHOP", panel_y + 70.0, 34, WHITE);
    draw_centered(
        "COMING SOON",
        panel_y + 145.0,
        24,
        Color::from_rgba(241, 221, 161, 255),
    );
    draw_centered(
        "There is nothing to buy here yet.",
        panel_y + 190.0,
        18,
        Color::from_rgba(186, 197, 199, 255),
    );

    let back = shop_back_button();
    draw_button(back, "BACK", true);
    draw_centered(
        "ESC",
        back.y + back.h + 18.0,
        12,
        Color::from_rgba(151, 162, 169, 255),
    );
}

fn draw_centered(text: &str, y: f32, font_size: u16, color: Color) {
    let width = measure_text(text, None, font_size, 1.0).width;
    draw_text(
        text,
        (screen_width() - width) * 0.5,
        y,
        f32::from(font_size),
        color,
    );
}

fn draw_button(rect: Rect, label: &str, active: bool) {
    let fill = if active {
        Color::from_rgba(67, 104, 78, 245)
    } else {
        Color::from_rgba(25, 32, 38, 240)
    };
    let border = if active {
        Color::from_rgba(164, 225, 157, 255)
    } else {
        Color::from_rgba(100, 113, 120, 255)
    };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.5, border);
    let width = measure_text(label, None, 16, 1.0).width;
    draw_text(
        label,
        rect.x + (rect.w - width) * 0.5,
        rect.y + 27.0,
        16.0,
        WHITE,
    );
}
