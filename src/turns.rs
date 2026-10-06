#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnState {
    PlayerInput,
    Resolving,
    EnemyTurn,
    RoundEnd,
}

pub struct TurnMachine {
    pub state: TurnState,
    pub round: u32,
    enemy_index: usize,
    enemy_count: usize,
}

impl TurnMachine {
    pub fn new() -> Self {
        Self {
            state: TurnState::PlayerInput,
            round: 1,
            enemy_index: 0,
            enemy_count: 0,
        }
    }

    pub fn set_state(&mut self, state: TurnState) {
        self.state = state;
    }

    pub fn start_enemy_turn(&mut self, enemy_count: usize) {
        self.enemy_count = enemy_count;
        self.enemy_index = 0;
        self.state = if enemy_count == 0 {
            TurnState::RoundEnd
        } else {
            TurnState::EnemyTurn
        };
    }

    pub fn current_enemy(&self, len: usize) -> Option<usize> {
        (self.state == TurnState::EnemyTurn && self.enemy_index < self.enemy_count.min(len))
            .then_some(self.enemy_index)
    }

    /// Advances the enemy cursor and reports whether the phase has completed.
    pub fn enemy_action_done(&mut self, len: usize) -> bool {
        self.enemy_index += 1;
        if self.enemy_index >= self.enemy_count.min(len) {
            self.state = TurnState::RoundEnd;
            true
        } else {
            false
        }
    }

    pub fn finish_round(&mut self) {
        self.round += 1;
        self.state = TurnState::PlayerInput;
    }
}
