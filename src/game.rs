use macroquad::prelude::*;

use crate::entities::{CombatRole, Entity};
use crate::grid::{ArenaPos, Grid, Pos};
use crate::pathfinding::{ArenaBounds, Obstacle, find_path_to_range};
use crate::render::{Camera, MeleeStrike, Projectile};
use std::collections::VecDeque;

mod ui;

const COMBAT_MOVE_SPEED: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Setup,
    Combat,
    Shop,
    Victory,
    Defeat,
}

impl Phase {
    fn shows_placement_grid(self) -> bool {
        self == Self::Setup
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnitSelection {
    Bench(usize),
    Field(usize),
}

pub(crate) struct Game {
    grid: Grid,
    obstacles: Vec<Obstacle>,
    heroes: Vec<Entity>,
    bench: Vec<Entity>,
    enemies: Vec<Entity>,
    camera: Camera,
    phase: Phase,
    shop_return: Phase,
    selected_unit: Option<UnitSelection>,
    next_actor: usize,
    action_timer: f32,
    projectiles: Vec<Projectile>,
    melee_strikes: Vec<MeleeStrike>,
    message: String,
    message_timer: f32,
}

impl Game {
    pub(crate) fn new() -> Self {
        let mut game = Self {
            grid: Grid::arena(),
            obstacles: vec![Obstacle::new(
                ArenaPos { x: 6.0, y: 4.0 },
                ArenaPos { x: 7.0, y: 8.0 },
            )],
            heroes: Vec::new(),
            bench: Vec::new(),
            enemies: Vec::new(),
            camera: Camera::new(),
            phase: Phase::Setup,
            shop_return: Phase::Setup,
            selected_unit: None,
            next_actor: 0,
            action_timer: 0.0,
            projectiles: Vec::new(),
            melee_strikes: Vec::new(),
            message: String::new(),
            message_timer: 0.0,
        };
        game.reset_scenario();
        game
    }

    fn reset_scenario(&mut self) {
        self.heroes.clear();
        self.bench = vec![
            Entity::aislinn(Pos::new(0, 0)),
            Entity::finella(Pos::new(0, 0)),
        ];
        self.enemies = vec![Entity::enemy(Pos::new(4, 2)), Entity::enemy(Pos::new(9, 2))];
        self.phase = Phase::Setup;
        self.selected_unit = None;
        self.next_actor = 0;
        self.action_timer = 0.0;
        self.projectiles.clear();
        self.melee_strikes.clear();
        self.show_message("Arrange your units, then start the battle.");
    }

    fn show_message(&mut self, text: impl Into<String>) {
        self.message = text.into();
        self.message_timer = 2.4;
    }

    fn occupied(&self, pos: Pos) -> bool {
        self.heroes
            .iter()
            .any(|unit| unit.hp > 0 && unit.placement == pos)
            || self
                .enemies
                .iter()
                .any(|unit| unit.hp > 0 && unit.placement == pos)
    }

    fn can_place_player_at(&self, pos: Pos) -> bool {
        self.grid.is_player_side(pos) && self.grid.is_floor(pos) && !self.occupied(pos)
    }

    fn begin_combat(&mut self) {
        for unit in self.heroes.iter_mut().chain(&mut self.enemies) {
            unit.combat_pos = unit.placement.center();
            unit.movement_path.clear();
        }
        self.phase = Phase::Combat;
        self.selected_unit = None;
        self.next_actor = 0;
    }

    fn handle_setup_input(&mut self) {
        if is_mouse_button_pressed(MouseButton::Left) {
            let mouse = mouse_position();
            let point = vec2(mouse.0, mouse.1);
            let [start, shop] = ui::setup_button_rects();
            if start.contains(point) {
                if self.heroes.is_empty() {
                    self.show_message("Choose at least one unit from the bench first.");
                    return;
                }
                self.begin_combat();
                self.action_timer = 0.55;
                self.show_message("Battle started — your units fight automatically.");
                return;
            }
            if shop.contains(point) {
                self.shop_return = Phase::Setup;
                self.phase = Phase::Shop;
                return;
            }
            if let Some(index) = ui::bench_slot_rects(self.bench.len())
                .iter()
                .position(|rect| rect.contains(point))
            {
                self.selected_unit = Some(UnitSelection::Bench(index));
                self.show_message(format!(
                    "{} selected — place her on your side.",
                    self.bench[index].name
                ));
                return;
            }
            if let Some(pos) = self.camera.screen_to_grid(point, &self.grid) {
                if let Some(index) = self.heroes.iter().position(|hero| hero.placement == pos) {
                    self.selected_unit = Some(UnitSelection::Field(index));
                    self.show_message(format!(
                        "{} selected — place on your side.",
                        self.heroes[index].name
                    ));
                    return;
                }
                if let Some(selection) = self.selected_unit {
                    if self.can_place_player_at(pos) {
                        match selection {
                            UnitSelection::Bench(index) => {
                                let mut unit = self.bench.remove(index);
                                unit.placement = pos;
                                self.heroes.push(unit);
                            }
                            UnitSelection::Field(index) => self.heroes[index].placement = pos,
                        }
                        self.selected_unit = None;
                    } else {
                        self.show_message("Choose an empty tile on your side of the arena.");
                    }
                }
            }
        }
    }

    fn closest_target(from: ArenaPos, targets: &[Entity]) -> Option<usize> {
        targets
            .iter()
            .enumerate()
            .filter(|(_, target)| target.hp > 0)
            .min_by(|(_, first), (_, second)| {
                from.distance(first.combat_pos)
                    .total_cmp(&from.distance(second.combat_pos))
            })
            .map(|(index, _)| index)
    }

    #[allow(clippy::cast_precision_loss)]
    fn arena_bounds(&self) -> ArenaBounds {
        ArenaBounds {
            min: ArenaPos { x: 0.5, y: 0.5 },
            max: ArenaPos {
                x: self.grid.width as f32 - 0.5,
                y: self.grid.height as f32 - 0.5,
            },
        }
    }

    fn advance_movement(&mut self, dt: f32) {
        let max_distance = COMBAT_MOVE_SPEED * dt;
        for unit in self.heroes.iter_mut().chain(&mut self.enemies) {
            if unit.hp <= 0 {
                unit.movement_path.clear();
                continue;
            }

            if let Some(waypoint) = unit.movement_path.front().copied() {
                unit.combat_pos = unit.combat_pos.move_toward(waypoint, max_distance);
                if unit.combat_pos == waypoint {
                    unit.movement_path.pop_front();
                }
            }
        }
    }

    fn battle_result(&self) -> Option<Phase> {
        battle_result(&self.heroes, &self.enemies)
    }

    fn act(&mut self, actor_index: usize) {
        let hero_count = self.heroes.len();
        let (actor_pos, actor_is_hero, actor_role) = if actor_index < hero_count {
            let actor = &self.heroes[actor_index];
            (actor.combat_pos, true, actor.role)
        } else {
            let actor = &self.enemies[actor_index - hero_count];
            (actor.combat_pos, false, actor.role)
        };

        let target_index = if actor_is_hero {
            Self::closest_target(actor_pos, &self.enemies)
        } else {
            Self::closest_target(actor_pos, &self.heroes)
        };
        let Some(target_index) = target_index else {
            return;
        };

        let (target_pos, can_attack, attack_ready, damage, actor_name, attack_range) =
            if actor_is_hero {
                let actor = &self.heroes[actor_index];
                let target = &self.enemies[target_index];
                (
                    target.combat_pos,
                    actor.attack.can_hit(actor.combat_pos, target.combat_pos),
                    actor.attack.ready(),
                    actor.attack.damage,
                    actor.name,
                    actor.attack.range_distance(),
                )
            } else {
                let actor = &self.enemies[actor_index - hero_count];
                let target = &self.heroes[target_index];
                (
                    target.combat_pos,
                    actor.attack.can_hit(actor.combat_pos, target.combat_pos),
                    actor.attack.ready(),
                    actor.attack.damage,
                    actor.name,
                    actor.attack.range_distance(),
                )
            };

        if can_attack && attack_ready {
            if actor_is_hero {
                self.heroes[actor_index].movement_path.clear();
            } else {
                self.enemies[actor_index - hero_count].movement_path.clear();
            }
            if actor_is_hero {
                self.enemies[target_index].take_damage(damage);
                self.heroes[actor_index].attack.cooldown_left =
                    self.heroes[actor_index].attack.cooldown;
                self.show_message(format!("{actor_name} hits for {damage} damage."));
            } else {
                self.heroes[target_index].take_damage(damage);
                let enemy_index = actor_index - hero_count;
                self.enemies[enemy_index].attack.cooldown_left =
                    self.enemies[enemy_index].attack.cooldown;
                self.show_message(format!("{actor_name} hits for {damage} damage."));
            }
            let attack_color = if actor_is_hero {
                Color::from_rgba(144, 255, 169, 255)
            } else {
                Color::from_rgba(255, 120, 118, 255)
            };
            if actor_role == CombatRole::Melee {
                self.melee_strikes
                    .push(MeleeStrike::new(actor_pos, target_pos, attack_color));
            } else {
                self.projectiles
                    .push(Projectile::new(actor_pos, target_pos, attack_color));
            }
        } else if !can_attack {
            let path = find_path_to_range(
                actor_pos,
                target_pos,
                actor_role,
                attack_range,
                self.arena_bounds(),
                &self.obstacles,
            )
            .unwrap_or_default();
            if actor_is_hero {
                self.heroes[actor_index].movement_path = VecDeque::from(path);
            } else {
                self.enemies[actor_index - hero_count].movement_path = VecDeque::from(path);
            }
        } else if actor_is_hero {
            self.heroes[actor_index].movement_path.clear();
            self.heroes[actor_index].attack.tick_cooldown();
        } else {
            self.enemies[actor_index - hero_count].movement_path.clear();
            self.enemies[actor_index - hero_count]
                .attack
                .tick_cooldown();
        }
    }

    fn update_combat(&mut self, dt: f32) {
        self.advance_movement(dt);
        self.action_timer -= dt;
        if self.action_timer > 0.0 {
            return;
        }
        if let Some(result) = self.battle_result() {
            self.phase = result;
            self.show_message(match result {
                Phase::Victory => "Victory! The enemy team is defeated.",
                Phase::Defeat => "Defeat — your team has fallen.",
                _ => unreachable!(),
            });
            return;
        }

        let actor_count = self.heroes.len() + self.enemies.len();
        for _ in 0..actor_count {
            let actor_index = self.next_actor;
            self.next_actor = (self.next_actor + 1) % actor_count;
            let is_alive = if actor_index < self.heroes.len() {
                self.heroes[actor_index].hp > 0
            } else {
                self.enemies[actor_index - self.heroes.len()].hp > 0
            };
            if is_alive {
                self.act(actor_index);
                break;
            }
        }
        self.action_timer = 0.35;
        if let Some(result) = self.battle_result() {
            self.phase = result;
            self.show_message(match result {
                Phase::Victory => "Victory! The enemy team is defeated.",
                Phase::Defeat => "Defeat — your team has fallen.",
                _ => unreachable!(),
            });
        }
    }

    fn update_attack_effects(&mut self, dt: f32) {
        for projectile in &mut self.projectiles {
            projectile.elapsed += dt;
        }
        self.projectiles.retain(|projectile| !projectile.finished());
        for strike in &mut self.melee_strikes {
            strike.elapsed += dt;
        }
        self.melee_strikes.retain(|strike| !strike.finished());
    }

    pub(crate) fn update(&mut self, dt: f32) {
        self.camera.update();
        self.message_timer = (self.message_timer - dt).max(0.0);
        for hero in &mut self.heroes {
            hero.flash_timer = (hero.flash_timer - dt).max(0.0);
        }
        for enemy in &mut self.enemies {
            enemy.flash_timer = (enemy.flash_timer - dt).max(0.0);
        }
        self.update_attack_effects(dt);

        match self.phase {
            Phase::Setup => self.handle_setup_input(),
            Phase::Combat => self.update_combat(dt),
            Phase::Shop => {
                if is_key_pressed(KeyCode::Escape)
                    || (is_mouse_button_pressed(MouseButton::Left)
                        && ui::shop_back_button()
                            .contains(vec2(mouse_position().0, mouse_position().1)))
                {
                    self.phase = self.shop_return;
                }
            }
            Phase::Victory | Phase::Defeat => {
                if is_mouse_button_pressed(MouseButton::Left) {
                    let mouse = mouse_position();
                    let point = vec2(mouse.0, mouse.1);
                    let [shop, next] = ui::result_button_rects();
                    if shop.contains(point) {
                        self.shop_return = self.phase;
                        self.phase = Phase::Shop;
                        return;
                    }
                    if next.contains(point) {
                        self.reset_scenario();
                    }
                }
            }
        }
    }

    pub(crate) fn draw(&self) {
        clear_background(Color::from_rgba(19, 23, 30, 255));
        if self.phase == Phase::Shop {
            ui::draw_shop_screen();
            return;
        }
        if self.phase.shows_placement_grid() {
            self.camera.draw_grid(&self.grid);
        } else {
            self.camera.draw_arena(&self.grid);
            self.camera.draw_obstacles(&self.obstacles, &self.grid);
        }
        if self.phase == Phase::Setup
            && let Some(UnitSelection::Field(index)) = self.selected_unit
        {
            let rect = self
                .camera
                .tile_rect(self.heroes[index].placement, &self.grid);
            draw_rectangle_lines(
                rect.x - 2.0,
                rect.y - 2.0,
                rect.w + 4.0,
                rect.h + 4.0,
                3.0,
                Color::from_rgba(255, 232, 157, 255),
            );
        }
        // Both heroes share the existing procedural character rendering.
        self.camera.draw_entities(
            &self.heroes,
            &self.enemies,
            &self.grid,
            self.phase != Phase::Setup,
        );
        self.camera.draw_projectiles(&self.projectiles, &self.grid);
        self.camera
            .draw_melee_strikes(&self.melee_strikes, &self.grid);
        ui::draw_hud(self);
    }
}

fn battle_result(heroes: &[Entity], enemies: &[Entity]) -> Option<Phase> {
    if heroes.iter().all(|unit| unit.hp <= 0) {
        Some(Phase::Defeat)
    } else if enemies.iter().all(|unit| unit.hp <= 0) {
        Some(Phase::Victory)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_grid_is_visible_only_during_setup() {
        assert!(Phase::Setup.shows_placement_grid());
        assert!(!Phase::Combat.shows_placement_grid());
        assert!(!Phase::Shop.shows_placement_grid());
        assert!(!Phase::Victory.shows_placement_grid());
        assert!(!Phase::Defeat.shows_placement_grid());
    }

    #[test]
    fn player_can_place_only_on_empty_bottom_half_tiles() {
        let mut game = Game::new();
        let bottom_tile = Pos::new(2, 6);

        assert!(game.can_place_player_at(bottom_tile));
        assert!(!game.can_place_player_at(Pos::new(2, 5)));
        assert!(!game.can_place_player_at(Pos::new(14, 6)));

        game.heroes.push(Entity::aislinn(bottom_tile));
        assert!(!game.can_place_player_at(bottom_tile));
    }

    #[test]
    fn default_enemies_start_in_the_upper_half() {
        let game = Game::new();

        assert!(
            game.enemies
                .iter()
                .all(|enemy| enemy.placement.y < game.grid.height / 2)
        );
    }

    #[test]
    fn starting_combat_copies_selected_placement_centers() {
        let mut game = Game::new();
        game.heroes = vec![Entity::aislinn(Pos::new(2, 8))];
        game.enemies = vec![Entity::enemy(Pos::new(10, 2))];
        game.heroes[0].combat_pos = ArenaPos { x: 90.0, y: 90.0 };
        game.begin_combat();

        assert_eq!(game.heroes[0].combat_pos, Pos::new(2, 8).center());
        assert_eq!(game.enemies[0].combat_pos, Pos::new(10, 2).center());
        assert!(game.heroes[0].combat_pos.y > game.enemies[0].combat_pos.y);
        assert_eq!(game.phase, Phase::Combat);
    }

    #[test]
    fn combat_movement_advances_between_tile_centers_over_time() {
        let mut game = Game::new();
        let mut hero = Entity::aislinn(Pos::new(1, 1));
        hero.combat_pos = ArenaPos { x: 1.5, y: 1.5 };
        hero.movement_path.push_back(ArenaPos { x: 5.5, y: 1.5 });
        game.heroes.push(hero);

        game.advance_movement(0.1);

        let position = game.heroes[0].combat_pos;
        assert!(position.x > 1.5 && position.x < 2.5);
        assert_eq!(position.y, 1.5);
    }

    #[test]
    fn finella_uses_world_space_pathfinding_around_the_test_obstacle() {
        let mut game = Game::new();
        game.heroes = vec![Entity::finella(Pos::new(3, 7))];
        game.enemies = vec![Entity::enemy(Pos::new(10, 6))];
        game.heroes[0].combat_pos = Pos::new(3, 7).center();
        game.enemies[0].combat_pos = Pos::new(10, 6).center();

        game.act(0);

        assert!(game.heroes[0].movement_path.len() >= 3);
        assert!(
            game.heroes[0]
                .movement_path
                .iter()
                .any(|point| point.y <= 3.75 || point.y >= 8.25)
        );
        assert!(
            game.heroes[0]
                .movement_path
                .back()
                .unwrap()
                .distance(game.enemies[0].combat_pos)
                <= 1.0
        );
    }

    #[test]
    fn unreachable_target_does_not_move_fighter_through_blocker() {
        let mut game = Game::new();
        game.heroes = vec![Entity::aislinn(Pos::new(2, 5))];
        game.enemies = vec![Entity::enemy(Pos::new(10, 5))];
        game.heroes[0].combat_pos = Pos::new(2, 5).center();
        game.enemies[0].combat_pos = Pos::new(10, 5).center();
        game.obstacles = vec![Obstacle::new(
            ArenaPos { x: 6.0, y: 0.0 },
            ArenaPos { x: 7.0, y: 12.0 },
        )];
        let start = game.heroes[0].combat_pos;

        game.act(0);
        game.advance_movement(1.0);

        assert!(game.heroes[0].movement_path.is_empty());
        assert_eq!(game.heroes[0].combat_pos, start);
        assert!(game.projectiles.is_empty());
    }

    #[test]
    fn dead_target_is_replaced_by_a_living_target_on_next_action() {
        let mut game = Game::new();
        game.heroes = vec![Entity::finella(Pos::new(2, 5))];
        game.enemies = vec![
            Entity::enemy(Pos::new(8, 5)),
            Entity::enemy(Pos::new(10, 8)),
        ];
        game.heroes[0].combat_pos = Pos::new(2, 5).center();
        game.enemies[0].combat_pos = Pos::new(8, 5).center();
        game.enemies[0].hp = 0;
        game.enemies[1].combat_pos = Pos::new(10, 8).center();
        game.heroes[0]
            .movement_path
            .push_back(ArenaPos { x: 8.5, y: 5.5 });

        game.act(0);

        let next_target = game.enemies[1].combat_pos;
        let planned_position = *game.heroes[0]
            .movement_path
            .back()
            .expect("a route to the living target should be planned");
        assert!(planned_position.distance(next_target) <= 1.0);
        assert!(planned_position.distance(game.enemies[0].combat_pos) > 1.0);
    }

    #[test]
    fn projectile_uses_continuous_combat_positions() {
        let mut game = Game::new();
        game.heroes = vec![Entity::aislinn(Pos::new(1, 1))];
        game.enemies = vec![Entity::enemy(Pos::new(3, 1))];
        let from = ArenaPos { x: 1.8, y: 1.35 };
        let to = ArenaPos { x: 3.2, y: 1.65 };
        game.heroes[0].combat_pos = from;
        game.enemies[0].combat_pos = to;
        game.heroes[0]
            .movement_path
            .push_back(ArenaPos { x: 5.5, y: 5.5 });

        game.act(0);

        assert_eq!(game.projectiles.len(), 1);
        assert_eq!(game.projectiles[0].from, from);
        assert_eq!(game.projectiles[0].to, to);
        assert!(game.melee_strikes.is_empty());
        assert!(game.heroes[0].movement_path.is_empty());
    }

    #[test]
    fn finella_melee_hit_damages_target_without_projectile() {
        let mut game = Game::new();
        game.heroes = vec![Entity::finella(Pos::new(1, 1))];
        game.enemies = vec![Entity::enemy(Pos::new(2, 1))];
        let from = ArenaPos { x: 1.7, y: 1.45 };
        let to = ArenaPos { x: 2.4, y: 1.55 };
        game.heroes[0].combat_pos = from;
        game.enemies[0].combat_pos = to;

        game.act(0);

        assert_eq!(game.enemies[0].hp, 5);
        assert!(game.projectiles.is_empty());
        assert_eq!(game.melee_strikes.len(), 1);
        assert_eq!(game.melee_strikes[0].from, from);
        assert_eq!(game.melee_strikes[0].to, to);
    }

    #[test]
    fn melee_strike_expires_after_its_duration() {
        let mut game = Game::new();
        game.melee_strikes.push(MeleeStrike::new(
            ArenaPos { x: 1.5, y: 1.5 },
            ArenaPos { x: 2.5, y: 1.5 },
            WHITE,
        ));
        let duration = game.melee_strikes[0].duration;

        game.update_attack_effects(duration - 0.01);
        assert_eq!(game.melee_strikes.len(), 1);

        game.update_attack_effects(0.01);
        assert!(game.melee_strikes.is_empty());
    }

    #[test]
    fn fight_continues_while_each_side_has_a_living_unit() {
        let heroes = [
            Entity::aislinn(Pos::new(1, 1)),
            Entity::finella(Pos::new(2, 1)),
        ];
        let enemies = [
            Entity::enemy(Pos::new(10, 1)),
            Entity::enemy(Pos::new(11, 1)),
        ];
        assert_eq!(battle_result(&heroes, &enemies), None);
    }

    #[test]
    fn losing_the_last_hero_ends_the_fight_as_a_defeat() {
        let mut heroes = [
            Entity::aislinn(Pos::new(1, 1)),
            Entity::finella(Pos::new(2, 1)),
        ];
        heroes[0].hp = 0;
        heroes[1].hp = 0;
        let enemies = [Entity::enemy(Pos::new(10, 1))];
        assert_eq!(battle_result(&heroes, &enemies), Some(Phase::Defeat));
    }

    #[test]
    fn defeating_the_last_enemy_ends_the_fight_as_a_victory() {
        let heroes = [Entity::aislinn(Pos::new(1, 1))];
        let mut enemies = [
            Entity::enemy(Pos::new(10, 1)),
            Entity::enemy(Pos::new(11, 1)),
        ];
        enemies[0].hp = 0;
        enemies[1].hp = 0;
        assert_eq!(battle_result(&heroes, &enemies), Some(Phase::Victory));
    }

    #[test]
    fn default_automatic_battle_with_melee_and_ranged_reaches_a_result() {
        let mut game = Game::new();
        game.heroes = std::mem::take(&mut game.bench);
        game.heroes[0].placement = Pos::new(2, 8);
        game.heroes[1].placement = Pos::new(3, 9);
        game.begin_combat();
        assert!(
            game.heroes
                .iter()
                .all(|hero| game.grid.is_player_side(hero.placement))
        );
        assert!(
            game.enemies
                .iter()
                .all(|enemy| enemy.placement.y < game.grid.height / 2)
        );
        let actor_count = game.heroes.len() + game.enemies.len();
        for _ in 0..512 {
            for actor_index in 0..actor_count {
                if game.battle_result().is_some() {
                    break;
                }
                let actor_alive = if actor_index < game.heroes.len() {
                    game.heroes[actor_index].hp > 0
                } else {
                    game.enemies[actor_index - game.heroes.len()].hp > 0
                };
                if actor_alive {
                    game.act(actor_index);
                }
                game.advance_movement(0.35);
            }
            if game.battle_result().is_some() {
                break;
            }
        }
        assert_eq!(game.battle_result(), Some(Phase::Victory));
    }
}
