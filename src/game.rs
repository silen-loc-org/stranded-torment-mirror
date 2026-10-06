use macroquad::prelude::*;

use crate::entities::{AttackKind, Entity};
use crate::grid::{Grid, Pos};
use crate::render::{Camera, Projectile};
use crate::turns::{TurnMachine, TurnState};

mod ui;

pub(crate) struct Game {
    grid: Grid,
    player: Entity,
    enemies: Vec<Entity>,
    turns: TurnMachine,
    camera: Camera,
    aiming: bool,
    moving: bool,
    dash_icon: Texture2D,
    spell_icon: Texture2D,
    projectiles: Vec<Projectile>,
    state_timer: f32,
    resume_after_resolve: TurnState,
    over: bool,
    message: String,
    message_timer: f32,
}

impl Game {
    pub(crate) fn new(dash_icon: Texture2D, spell_icon: Texture2D) -> Self {
        Self {
            grid: Grid::demo(),
            player: Entity::player(Pos::new(2, 2)),
            enemies: vec![
                Entity::melee_enemy(Pos::new(10, 8)),
                Entity::ranged_enemy(Pos::new(11, 3)),
            ],
            turns: TurnMachine::new(),
            camera: Camera::new(),
            aiming: false,
            moving: false,
            dash_icon,
            spell_icon,
            projectiles: Vec::new(),
            state_timer: 0.0,
            resume_after_resolve: TurnState::EnemyTurn,
            over: false,
            message: "Aislinn is ready. Find a clear shot.".to_owned(),
            message_timer: 3.0,
        }
    }

    fn occupied(&self, pos: Pos) -> bool {
        (self.player.hp > 0 && self.player.pos == pos)
            || self.enemies.iter().any(|e| e.hp > 0 && e.pos == pos)
    }

    fn show_message(&mut self, text: impl Into<String>) {
        self.message = text.into();
        self.message_timer = 2.0;
    }

    fn player_action_finished(&mut self) {
        self.aiming = false;
        self.moving = false;
        self.turns.start_enemy_turn(self.enemies.len());
        self.state_timer = 0.0;
    }

    fn begin_resolving(&mut self, projectile: Projectile, resume: TurnState) {
        self.projectiles.push(projectile);
        self.resume_after_resolve = resume;
        self.turns.set_state(TurnState::Resolving);
    }

    fn try_player_shot(&mut self, target: Pos) {
        let Some(index) = self
            .enemies
            .iter()
            .position(|e| e.hp > 0 && e.pos == target)
        else {
            return;
        };
        if !self.player.attack.ready() {
            self.show_message("Aislinn's spell is still recharging.");
            return;
        }
        if !self
            .player
            .attack
            .can_hit(self.player.pos, target, &self.grid)
        {
            self.show_message("That target is out of range or behind a wall.");
            return;
        }

        let damage = self.player.attack.damage;
        self.enemies[index].take_damage(damage);
        self.player.attack.cooldown_left = self.player.attack.cooldown;
        self.show_message(format!("Aislinn hits for {damage} damage."));
        let projectile = Projectile::new(
            self.player.pos,
            target,
            Color::from_rgba(130, 255, 150, 255),
        );
        self.player_action_finished();
        self.begin_resolving(projectile, TurnState::EnemyTurn);
    }

    fn movement_targets(&self) -> Vec<Pos> {
        self.grid
            .reachable_within(self.player.pos, 3, |pos| self.occupied(pos))
    }

    fn movement_path(&self) -> Vec<Pos> {
        let mouse = mouse_position();
        self.camera
            .screen_to_grid(vec2(mouse.0, mouse.1), &self.grid)
            .and_then(|target| {
                self.grid
                    .path_within(self.player.pos, target, 3, |pos| self.occupied(pos))
            })
            .unwrap_or_default()
    }

    fn try_player_dash(&mut self, target: Pos) {
        let path = self
            .grid
            .path_within(self.player.pos, target, 3, |pos| self.occupied(pos));
        if let Some(destination) = path.and_then(|path| path.last().copied()) {
            self.player.pos = destination;
            self.show_message("Aislinn dashes.");
            self.player_action_finished();
        } else {
            self.show_message("Choose a highlighted tile within Dash range.");
        }
    }

    fn handle_player_input(&mut self) {
        if self.over || self.player.hp <= 0 {
            self.over = true;
            return;
        }

        let clicked = is_mouse_button_pressed(MouseButton::Left);
        if clicked {
            let mouse = mouse_position();
            let point = vec2(mouse.0, mouse.1);
            let [dash_button, spell_button, end_button] = ui::skill_button_rects();
            if dash_button.contains(point) {
                self.moving = !self.moving;
                self.aiming = false;
                return;
            }
            if spell_button.contains(point) {
                self.aiming = !self.aiming;
                self.moving = false;
                return;
            }
            if end_button.contains(point) {
                self.player_action_finished();
                self.show_message("Aislinn waits.");
                return;
            }
        }

        // Keyboard controls remain as optional shortcuts; movement itself is mouse-only.
        if is_key_pressed(KeyCode::R) {
            self.aiming = !self.aiming;
            self.moving = false;
        }
        if is_key_pressed(KeyCode::Space) {
            self.player_action_finished();
            self.show_message("Aislinn waits.");
            return;
        }

        if clicked {
            let mouse = mouse_position();
            if let Some(target) = self
                .camera
                .screen_to_grid(vec2(mouse.0, mouse.1), &self.grid)
            {
                if !self.aiming && target == self.player.pos {
                    self.moving = true;
                    self.show_message("Dash selected — choose a highlighted destination.");
                    return;
                }
                if self.aiming {
                    self.try_player_shot(target);
                } else if self.moving {
                    self.try_player_dash(target);
                }
            }
        }
    }

    fn update_enemy_turn(&mut self, dt: f32) {
        self.state_timer -= dt;
        if self.state_timer > 0.0 {
            return;
        }
        let Some(enemy_index) = self.turns.current_enemy(self.enemies.len()) else {
            self.turns.set_state(TurnState::RoundEnd);
            self.state_timer = 0.0;
            return;
        };
        if self.player.hp <= 0 {
            self.over = true;
            return;
        }
        if self.enemies[enemy_index].hp <= 0 {
            let phase_done = self.turns.enemy_action_done(self.enemies.len());
            self.state_timer = 0.1;
            if phase_done {
                self.state_timer = 0.45;
            }
            return;
        }

        let mut shot = None;
        let enemy_pos = self.enemies[enemy_index].pos;
        match self.enemies[enemy_index].attack.kind {
            AttackKind::Melee => {
                if self.enemies[enemy_index]
                    .attack
                    .can_hit(enemy_pos, self.player.pos, &self.grid)
                    && self.enemies[enemy_index].attack.ready()
                {
                    let damage = self.enemies[enemy_index].attack.damage;
                    self.player.take_damage(damage);
                    self.enemies[enemy_index].attack.cooldown_left =
                        self.enemies[enemy_index].attack.cooldown;
                    self.show_message(format!("Aislinn takes {damage} melee damage."));
                } else {
                    let next_step = self.grid.next_step_toward(enemy_pos, self.player.pos, |p| {
                        p != self.player.pos && self.occupied(p)
                    });
                    if let Some(next) = next_step {
                        self.enemies[enemy_index].pos = next;
                    }
                }
            }
            AttackKind::Ranged => {
                let can_see = self.enemies[enemy_index].attack.can_hit(
                    enemy_pos,
                    self.player.pos,
                    &self.grid,
                );
                if can_see && self.enemies[enemy_index].attack.ready() {
                    if self.enemies[enemy_index].telegraphing {
                        let damage = self.enemies[enemy_index].attack.damage;
                        self.player.take_damage(damage);
                        self.enemies[enemy_index].attack.cooldown_left =
                            self.enemies[enemy_index].attack.cooldown;
                        self.enemies[enemy_index].telegraphing = false;
                        self.show_message(format!("Aislinn takes {damage} ranged damage."));
                        shot = Some(Projectile::new(
                            enemy_pos,
                            self.player.pos,
                            Color::from_rgba(255, 105, 105, 255),
                        ));
                    } else {
                        self.enemies[enemy_index].telegraphing = true;
                        self.show_message("A ranged enemy is taking aim — move behind cover!");
                    }
                } else {
                    self.enemies[enemy_index].telegraphing = false;
                    if !can_see
                        && let Some(next) =
                            self.grid.next_step_toward(enemy_pos, self.player.pos, |p| {
                                p != self.player.pos && self.occupied(p)
                            })
                    {
                        self.enemies[enemy_index].pos = next;
                    }
                }
            }
        }

        let phase_done = self.turns.enemy_action_done(self.enemies.len());
        self.state_timer = 0.28;
        if let Some(projectile) = shot {
            self.begin_resolving(
                projectile,
                if phase_done {
                    TurnState::RoundEnd
                } else {
                    TurnState::EnemyTurn
                },
            );
        } else if phase_done {
            self.turns.set_state(TurnState::RoundEnd);
            self.state_timer = 0.45;
        }
    }

    pub(crate) fn update(&mut self, dt: f32) {
        self.camera.update();
        self.player.flash_timer = (self.player.flash_timer - dt).max(0.0);
        for enemy in &mut self.enemies {
            enemy.flash_timer = (enemy.flash_timer - dt).max(0.0);
        }
        self.message_timer = (self.message_timer - dt).max(0.0);
        for projectile in &mut self.projectiles {
            projectile.elapsed += dt;
        }
        self.projectiles.retain(|p| !p.finished());

        match self.turns.state {
            TurnState::PlayerInput => self.handle_player_input(),
            TurnState::Resolving => {
                if self.projectiles.is_empty() {
                    self.turns.set_state(self.resume_after_resolve);
                    if self.resume_after_resolve == TurnState::RoundEnd {
                        self.state_timer = 0.45;
                    }
                }
            }
            TurnState::EnemyTurn => self.update_enemy_turn(dt),
            TurnState::RoundEnd => {
                self.state_timer -= dt;
                if self.state_timer <= 0.0 {
                    self.player.attack.tick_cooldown();
                    self.player.heal(1);
                    for enemy in &mut self.enemies {
                        enemy.attack.tick_cooldown();
                    }
                    self.turns.finish_round();
                    self.show_message(format!(
                        "Round {} — Aislinn recovers 1 HP.",
                        self.turns.round
                    ));
                }
            }
        }
        if self.player.hp <= 0 {
            self.over = true;
        }
    }

    pub(crate) fn draw(&self) {
        clear_background(Color::from_rgba(18, 24, 31, 255));
        let movement_targets = self.moving.then(|| self.movement_targets());
        let movement_path = if self.moving {
            self.movement_path()
        } else {
            Vec::new()
        };
        self.camera.draw_grid(
            &self.grid,
            self.aiming.then_some((&self.player, &self.enemies)),
            movement_targets.as_deref(),
        );
        self.camera
            .draw_movement_path(self.player.pos, &movement_path, &self.grid);
        self.camera
            .draw_telegraphs(&self.enemies, self.player.pos, &self.grid);
        self.camera
            .draw_entities(&self.player, &self.enemies, &self.grid);
        self.camera.draw_projectiles(&self.projectiles, &self.grid);
        ui::draw_hud(self);
    }
}
