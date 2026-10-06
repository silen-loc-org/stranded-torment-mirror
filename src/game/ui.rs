use macroquad::prelude::*;

use super::Game;

pub(super) fn skill_button_rects() -> [Rect; 3] {
    let width = 100.0;
    let height = 72.0;
    let gap = 10.0;
    let total = width * 3.0 + gap * 2.0;
    let x = (screen_width() - total) * 0.5;
    let y = screen_height() - height - 14.0;
    [
        Rect::new(x, y, width, height),
        Rect::new(x + width + gap, y, width, height),
        Rect::new(x + (width + gap) * 2.0, y, width, height),
    ]
}

pub(super) fn draw_hud(game: &Game) {
    draw_rectangle(16.0, 14.0, 345.0, 92.0, Color::from_rgba(13, 18, 24, 220));
    draw_text(
        "A I S L I N N",
        30.0,
        39.0,
        22.0,
        Color::from_rgba(160, 245, 174, 255),
    );
    draw_text(
        format!(
            "HP  {}/{}     ROUND  {}",
            game.player.hp.max(0),
            game.player.max_hp,
            game.turns.round
        ),
        30.0,
        64.0,
        18.0,
        WHITE,
    );
    let spell_status = if game.player.attack.ready() {
        "Spell ready"
    } else {
        "Spell recharging"
    };
    draw_text(
        spell_status,
        30.0,
        89.0,
        16.0,
        Color::from_rgba(170, 195, 212, 255),
    );

    let status = match game.turns.state {
        crate::turns::TurnState::PlayerInput => {
            if game.aiming {
                "AIMING SPELL"
            } else if game.moving {
                "DASH"
            } else {
                "YOUR TURN"
            }
        }
        crate::turns::TurnState::Resolving => "RESOLVING",
        crate::turns::TurnState::EnemyTurn => "ENEMY TURN",
        crate::turns::TurnState::RoundEnd => "ROUND END",
    };
    let status_w = measure_text(status, None, 20, 1.0).width;
    draw_rectangle(
        screen_width() - status_w - 48.0,
        16.0,
        status_w + 32.0,
        36.0,
        Color::from_rgba(13, 18, 24, 220),
    );
    draw_text(
        status,
        screen_width() - status_w - 32.0,
        41.0,
        20.0,
        Color::from_rgba(240, 221, 156, 255),
    );

    draw_skill_buttons(game);

    if game.message_timer > 0.0 {
        let width = measure_text(&game.message, None, 19, 1.0).width;
        let x = (screen_width() - width - 40.0) * 0.5;
        draw_rectangle(
            x,
            screen_height() - 130.0,
            width + 24.0,
            34.0,
            Color::from_rgba(13, 18, 24, 225),
        );
        draw_text(
            &game.message,
            x + 12.0,
            screen_height() - 107.0,
            19.0,
            WHITE,
        );
    }

    if game.over {
        let label = "Aislinn has fallen";
        let width = measure_text(label, None, 42, 1.0).width;
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::from_rgba(8, 10, 15, 170),
        );
        draw_text(
            label,
            (screen_width() - width) * 0.5,
            screen_height() * 0.5,
            42.0,
            Color::from_rgba(255, 130, 130, 255),
        );
    }
}

fn draw_skill_buttons(game: &Game) {
    let [dash, spell, end] = skill_button_rects();
    let buttons = [
        (dash, &game.dash_icon, "DASH", game.moving),
        (spell, &game.spell_icon, "SPELL", game.aiming),
    ];
    for (rect, icon, label, active) in buttons {
        draw_rectangle(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            Color::from_rgba(13, 18, 24, 235),
        );
        draw_rectangle_lines(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            if active { 3.0 } else { 1.0 },
            if active {
                Color::from_rgba(143, 245, 163, 255)
            } else {
                Color::from_rgba(125, 145, 151, 255)
            },
        );
        draw_texture_ex(
            icon,
            rect.x + 14.0,
            rect.y + 8.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(32.0, 32.0)),
                ..Default::default()
            },
        );
        draw_text(label, rect.x + 52.0, rect.y + 29.0, 15.0, WHITE);
        draw_text(
            "CLICK",
            rect.x + 52.0,
            rect.y + 49.0,
            11.0,
            Color::from_rgba(160, 181, 187, 255),
        );
    }

    draw_rectangle(
        end.x,
        end.y,
        end.w,
        end.h,
        Color::from_rgba(13, 18, 24, 235),
    );
    draw_rectangle_lines(
        end.x,
        end.y,
        end.w,
        end.h,
        1.0,
        Color::from_rgba(125, 145, 151, 255),
    );
    draw_text("END", end.x + 25.0, end.y + 31.0, 18.0, WHITE);
    draw_text(
        "TURN",
        end.x + 24.0,
        end.y + 50.0,
        12.0,
        Color::from_rgba(160, 181, 187, 255),
    );
}
