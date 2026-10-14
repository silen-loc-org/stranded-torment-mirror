use super::{FightEngine, FightEvent, TICKS_PER_SECOND};
use crate::domain::*;

pub(super) struct Unit {
    pub spec: CombatantSpec,
    pub slot: Option<HexSlot>,
    pub position: Option<Position>,
    pub health: u32,
    pub target: Option<UnitId>,
    next_attack_tick: u32,
    avoidance_side: f32,
}

impl Unit {
    pub fn new(spec: CombatantSpec, slot: Option<HexSlot>) -> Self {
        let avoidance_side = if spec.id.0.is_multiple_of(2) {
            -1.0
        } else {
            1.0
        };
        Self {
            health: spec.stats.health,
            spec,
            slot,
            position: slot.map(HexSlot::center),
            target: None,
            next_attack_tick: 0,
            avoidance_side,
        }
    }

    pub fn is_active(&self) -> bool {
        self.health > 0 && self.position.is_some()
    }
}

pub(super) struct Projectile {
    pub id: u64,
    pub position: Position,
    pub target: UnitId,
    speed: f32,
    damage: u32,
}

struct Damage {
    target: UnitId,
    amount: u32,
}

impl FightEngine {
    pub(super) fn simulate(&mut self) -> Vec<FightEvent> {
        self.acquire_targets();
        self.move_units();
        let mut damage = self.move_projectiles();
        let mut events = self.collect_attacks(&mut damage);
        self.apply_damage(damage, &mut events);
        let living: Vec<_> = self
            .units
            .iter()
            .filter(|unit| unit.is_active())
            .map(|unit| unit.spec.id)
            .collect();
        // Clear stale targets now; nearest replacement is acquired next tick.
        for unit in &mut self.units {
            if !unit.is_active() || unit.target.is_some_and(|target| !living.contains(&target)) {
                unit.target = None;
            }
        }
        self.projectiles
            .retain(|projectile| living.contains(&projectile.target));
        events
    }

    fn acquire_targets(&mut self) {
        let targets: Vec<_> = self
            .units
            .iter()
            .map(|unit| {
                if !unit.is_active() {
                    return None;
                }
                if let Some(target) = unit.target
                    && self
                        .units
                        .iter()
                        .any(|other| other.spec.id == target && other.is_active())
                {
                    return Some(target);
                }
                let position = unit.position.expect("active unit");
                self.units
                    .iter()
                    .filter(|other| other.is_active() && other.spec.team != unit.spec.team)
                    .min_by(|left, right| {
                        position
                            .distance(left.position.expect("active opponent"))
                            .total_cmp(&position.distance(right.position.expect("active opponent")))
                            .then_with(|| left.spec.id.cmp(&right.spec.id))
                    })
                    .map(|other| other.spec.id)
            })
            .collect();
        for (unit, target) in self.units.iter_mut().zip(targets) {
            unit.target = target;
        }
    }

    fn move_units(&mut self) {
        let bodies: Vec<_> = self
            .units
            .iter()
            .filter(|unit| unit.is_active())
            .map(|unit| {
                (
                    unit.spec.id,
                    unit.position.expect("active unit"),
                    unit.spec.stats.radius,
                )
            })
            .collect();
        for unit in &mut self.units {
            if !unit.is_active() {
                continue;
            }
            let Some(target) = unit.target else { continue };
            // All steering reads the same beginning-of-step body positions.
            let Some((_, target_position, _)) = bodies.iter().find(|(id, _, _)| *id == target)
            else {
                continue;
            };
            let target_position = *target_position;
            let position = unit.position.expect("active unit");
            let distance = position.distance(target_position);
            // Take an actual step while outside range. Stopping exactly at the
            // old target position's range can chase a moving target forever.
            let travel = if distance > unit.spec.stats.attack_range {
                distance.min(unit.spec.stats.movement_speed / TICKS_PER_SECOND as f32)
            } else {
                0.0
            };
            let mut next = toward(position, target_position, travel);
            if travel > f32::EPSILON {
                let dx = (target_position.x - position.x) / distance;
                let dz = (target_position.z - position.z) / distance;
                let blocked = bodies.iter().any(|(id, other, radius)| {
                    *id != unit.spec.id
                        && *id != target
                        && (other.x - position.x) * dx + (other.z - position.z) * dz > 0.0
                        && next.distance(*other) < unit.spec.stats.radius + radius + 0.01
                });
                if blocked {
                    // Keep a deterministic side across ticks, rather than
                    // oscillating between two bodies in a narrow corridor.
                    let diagonal = std::f32::consts::FRAC_1_SQRT_2;
                    next = [
                        (diagonal, diagonal),
                        (0.0, 1.0),
                        (-diagonal, diagonal),
                        (0.0, -1.0),
                        (diagonal, -diagonal),
                        (-diagonal, -diagonal),
                        (-1.0, 0.0),
                    ]
                    .into_iter()
                    .map(|(forward, lateral)| {
                        clamp_position(
                            Position {
                                x: position.x
                                    + (dx * forward - dz * lateral * unit.avoidance_side) * travel,
                                z: position.z
                                    + (dz * forward + dx * lateral * unit.avoidance_side) * travel,
                            },
                            unit.spec.stats.radius,
                        )
                    })
                    .find(|candidate| {
                        candidate.distance(position) >= travel * 0.5
                            && bodies.iter().all(|(id, other, radius)| {
                                *id == unit.spec.id
                                    || candidate.distance(*other)
                                        >= unit.spec.stats.radius + radius + 0.002
                            })
                    })
                    .unwrap_or(position);
                }
            }
            unit.position = Some(clamp_position(next, unit.spec.stats.radius));
        }
        // Resolve remaining contacts symmetrically after steering, in stable ID order.
        for _ in 0..2 {
            for left in 0..self.units.len() {
                for right in left + 1..self.units.len() {
                    let (first, rest) = self.units.split_at_mut(right);
                    let a = &mut first[left];
                    let b = &mut rest[0];
                    if !a.is_active() || !b.is_active() {
                        continue;
                    }
                    let pa = a.position.expect("active unit");
                    let pb = b.position.expect("active unit");
                    let distance = pa.distance(pb);
                    let minimum = a.spec.stats.radius + b.spec.stats.radius;
                    if distance < minimum {
                        let (dx, dz) = if distance > f32::EPSILON {
                            ((pb.x - pa.x) / distance, (pb.z - pa.z) / distance)
                        } else {
                            (1.0, 0.0)
                        };
                        let push = (minimum - distance) * 0.5;
                        a.position = Some(clamp_position(
                            Position {
                                x: pa.x - dx * push,
                                z: pa.z - dz * push,
                            },
                            a.spec.stats.radius,
                        ));
                        b.position = Some(clamp_position(
                            Position {
                                x: pb.x + dx * push,
                                z: pb.z + dz * push,
                            },
                            b.spec.stats.radius,
                        ));
                    }
                }
            }
        }
    }

    fn move_projectiles(&mut self) -> Vec<Damage> {
        let mut damage = Vec::new();
        self.projectiles.retain_mut(|projectile| {
            let Some(target) = self
                .units
                .iter()
                .find(|unit| unit.spec.id == projectile.target && unit.is_active())
            else {
                return false;
            };
            let position = target.position.expect("active target");
            let travel = projectile.speed / TICKS_PER_SECOND as f32;
            if projectile.position.distance(position) <= travel {
                damage.push(Damage {
                    target: projectile.target,
                    amount: projectile.damage,
                });
                false
            } else {
                projectile.position = toward(projectile.position, position, travel);
                true
            }
        });
        damage
    }

    fn collect_attacks(&mut self, damage: &mut Vec<Damage>) -> Vec<FightEvent> {
        let mut events = Vec::new();
        let positions: Vec<_> = self
            .units
            .iter()
            .map(|unit| (unit.spec.id, unit.position))
            .collect();
        for unit in &mut self.units {
            if !unit.is_active() || self.ticks < unit.next_attack_tick {
                continue;
            }
            let Some(target) = unit.target else { continue };
            let Some(target_position) = positions
                .iter()
                .find(|(id, _)| *id == target)
                .and_then(|(_, position)| *position)
            else {
                continue;
            };
            let position = unit.position.expect("active unit");
            if position.distance(target_position) > unit.spec.stats.attack_range + 0.000_01 {
                continue;
            }
            unit.next_attack_tick = self
                .ticks
                .saturating_add(unit.spec.stats.attack_period_ticks);
            events.push(FightEvent::AttackStarted {
                attacker: unit.spec.id,
                target,
            });
            match unit.spec.attack {
                AttackKind::Melee => damage.push(Damage {
                    target,
                    amount: unit.spec.stats.damage,
                }),
                AttackKind::Ranged { projectile_speed } => {
                    let id = self.next_projectile_id;
                    self.next_projectile_id += 1;
                    self.projectiles.push(Projectile {
                        id,
                        position,
                        target,
                        speed: projectile_speed,
                        damage: unit.spec.stats.damage,
                    });
                    events.push(FightEvent::ProjectileSpawned {
                        projectile: id,
                        attacker: unit.spec.id,
                        target,
                    });
                }
            }
        }
        events
    }

    fn apply_damage(&mut self, damage: Vec<Damage>, events: &mut Vec<FightEvent>) {
        for unit in &mut self.units {
            if !unit.is_active() {
                continue;
            }
            let total: u64 = damage
                .iter()
                .filter(|hit| hit.target == unit.spec.id)
                .map(|hit| u64::from(hit.amount))
                .sum();
            let amount = total.min(u64::from(unit.health)) as u32;
            if amount == 0 {
                continue;
            }
            unit.health -= amount;
            events.push(FightEvent::Damaged {
                unit: unit.spec.id,
                amount,
            });
            if unit.health == 0 {
                events.push(FightEvent::Died { unit: unit.spec.id });
            }
        }
    }
}

fn toward(from: Position, to: Position, travel: f32) -> Position {
    let distance = from.distance(to);
    if distance <= f32::EPSILON {
        return from;
    }
    let fraction = (travel / distance).min(1.0);
    Position {
        x: from.x + (to.x - from.x) * fraction,
        z: from.z + (to.z - from.z) * fraction,
    }
}

fn clamp_position(position: Position, radius: f32) -> Position {
    Position {
        x: position
            .x
            .clamp(-ARENA_X_LIMIT + radius, ARENA_X_LIMIT - radius),
        z: position
            .z
            .clamp(-ARENA_Z_LIMIT + radius, ARENA_Z_LIMIT - radius),
    }
}
