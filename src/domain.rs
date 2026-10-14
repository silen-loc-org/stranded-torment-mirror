use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoddessId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstanceId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnitId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub x: f32,
    pub z: f32,
}

impl Position {
    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.z - other.z)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexSlot {
    pub column: u8,
    pub row: u8,
}

impl HexSlot {
    pub fn is_valid(self) -> bool {
        self.column < 7 && self.row < 8
    }

    pub fn center(self) -> Position {
        Position {
            x: f32::from(self.column) + f32::from(self.row % 2) * 0.5 - 3.25,
            z: f32::from(self.row) * 0.866_025_4 - 3.031_089,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Team {
    Allies,
    Torment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gender {
    Female,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttackKind {
    Melee,
    Ranged { projectile_speed: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombatStats {
    pub health: u32,
    pub damage: u32,
    pub attack_period_ticks: u32,
    pub attack_range: f32,
    pub movement_speed: f32,
    pub radius: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CombatantSpec {
    pub id: UnitId,
    pub character: CharacterId,
    pub team: Team,
    pub stats: CombatStats,
    pub attack: AttackKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BattleSpec {
    pub id: BattleId,
    pub encounter: EncounterId,
    pub allies: Vec<CombatantSpec>,
    pub enemies: Vec<(CombatantSpec, HexSlot)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Victory,
    Defeat,
    Draw,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleSummary {
    pub id: BattleId,
    pub encounter: EncounterId,
    pub outcome: Outcome,
    pub enemy_kills: u32,
    pub elapsed_ticks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RewardBreakdown {
    pub kill_wrath: u64,
    pub victory_wrath: u64,
    pub total_wrath: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DomainError {
    InvalidChoice,
    WrongPhase,
    UnknownUnit,
    InvalidPlacement,
    EmptyFormation,
    UnknownItem,
    InsufficientWrath,
    InvalidRecipient,
    EquipmentFull,
    UnknownEncounter,
    EncounterLocked,
    InvalidBattle,
    AlreadySettled,
    Busy,
    Overflow,
    InvalidCampaign,
}

impl std::fmt::Display for DomainError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for DomainError {}
