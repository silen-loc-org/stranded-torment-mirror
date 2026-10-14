//! Fixed-step auto-battle engine, with no renderer or campaign dependencies.

mod simulation;

use crate::domain::*;
use simulation::{Projectile, Unit};

pub const TICKS_PER_SECOND: u32 = 30;
pub const MAX_FIGHT_TICKS: u32 = 180 * TICKS_PER_SECOND;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightPhase {
    Placement,
    Fighting,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightCommand {
    Place { unit: UnitId, slot: HexSlot },
    Bench { unit: UnitId },
    Start,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FightEvent {
    Placed {
        unit: UnitId,
        slot: HexSlot,
    },
    Benched {
        unit: UnitId,
    },
    Started,
    AttackStarted {
        attacker: UnitId,
        target: UnitId,
    },
    ProjectileSpawned {
        projectile: u64,
        attacker: UnitId,
        target: UnitId,
    },
    Damaged {
        unit: UnitId,
        amount: u32,
    },
    Died {
        unit: UnitId,
    },
    Finished(BattleSummary),
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnitSnapshot {
    pub id: UnitId,
    pub character: CharacterId,
    pub team: Team,
    pub position: Option<Position>,
    pub health: u32,
    pub max_health: u32,
    pub target: Option<UnitId>,
    pub attack: AttackKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectileSnapshot {
    pub id: u64,
    pub position: Position,
    pub target: UnitId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FightSnapshot {
    pub id: BattleId,
    pub encounter: EncounterId,
    pub phase: FightPhase,
    pub ticks: u32,
    pub units: Vec<UnitSnapshot>,
    pub projectiles: Vec<ProjectileSnapshot>,
    pub result: Option<BattleSummary>,
}

pub struct FightEngine {
    id: BattleId,
    encounter: EncounterId,
    phase: FightPhase,
    units: Vec<Unit>,
    projectiles: Vec<Projectile>,
    next_projectile_id: u64,
    ticks: u32,
    result: Option<BattleSummary>,
}

impl FightEngine {
    pub fn new(spec: BattleSpec) -> Result<Self, DomainError> {
        Self::validate(&spec)?;
        let mut units: Vec<_> = spec
            .allies
            .into_iter()
            .map(|unit| Unit::new(unit, None))
            .chain(
                spec.enemies
                    .into_iter()
                    .map(|(unit, slot)| Unit::new(unit, Some(slot))),
            )
            .collect();
        units.sort_by_key(|unit| unit.spec.id);
        Ok(Self {
            id: spec.id,
            encounter: spec.encounter,
            phase: FightPhase::Placement,
            units,
            projectiles: Vec::new(),
            next_projectile_id: 1,
            ticks: 0,
            result: None,
        })
    }

    fn validate(spec: &BattleSpec) -> Result<(), DomainError> {
        if spec.id.0 == 0
            || spec.encounter.0 == 0
            || spec.allies.is_empty()
            || spec.allies.len() > 4
            || spec.enemies.is_empty()
            || spec.enemies.len() > 4
            || spec.allies.iter().any(|unit| unit.team != Team::Allies)
            || spec.enemies.iter().any(|(unit, slot)| {
                unit.team != Team::Torment || !slot.is_valid() || slot.row >= ALLY_FIRST_ROW
            })
        {
            return Err(DomainError::InvalidBattle);
        }
        let mut ids = Vec::new();
        let mut slots = Vec::new();
        for unit in spec
            .allies
            .iter()
            .chain(spec.enemies.iter().map(|(unit, _)| unit))
        {
            let stats = unit.stats;
            if unit.id.0 == 0
                || ids.contains(&unit.id)
                || stats.health == 0
                || stats.attack_period_ticks == 0
                || ![stats.attack_range, stats.movement_speed, stats.radius]
                    .into_iter()
                    .all(|value| value.is_finite() && value > 0.0)
                || stats.radius > 0.5
                || matches!(unit.attack, AttackKind::Ranged { projectile_speed } if !projectile_speed.is_finite() || projectile_speed <= 0.0)
            {
                return Err(DomainError::InvalidBattle);
            }
            ids.push(unit.id);
        }
        for (_, slot) in &spec.enemies {
            if slots.contains(slot) {
                return Err(DomainError::InvalidBattle);
            }
            slots.push(*slot);
        }
        Ok(())
    }

    pub fn receive(&mut self, command: FightCommand) -> Result<Vec<FightEvent>, DomainError> {
        if self.phase != FightPhase::Placement {
            return Err(DomainError::WrongPhase);
        }
        match command {
            FightCommand::Place { unit, slot } => {
                let index = self.ally_index(unit)?;
                if !slot.is_valid()
                    || slot.row < ALLY_FIRST_ROW
                    || self
                        .units
                        .iter()
                        .any(|other| other.spec.id != unit && other.slot == Some(slot))
                {
                    return Err(DomainError::InvalidPlacement);
                }
                self.units[index].slot = Some(slot);
                self.units[index].position = Some(slot.center());
                Ok(vec![FightEvent::Placed { unit, slot }])
            }
            FightCommand::Bench { unit } => {
                let index = self.ally_index(unit)?;
                self.units[index].slot = None;
                self.units[index].position = None;
                Ok(vec![FightEvent::Benched { unit }])
            }
            FightCommand::Start => {
                if !self
                    .units
                    .iter()
                    .any(|unit| unit.spec.team == Team::Allies && unit.is_active())
                {
                    return Err(DomainError::EmptyFormation);
                }
                self.phase = FightPhase::Fighting;
                Ok(vec![FightEvent::Started])
            }
        }
    }

    fn ally_index(&self, id: UnitId) -> Result<usize, DomainError> {
        self.units
            .iter()
            .position(|unit| unit.spec.id == id && unit.spec.team == Team::Allies)
            .ok_or(DomainError::UnknownUnit)
    }

    pub fn tick(&mut self) -> Vec<FightEvent> {
        if self.phase != FightPhase::Fighting {
            return Vec::new();
        }
        self.ticks += 1;
        let mut events = self.simulate();
        let allies = self
            .units
            .iter()
            .any(|unit| unit.spec.team == Team::Allies && unit.is_active());
        let enemies = self
            .units
            .iter()
            .any(|unit| unit.spec.team == Team::Torment && unit.is_active());
        let outcome = match (allies, enemies) {
            (false, false) => Some(Outcome::Draw),
            (true, false) => Some(Outcome::Victory),
            (false, true) => Some(Outcome::Defeat),
            (true, true) if self.ticks >= MAX_FIGHT_TICKS => Some(Outcome::Draw),
            _ => None,
        };
        if let Some(outcome) = outcome {
            let summary = BattleSummary {
                id: self.id,
                encounter: self.encounter,
                outcome,
                enemy_kills: self
                    .units
                    .iter()
                    .filter(|unit| unit.spec.team == Team::Torment && unit.health == 0)
                    .count() as u32,
                elapsed_ticks: self.ticks,
            };
            self.result = Some(summary.clone());
            self.phase = FightPhase::Finished;
            self.projectiles.clear();
            events.push(FightEvent::Finished(summary));
        }
        events
    }

    pub fn phase(&self) -> FightPhase {
        self.phase
    }

    pub fn snapshot(&self) -> FightSnapshot {
        FightSnapshot {
            id: self.id,
            encounter: self.encounter,
            phase: self.phase,
            ticks: self.ticks,
            units: self
                .units
                .iter()
                .map(|unit| UnitSnapshot {
                    id: unit.spec.id,
                    character: unit.spec.character,
                    team: unit.spec.team,
                    position: unit.position,
                    health: unit.health,
                    max_health: unit.spec.stats.health,
                    target: unit.target,
                    attack: unit.spec.attack,
                })
                .collect(),
            projectiles: self
                .projectiles
                .iter()
                .map(|projectile| ProjectileSnapshot {
                    id: projectile.id,
                    position: projectile.position,
                    target: projectile.target,
                })
                .collect(),
            result: self.result.clone(),
        }
    }
}
