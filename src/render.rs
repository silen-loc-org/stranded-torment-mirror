// Screen-space projection intentionally converts discrete game values to floats.
#![allow(clippy::cast_precision_loss)]

use macroquad::prelude::*;

use crate::entities::Entity;
use crate::grid::{ArenaPos, Grid, Pos, Tile};
use crate::pathfinding::Obstacle;

const TILT: f32 = 0.55;
const DEPTH_FACTOR: f32 = 0.025;

pub struct Camera {
    tile_width: f32,
    tile_height: f32,
    top_y: f32,
    viewport_width: f32,
    viewport_height: f32,
}

impl Camera {
    pub fn new() -> Self {
        Self {
            tile_width: 48.0,
            tile_height: 26.4,
            top_y: 100.0,
            viewport_width: 0.0,
            viewport_height: 0.0,
        }
    }

    pub fn update(&mut self) {
        self.set_viewport(screen_width(), screen_height());
    }

    fn set_viewport(&mut self, width: f32, height: f32) {
        self.viewport_width = width;
        self.viewport_height = height;
        let fit_x = (width - 100.0) / 14.0;
        let fit_y = (height - 205.0) / (12.0 * TILT);
        self.tile_width = fit_x.min(fit_y).clamp(28.0, 62.0);
        self.tile_height = self.tile_width * TILT;
        let total_h = self.tile_height * 11.5;
        self.top_y = ((height - total_h) * 0.5 + 35.0).max(115.0);
    }

    fn row_scale(y: usize, height: usize) -> f32 {
        1.0 / (1.0 + (height - 1 - y) as f32 * DEPTH_FACTOR)
    }

    fn row_center_y(&self, y: usize, grid: &Grid) -> f32 {
        let mut value = self.viewport_height - self.top_y;
        for row in (y + 1)..grid.height {
            value -= self.tile_height
                * (Self::row_scale(row, grid.height) + Self::row_scale(row - 1, grid.height))
                * 0.5;
        }
        value - self.tile_height * Self::row_scale(y, grid.height) * 0.5
    }

    fn row_scale_at(y: f32, height: usize) -> f32 {
        1.0 / (1.0 + (height as f32 - 1.0 - y) * DEPTH_FACTOR)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn row_screen_center(&self, row: f32, grid: &Grid) -> f32 {
        let last = (grid.height - 1) as f32;
        let row = row.clamp(0.0, last);
        let lower = row.floor() as usize;
        let upper = (lower + 1).min(grid.height - 1);
        let fraction = row - lower as f32;
        let lower_center = self.row_center_y(lower, grid)
            + self.tile_height * Self::row_scale(lower, grid.height) * 0.58;
        let upper_center = self.row_center_y(upper, grid)
            + self.tile_height * Self::row_scale(upper, grid.height) * 0.58;
        lower_center + (upper_center - lower_center) * fraction
    }

    pub fn tile_rect(&self, pos: Pos, grid: &Grid) -> Rect {
        let scale = Self::row_scale(pos.y, grid.height);
        let w = self.tile_width * scale;
        let h = self.tile_height * scale;
        let x = (self.viewport_width - grid.width as f32 * w) * 0.5 + pos.x as f32 * w;
        Rect::new(x, self.row_center_y(pos.y, grid), w, h)
    }

    pub fn arena_to_screen(&self, pos: ArenaPos, grid: &Grid) -> Vec2 {
        let row = (pos.y - 0.5).clamp(0.0, (grid.height - 1) as f32);
        let scale = Self::row_scale_at(row, grid.height);
        let tile_width = self.tile_width * scale;
        let left = (self.viewport_width - grid.width as f32 * tile_width) * 0.5;
        vec2(left + pos.x * tile_width, self.row_screen_center(row, grid))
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

    pub fn draw_grid(&self, grid: &Grid) {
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
                    let (a, b) = if pos.y < grid.height / 2 {
                        ((83, 56, 62), (76, 51, 59))
                    } else {
                        ((48, 77, 68), (45, 71, 63))
                    };
                    if (pos.x + pos.y) % 2 == 0 {
                        Color::from_rgba(a.0, a.1, a.2, 255)
                    } else {
                        Color::from_rgba(b.0, b.1, b.2, 255)
                    }
                }
                Some(Tile::Wall) => Color::from_rgba(108, 117, 116, 255),
                None => BLACK,
            };
            // Fill edge-to-edge so cells meet without an inset border.
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, tile_color);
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
    }

    fn arena_corners(&self, grid: &Grid) -> Option<[Vec2; 4]> {
        if grid.width == 0 || grid.height == 0 {
            return None;
        }

        let top_left = self.tile_rect(Pos::new(0, 0), grid);
        let top_right = self.tile_rect(Pos::new(grid.width - 1, 0), grid);
        let bottom_left = self.tile_rect(Pos::new(0, grid.height - 1), grid);
        let bottom_right = self.tile_rect(Pos::new(grid.width - 1, grid.height - 1), grid);

        Some([
            vec2(top_left.x, top_left.y),
            vec2(top_right.x + top_right.w, top_right.y),
            vec2(
                bottom_right.x + bottom_right.w,
                bottom_right.y + bottom_right.h,
            ),
            vec2(bottom_left.x, bottom_left.y + bottom_left.h),
        ])
    }

    pub fn draw_arena(&self, grid: &Grid) {
        let Some([p1, p2, p3, p4]) = self.arena_corners(grid) else {
            return;
        };
        let arena_color = Color::from_rgba(60, 67, 61, 255);

        draw_triangle(p1, p2, p3, arena_color);
        draw_triangle(p1, p3, p4, arena_color);
        draw_line(
            p1.x,
            p1.y,
            p2.x,
            p2.y,
            3.0,
            Color::from_rgba(107, 104, 82, 255),
        );
        draw_line(
            p2.x,
            p2.y,
            p3.x,
            p3.y,
            3.0,
            Color::from_rgba(107, 104, 82, 255),
        );
        draw_line(
            p3.x,
            p3.y,
            p4.x,
            p4.y,
            3.0,
            Color::from_rgba(107, 104, 82, 255),
        );
        draw_line(
            p4.x,
            p4.y,
            p1.x,
            p1.y,
            3.0,
            Color::from_rgba(107, 104, 82, 255),
        );
    }

    pub fn draw_obstacles(&self, obstacles: &[Obstacle], grid: &Grid) {
        let height = self.tile_width * 0.28;
        let top = Color::from_rgba(91, 91, 82, 255);
        let front = Color::from_rgba(53, 57, 57, 255);
        let edge = Color::from_rgba(139, 133, 112, 255);

        for obstacle in obstacles {
            let top_left = self.arena_to_screen(obstacle.min, grid);
            let top_right = self.arena_to_screen(
                ArenaPos {
                    x: obstacle.max.x,
                    y: obstacle.min.y,
                },
                grid,
            );
            let bottom_right = self.arena_to_screen(obstacle.max, grid);
            let bottom_left = self.arena_to_screen(
                ArenaPos {
                    x: obstacle.min.x,
                    y: obstacle.max.y,
                },
                grid,
            );
            let lower_right = bottom_right + vec2(0.0, height);
            let lower_left = bottom_left + vec2(0.0, height);

            draw_triangle(bottom_left, bottom_right, lower_right, front);
            draw_triangle(bottom_left, lower_right, lower_left, front);
            draw_triangle(top_left, top_right, bottom_right, top);
            draw_triangle(top_left, bottom_right, bottom_left, top);
            draw_line(top_left.x, top_left.y, top_right.x, top_right.y, 2.0, edge);
            draw_line(
                top_right.x,
                top_right.y,
                bottom_right.x,
                bottom_right.y,
                2.0,
                edge,
            );
            draw_line(
                bottom_right.x,
                bottom_right.y,
                bottom_left.x,
                bottom_left.y,
                2.0,
                edge,
            );
            draw_line(
                bottom_left.x,
                bottom_left.y,
                top_left.x,
                top_left.y,
                2.0,
                edge,
            );
        }
    }

    pub fn draw_entities(
        &self,
        heroes: &[Entity],
        enemies: &[Entity],
        grid: &Grid,
        combat_positions: bool,
    ) {
        let mut entities: Vec<&Entity> = enemies.iter().filter(|e| e.hp > 0).collect();
        entities.extend(heroes.iter().filter(|hero| hero.hp > 0));
        let position = |entity: &Entity| entity.render_position(combat_positions);
        entities.sort_by(|first, second| {
            let first = position(first);
            let second = position(second);
            first
                .y
                .total_cmp(&second.y)
                .then(first.x.total_cmp(&second.x))
        });
        for entity in entities {
            let pos = position(entity);
            let center = self.arena_to_screen(pos, grid);
            let row = (pos.y - 0.5).clamp(0.0, (grid.height - 1) as f32);
            let scale = Self::row_scale_at(row, grid.height);
            let radius = self.tile_width * scale * 0.22;
            let base = if entity.is_player && entity.name == "FINELLA" {
                Color::from_rgba(91, 203, 218, 255)
            } else if entity.is_player {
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
            let width = measure_text(entity.name, None, 12, 1.0).width;
            draw_text(
                entity.name,
                center.x - width * 0.5,
                center.y - radius - 7.0,
                12.0,
                if entity.is_player {
                    Color::from_rgba(225, 255, 226, 255)
                } else {
                    Color::from_rgba(255, 215, 210, 255)
                },
            );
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
            let start = self.arena_to_screen(projectile.from, grid);
            let end = self.arena_to_screen(projectile.to, grid);
            let arc = (4.0 * t * (1.0 - t)) * self.tile_width * 0.7;
            let point = start.lerp(end, t) - vec2(0.0, arc);
            draw_circle(point.x, point.y, 6.0, projectile.color);
            draw_circle(point.x, point.y, 2.5, WHITE);
        }
    }

    pub fn draw_melee_strikes(&self, strikes: &[MeleeStrike], grid: &Grid) {
        for strike in strikes {
            let t = (strike.elapsed / strike.duration).clamp(0.0, 1.0);
            let start = self.arena_to_screen(strike.from, grid);
            let end = self.arena_to_screen(strike.to, grid);
            let mut direction = (end - start).normalize_or_zero();
            if direction.length_squared() == 0.0 {
                direction = vec2(1.0, 0.0);
            }
            let normal = vec2(-direction.y, direction.x);
            let center = start.lerp(end, 0.65);
            let scale = Self::row_scale_at(
                (strike.to.y - 0.5).clamp(0.0, (grid.height - 1) as f32),
                grid.height,
            );
            let half_length = self.tile_width * scale * 0.32;
            let color = Color::new(
                strike.color.r,
                strike.color.g,
                strike.color.b,
                strike.color.a * (1.0 - t),
            );
            let highlight = Color::new(1.0, 0.9, 0.68, color.a * 0.8);
            let slash_axis = (normal - direction * 0.35).normalize_or_zero();
            let slash = slash_axis * half_length;
            draw_line(
                center.x - slash.x,
                center.y - slash.y,
                center.x + slash.x,
                center.y + slash.y,
                4.0 * scale,
                color,
            );
            let echo_offset = direction * half_length * 0.42;
            let echo = slash_axis * half_length * 0.62;
            for side in [-1.0, 1.0] {
                let echo_center = center + echo_offset * side;
                draw_line(
                    echo_center.x - echo.x,
                    echo_center.y - echo.y,
                    echo_center.x + echo.x,
                    echo_center.y + echo.y,
                    2.0 * scale,
                    highlight,
                );
            }
        }
    }
}

pub struct Projectile {
    pub from: ArenaPos,
    pub to: ArenaPos,
    pub color: Color,
    pub elapsed: f32,
    pub duration: f32,
}

impl Projectile {
    pub fn new(from: ArenaPos, to: ArenaPos, color: Color) -> Self {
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

pub struct MeleeStrike {
    pub from: ArenaPos,
    pub to: ArenaPos,
    pub color: Color,
    pub elapsed: f32,
    pub duration: f32,
}

impl MeleeStrike {
    pub fn new(from: ArenaPos, to: ArenaPos, color: Color) -> Self {
        Self {
            from,
            to,
            color,
            elapsed: 0.0,
            duration: 0.24,
        }
    }

    pub fn finished(&self) -> bool {
        self.elapsed >= self.duration
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projected_tile_centers_hit_test_to_their_original_cells() {
        let mut camera = Camera::new();
        camera.set_viewport(1100.0, 760.0);
        let grid = Grid::arena();

        for y in 0..grid.height {
            for x in 0..grid.width {
                let pos = Pos::new(x, y);
                let rect = camera.tile_rect(pos, &grid);
                let center = vec2(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);

                assert_eq!(camera.screen_to_grid(center, &grid), Some(pos));
            }
        }
    }

    #[test]
    fn projected_tiles_use_the_combat_rows_depth_scaling() {
        let mut camera = Camera::new();
        camera.set_viewport(1100.0, 760.0);
        let grid = Grid::arena();
        let far_row = camera.tile_rect(Pos::new(4, 0), &grid);
        let near_row = camera.tile_rect(Pos::new(4, grid.height - 1), &grid);

        assert!(far_row.w < near_row.w);
        assert!(far_row.h < near_row.h);
        assert!(far_row.y < near_row.y);
    }

    #[test]
    fn combat_floor_corners_match_the_outer_setup_tile_bounds() {
        let mut camera = Camera::new();
        camera.set_viewport(1100.0, 760.0);
        let grid = Grid::arena();
        let corners = camera.arena_corners(&grid).expect("arena has a surface");
        let top_left = camera.tile_rect(Pos::new(0, 0), &grid);
        let top_right = camera.tile_rect(Pos::new(grid.width - 1, 0), &grid);
        let bottom_left = camera.tile_rect(Pos::new(0, grid.height - 1), &grid);
        let bottom_right = camera.tile_rect(Pos::new(grid.width - 1, grid.height - 1), &grid);

        assert_eq!(corners[0], vec2(top_left.x, top_left.y));
        assert_eq!(corners[1], vec2(top_right.x + top_right.w, top_right.y));
        assert_eq!(
            corners[2],
            vec2(
                bottom_right.x + bottom_right.w,
                bottom_right.y + bottom_right.h,
            )
        );
        assert_eq!(
            corners[3],
            vec2(bottom_left.x, bottom_left.y + bottom_left.h)
        );
        assert!(corners[0].y < corners[3].y);
    }
}
