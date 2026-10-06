use crate::grid::{Grid, Pos};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackKind {
    Melee,
    Ranged,
}

#[derive(Clone, Copy, Debug)]
pub struct Attack {
    pub range: usize,
    pub damage: i32,
    pub cooldown: u8,
    pub cooldown_left: u8,
    pub kind: AttackKind,
}

impl Attack {
    pub const fn new(range: usize, damage: i32, cooldown: u8, kind: AttackKind) -> Self {
        Self {
            range,
            damage,
            cooldown,
            cooldown_left: 0,
            kind,
        }
    }

    pub fn ready(&self) -> bool {
        self.cooldown_left == 0
    }

    pub fn can_hit(&self, from: Pos, to: Pos, grid: &Grid) -> bool {
        from.chebyshev(to) <= self.range && grid.has_los(from, to)
    }

    pub fn tick_cooldown(&mut self) {
        self.cooldown_left = self.cooldown_left.saturating_sub(1);
    }
}

#[derive(Clone, Debug)]
pub struct Entity {
    pub pos: Pos,
    pub hp: i32,
    pub max_hp: i32,
    pub is_player: bool,
    pub attack: Attack,
    pub telegraphing: bool,
    pub flash_timer: f32,
}

impl Entity {
    pub fn player(pos: Pos) -> Self {
        Self {
            pos,
            hp: 12,
            max_hp: 12,
            is_player: true,
            attack: Attack::new(5, 3, 1, AttackKind::Ranged),
            telegraphing: false,
            flash_timer: 0.0,
        }
    }

    pub fn melee_enemy(pos: Pos) -> Self {
        Self {
            pos,
            hp: 7,
            max_hp: 7,
            is_player: false,
            attack: Attack::new(1, 2, 0, AttackKind::Melee),
            telegraphing: false,
            flash_timer: 0.0,
        }
    }

    pub fn ranged_enemy(pos: Pos) -> Self {
        Self {
            pos,
            hp: 6,
            max_hp: 6,
            is_player: false,
            attack: Attack::new(5, 2, 1, AttackKind::Ranged),
            telegraphing: false,
            flash_timer: 0.0,
        }
    }

    pub fn take_damage(&mut self, amount: i32) {
        self.hp = (self.hp - amount).max(0);
        self.flash_timer = 0.22;
    }

    pub fn heal(&mut self, amount: i32) {
        self.hp = (self.hp + amount).min(self.max_hp);
    }
}
