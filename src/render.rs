// Screen-space projection intentionally converts discrete game values to floats.
#![allow(clippy::cast_precision_loss)]

use macroquad::prelude::*;

use crate::entities::Entity;
use crate::grid::{Grid, Pos, Tile};

const TILT: f32 = 0.55;
const DEPTH_FACTOR: f32 = 0.025;

pub struct Camera {
    tile_width: f32,
    tile_height: f32,
    top_y: f32,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            tile_width: 48.0,
            tile_height: 26.4,
            top_y: 100.0,
        }
    }

    pub fn update(&mut self) {
        let fit_x = (screen_width() - 100.0) / 14.0;
        let fit_y = (screen_height() - 205.0) / (12.0 * TILT);
        self.tile_width = fit_x.min(fit_y).clamp(28.0, 62.0);
        self.tile_height = self.tile_width * TILT;
        let total_h = self.tile_height * 11.5;
        self.top_y = ((screen_height() - total_h) * 0.5 + 35.0).max(115.0);
    }

    fn row_scale(y: usize, height: usize) -> f32 {
        1.0 / (1.0 + (height - 1 - y) as f32 * DEPTH_FACTOR)
    }

    fn row_center_y(&self, y: usize, grid: &Grid) -> f32 {
        let mut value = screen_height() - self.top_y;
        for row in (y + 1)..grid.height {
            value -= self.tile_height
                * (Self::row_scale(row, grid.height) + Self::row_scale(row - 1, grid.height))
                * 0.5;
        }
        value - self.tile_height * Self::row_scale(y, grid.height) * 0.5
    }

    pub fn tile_rect(&self, pos: Pos, grid: &Grid) -> Rect {
        let scale = Self::row_scale(pos.y, grid.height);
        let w = self.tile_width * scale;
        let h = self.tile_height * scale;
        let x = (screen_width() - grid.width as f32 * w) * 0.5 + pos.x as f32 * w;
        Rect::new(x, self.row_center_y(pos.y, grid), w, h)
    }

    pub fn world_to_screen(&self, pos: Pos, grid: &Grid) -> Vec2 {
        let rect = self.tile_rect(pos, grid);
        vec2(rect.x + rect.w * 0.5, rect.y + rect.h * 0.58)
    }

    pub fn screen_to_grid(&self, point: Vec2, grid: &Grid) -> Option<Pos> {
        // Small maps make exact reverse projection by tile hit-test simple and reliable.
        for y in 0..grid.height {
            for x in 0..grid.width {
                let pos = Pos::new(x, y);
                let r = self.tile_rect(pos, grid);
                if point.x >= r.x && point.x <= r.x + r.w && point.y >= r.y && point.y <= r.y + r.h
                {
                    return Some(pos);
                }
            }
        }
        None
    }

    pub fn draw_grid(
        &self,
        grid: &Grid,
        targeting: Option<(&Entity, &[Entity])>,
        movement_targets: Option<&[Pos]>,
    ) {
        let mut tiles = Vec::with_capacity(grid.width * grid.height);
        for y in 0..grid.height {
            for x in 0..grid.width {
                tiles.push(Pos::new(x, y));
            }
        }
        // Back-to-front: distant rows first, then x for deterministic overlap ordering.
        tiles.sort_by_key(|p| (p.y, p.x));
        for pos in tiles {
            let rect = self.tile_rect(pos, grid);
            let tile_color = match grid.tile(pos) {
                Some(Tile::Floor) => {
                    if (pos.x + pos.y) % 2 == 0 {
                        Color::from_rgba(77, 91, 94, 255)
                    } else {
                        Color::from_rgba(71, 85, 89, 255)
                    }
                }
                Some(Tile::Wall) => Color::from_rgba(108, 117, 116, 255),
                None => BLACK,
            };
            draw_rectangle(rect.x, rect.y, rect.w - 1.0, rect.h - 1.0, tile_color);
            draw_rectangle_lines(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                1.0,
                Color::from_rgba(37, 49, 53, 190),
            );
            if let Some((player, _)) = targeting {
                let in_range = player.attack.can_hit(player.pos, pos, grid);
                let color = if in_range {
                    Color::from_rgba(87, 232, 130, 85)
                } else {
                    Color::from_rgba(232, 85, 78, 64)
                };
                draw_rectangle(
                    rect.x + 2.0,
                    rect.y + 2.0,
                    rect.w - 4.0,
                    rect.h - 4.0,
                    color,
                );
            }
            if let Some(targets) = movement_targets
                && targets.contains(&pos)
            {
                draw_rectangle(
                    rect.x + 2.0,
                    rect.y + 2.0,
                    rect.w - 4.0,
                    rect.h - 4.0,
                    Color::from_rgba(87, 232, 130, 105),
                );
            }
        }
        // Wall fronts are a separate depth pass so foreground floor tiles do not paint over them.
        for y in 0..grid.height {
            for x in 0..grid.width {
                let pos = Pos::new(x, y);
                if grid.tile(pos) == Some(Tile::Wall) {
                    let rect = self.tile_rect(pos, grid);
                    let depth = (rect.h * 0.30).max(5.0);
                    draw_rectangle(
                        rect.x + 1.0,
                        rect.y + rect.h - 1.0,
                        rect.w - 2.0,
                        depth,
                        Color::from_rgba(39, 46, 52, 255),
                    );
                }
            }
        }
        if targeting.is_some() || movement_targets.is_some() {
            let mouse = mouse_position();
            if let Some(pos) = self.screen_to_grid(vec2(mouse.0, mouse.1), grid) {
                let rect = self.tile_rect(pos, grid);
                let valid_spell_target = targeting.is_some_and(|(player, enemies)| {
                    player.attack.can_hit(player.pos, pos, grid)
                        && enemies.iter().any(|e| e.hp > 0 && e.pos == pos)
                });
                let valid_move_target =
                    movement_targets.is_some_and(|targets| targets.contains(&pos));
                let color = if valid_spell_target || valid_move_target {
                    Color::from_rgba(185, 255, 197, 220)
                } else {
                    Color::from_rgba(255, 140, 130, 210)
                };
                draw_rectangle_lines(
                    rect.x + 1.0,
                    rect.y + 1.0,
                    rect.w - 2.0,
                    rect.h - 2.0,
                    2.0,
                    color,
                );
            }
        }
    }

    pub fn draw_telegraphs(&self, enemies: &[Entity], player_pos: Pos, grid: &Grid) {
        let mut order: Vec<&Entity> = enemies
            .iter()
            .filter(|e| e.hp > 0 && e.telegraphing)
            .collect();
        order.sort_by_key(|e| (e.pos.y, e.pos.x));
        let player = self.world_to_screen(player_pos, grid);
        for enemy in order {
            let origin = self.world_to_screen(enemy.pos, grid);
            draw_line(
                origin.x,
                origin.y,
                player.x,
                player.y,
                2.0,
                Color::from_rgba(255, 80, 82, 185),
            );
        }
    }

    pub fn draw_movement_path(&self, start: Pos, path: &[Pos], grid: &Grid) {
        if path.is_empty() {
            return;
        }

        let mut points = Vec::with_capacity(path.len() + 1);
        points.push(self.world_to_screen(start, grid));
        points.extend(path.iter().map(|pos| self.world_to_screen(*pos, grid)));

        for pair in points.windows(2) {
            draw_line(
                pair[0].x,
                pair[0].y,
                pair[1].x,
                pair[1].y,
                7.0,
                Color::from_rgba(19, 44, 31, 220),
            );
            draw_line(
                pair[0].x,
                pair[0].y,
                pair[1].x,
                pair[1].y,
                3.5,
                Color::from_rgba(147, 255, 167, 245),
            );
        }

        for point in points {
            draw_circle(point.x, point.y, 5.5, Color::from_rgba(19, 44, 31, 240));
            draw_circle(point.x, point.y, 3.0, Color::from_rgba(185, 255, 197, 255));
        }
    }

    pub fn draw_entities(&self, player: &Entity, enemies: &[Entity], grid: &Grid) {
        let mut entities: Vec<&Entity> = enemies.iter().filter(|e| e.hp > 0).collect();
        if player.hp > 0 {
            entities.push(player);
        }
        entities.sort_by_key(|e| (e.pos.y, e.pos.x));
        for entity in entities {
            let center = self.world_to_screen(entity.pos, grid);
            let scale = Self::row_scale(entity.pos.y, grid.height);
            let radius = self.tile_width * scale * 0.22;
            let base = if entity.is_player {
                Color::from_rgba(83, 222, 115, 255)
            } else {
                Color::from_rgba(222, 74, 70, 255)
            };
            let color = if entity.flash_timer > 0.0 {
                WHITE
            } else {
                base
            };
            draw_ellipse(center.x, center.y, radius * 1.05, radius * 0.78, 0.0, color);
            draw_ellipse(
                center.x - radius * 0.22,
                center.y - radius * 0.2,
                radius * 0.34,
                radius * 0.19,
                0.0,
                Color::from_rgba(255, 255, 255, 75),
            );
            if entity.is_player {
                let label = "AISLINN";
                let width = measure_text(label, None, 12, 1.0).width;
                draw_text(
                    label,
                    center.x - width * 0.5,
                    center.y - radius - 7.0,
                    12.0,
                    Color::from_rgba(225, 255, 226, 255),
                );
            }
            let bar_w = radius * 2.2;
            let bar_h = 4.0_f32.max(radius * 0.16);
            let bar_x = center.x - bar_w * 0.5;
            let bar_y = center.y - radius - 4.0;
            draw_rectangle(
                bar_x,
                bar_y,
                bar_w,
                bar_h,
                Color::from_rgba(22, 25, 28, 230),
            );
            draw_rectangle(
                bar_x,
                bar_y,
                bar_w * entity.hp as f32 / entity.max_hp as f32,
                bar_h,
                if entity.is_player {
                    Color::from_rgba(83, 226, 112, 255)
                } else {
                    Color::from_rgba(244, 88, 77, 255)
                },
            );
        }
    }

    pub fn draw_projectiles(&self, projectiles: &[Projectile], grid: &Grid) {
        for projectile in projectiles {
            let t = (projectile.elapsed / projectile.duration).clamp(0.0, 1.0);
            let start = self.world_to_screen(projectile.from, grid);
            let end = self.world_to_screen(projectile.to, grid);
            let arc = (4.0 * t * (1.0 - t)) * self.tile_width * 0.7;
            let point = start.lerp(end, t) - vec2(0.0, arc);
            draw_circle(point.x, point.y, 6.0, projectile.color);
            draw_circle(point.x, point.y, 2.5, WHITE);
        }
    }
}

pub struct Projectile {
    pub from: Pos,
    pub to: Pos,
    pub color: Color,
    pub elapsed: f32,
    pub duration: f32,
}

impl Projectile {
    pub fn new(from: Pos, to: Pos, color: Color) -> Self {
        Self {
            from,
            to,
            color,
            elapsed: 0.0,
            duration: 0.4,
        }
    }
    pub fn finished(&self) -> bool {
        self.elapsed >= self.duration
    }
}
