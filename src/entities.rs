use crate::grid::{ArenaPos, Pos};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatRole {
    Melee,
    Ranged,
}

#[derive(Clone, Copy, Debug)]
pub struct Attack {
    pub range: usize,
    pub damage: i32,
    pub cooldown: u8,
    pub cooldown_left: u8,
}

impl Attack {
    pub const fn new(range: usize, damage: i32, cooldown: u8) -> Self {
        Self {
            range,
            damage,
            cooldown,
            cooldown_left: 0,
        }
    }

    pub fn ready(&self) -> bool {
        self.cooldown_left == 0
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn range_distance(&self) -> f32 {
        self.range as f32
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn can_hit(&self, from: ArenaPos, to: ArenaPos) -> bool {
        from.distance(to) <= self.range_distance()
    }

    pub fn tick_cooldown(&mut self) {
        self.cooldown_left = self.cooldown_left.saturating_sub(1);
    }
}

#[derive(Clone, Debug)]
pub struct Entity {
    pub name: &'static str,
    pub role: CombatRole,
    pub placement: Pos,
    pub combat_pos: ArenaPos,
    pub movement_path: VecDeque<ArenaPos>,
    pub hp: i32,
    pub max_hp: i32,
    pub is_player: bool,
    pub attack: Attack,
    pub flash_timer: f32,
}

impl Entity {
    pub fn render_position(&self, combat_positions: bool) -> ArenaPos {
        if combat_positions {
            self.combat_pos
        } else {
            self.placement.center()
        }
    }

    pub fn aislinn(pos: Pos) -> Self {
        Self {
            name: "AISLINN",
            role: CombatRole::Ranged,
            placement: pos,
            combat_pos: pos.center(),
            movement_path: VecDeque::new(),
            hp: 12,
            max_hp: 12,
            is_player: true,
            attack: Attack::new(4, 2, 1),
            flash_timer: 0.0,
        }
    }

    pub fn finella(pos: Pos) -> Self {
        Self {
            name: "FINELLA",
            role: CombatRole::Melee,
            placement: pos,
            combat_pos: pos.center(),
            movement_path: VecDeque::new(),
            hp: 13,
            max_hp: 13,
            is_player: true,
            attack: Attack::new(1, 3, 1),
            flash_timer: 0.0,
        }
    }

    pub fn enemy(pos: Pos) -> Self {
        Self {
            name: "SHADE",
            role: CombatRole::Melee,
            placement: pos,
            combat_pos: pos.center(),
            movement_path: VecDeque::new(),
            hp: 8,
            max_hp: 8,
            is_player: false,
            attack: Attack::new(1, 2, 1),
            flash_timer: 0.0,
        }
    }

    pub fn take_damage(&mut self, amount: i32) {
        self.hp = (self.hp - amount).max(0);
        self.flash_timer = 0.22;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aislinn_is_ranged_and_finella_is_melee() {
        assert_eq!(Entity::aislinn(Pos::new(0, 0)).role, CombatRole::Ranged);
        assert_eq!(Entity::finella(Pos::new(0, 0)).role, CombatRole::Melee);
        assert_eq!(Entity::enemy(Pos::new(0, 0)).role, CombatRole::Melee);
    }

    #[test]
    fn attack_range_uses_euclidean_distance() {
        let attack = Attack::new(4, 1, 1);
        let start = ArenaPos { x: 0.0, y: 0.0 };

        assert!(attack.can_hit(start, ArenaPos { x: 0.0, y: 4.0 }));
        assert!(!attack.can_hit(start, ArenaPos { x: 4.0, y: 4.0 }));
    }

    #[test]
    fn rendering_uses_tile_centers_in_setup_and_continuous_positions_in_combat() {
        let mut unit = Entity::aislinn(Pos::new(2, 3));
        let combat_position = ArenaPos { x: 2.8, y: 3.15 };
        unit.combat_pos = combat_position;

        assert_eq!(unit.render_position(false), Pos::new(2, 3).center());
        assert_eq!(unit.render_position(true), combat_position);
    }
}
