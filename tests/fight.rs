use torment::catalog::{self, AISLINN, FIRST_ENCOUNTER, SILENCER};
use torment::domain::*;
use torment::fight::*;

fn spec() -> BattleSpec {
    catalog::battle_spec(BattleId(1), FIRST_ENCOUNTER, &[AISLINN]).unwrap()
}

fn deploy(engine: &mut FightEngine, id: UnitId, slot: HexSlot) {
    engine
        .receive(FightCommand::Place { unit: id, slot })
        .unwrap();
}

fn start(engine: &mut FightEngine) {
    deploy(engine, UnitId(1), HexSlot { column: 3, row: 6 });
    engine.receive(FightCommand::Start).unwrap();
}

fn finish(engine: &mut FightEngine) -> Vec<FightEvent> {
    let mut events = Vec::new();
    for _ in 0..MAX_FIGHT_TICKS {
        events.extend(engine.tick());
        if engine.phase() == FightPhase::Finished {
            return events;
        }
    }
    panic!("fight failed to finish within its time limit");
}

fn duel(attack: AttackKind) -> BattleSpec {
    let mut ally = catalog::combatant(AISLINN, UnitId(1), Team::Allies).unwrap();
    ally.attack = attack;
    ally.stats.health = 10_000;
    ally.stats.damage = 10;
    ally.stats.attack_range = match attack {
        AttackKind::Melee => 0.8,
        _ => 3.5,
    };
    let mut enemy = catalog::combatant(SILENCER, UnitId(2), Team::Torment).unwrap();
    enemy.stats.health = 10_000;
    enemy.stats.damage = 0;
    enemy.stats.movement_speed = 0.001;
    enemy.stats.attack_range = 0.6;
    BattleSpec {
        id: BattleId(1),
        encounter: FIRST_ENCOUNTER,
        allies: vec![ally],
        enemies: vec![(enemy, HexSlot { column: 3, row: 3 })],
    }
}

#[test]
fn placement_rejects_enemy_side_occupied_slots_and_preserves_state() {
    let mut battle = spec();
    let mut second = battle.allies[0].clone();
    second.id = UnitId(4);
    battle.allies.push(second);
    let mut engine = FightEngine::new(battle).unwrap();
    let initial = engine.snapshot();
    assert_eq!(
        engine.receive(FightCommand::Start),
        Err(DomainError::EmptyFormation)
    );
    for slot in [
        HexSlot { column: 3, row: 2 },
        HexSlot { column: 9, row: 6 },
        HexSlot { column: 0, row: 10 },
    ] {
        assert_eq!(
            engine.receive(FightCommand::Place {
                unit: UnitId(1),
                slot
            }),
            Err(DomainError::InvalidPlacement)
        );
    }
    assert_eq!(
        engine.receive(FightCommand::Bench { unit: UnitId(2) }),
        Err(DomainError::UnknownUnit)
    );
    assert_eq!(engine.snapshot(), initial);
    let slot = HexSlot { column: 3, row: 6 };
    deploy(&mut engine, UnitId(1), slot);
    let deployed = engine.snapshot();
    assert_eq!(
        engine.receive(FightCommand::Place {
            unit: UnitId(4),
            slot
        }),
        Err(DomainError::InvalidPlacement)
    );
    assert_eq!(engine.snapshot(), deployed);
    // Moving a unit to its own slot is not an occupied-slot error.
    deploy(&mut engine, UnitId(1), slot);
    engine
        .receive(FightCommand::Bench { unit: UnitId(1) })
        .unwrap();
    assert_eq!(engine.snapshot(), initial);
}

#[test]
fn cannot_reposition_during_combat_and_benched_allies_do_not_count_as_survivors() {
    let mut battle = duel(AttackKind::Melee);
    battle.allies[0].stats.health = 1;
    battle.allies[0].stats.damage = 0;
    battle.enemies[0].0.stats.damage = 100;
    battle.enemies[0].0.stats.attack_range = 3.5;
    let mut benched = battle.allies[0].clone();
    benched.id = UnitId(4);
    benched.stats.health = 100_000;
    battle.allies.push(benched);
    let mut engine = FightEngine::new(battle).unwrap();
    start(&mut engine);
    assert_eq!(
        engine.receive(FightCommand::Bench { unit: UnitId(1) }),
        Err(DomainError::WrongPhase)
    );
    finish(&mut engine);
    let snapshot = engine.snapshot();
    assert_eq!(snapshot.result.unwrap().outcome, Outcome::Defeat);
    let bench = snapshot
        .units
        .iter()
        .find(|unit| unit.id == UnitId(4))
        .unwrap();
    assert!(bench.position.is_none());
    assert_eq!(bench.health, 100_000);
}

#[test]
fn melee_closes_distance_before_dealing_damage_and_obeys_cooldown() {
    let mut engine = FightEngine::new(duel(AttackKind::Melee)).unwrap();
    deploy(&mut engine, UnitId(1), HexSlot { column: 3, row: 7 });
    engine.receive(FightCommand::Start).unwrap();
    let initial = engine.snapshot();
    let initial_distance = initial.units[0]
        .position
        .unwrap()
        .distance(initial.units[1].position.unwrap());
    let first = engine.tick();
    assert!(
        !first
            .iter()
            .any(|event| matches!(event, FightEvent::Damaged { .. }))
    );
    let moved = engine.snapshot();
    assert!(
        moved.units[0]
            .position
            .unwrap()
            .distance(moved.units[1].position.unwrap())
            < initial_distance
    );
    let mut attacks = Vec::new();
    for _ in 0..200 {
        let events = engine.tick();
        let snapshot = engine.snapshot();
        if events.contains(&FightEvent::AttackStarted {
            attacker: UnitId(1),
            target: UnitId(2),
        }) {
            assert!(
                snapshot.units[0]
                    .position
                    .unwrap()
                    .distance(snapshot.units[1].position.unwrap())
                    <= 0.800_01
            );
            assert!(events.contains(&FightEvent::Damaged {
                unit: UnitId(2),
                amount: 10
            }));
            attacks.push(snapshot.ticks);
        }
    }
    assert!(attacks.len() >= 2);
    assert!(attacks.windows(2).all(|pair| pair[1] - pair[0] == 30));
    assert!(engine.snapshot().projectiles.is_empty());
}

#[test]
fn ranged_stops_in_range_and_damage_waits_for_projectile_impact() {
    let mut battle = duel(AttackKind::Ranged {
        projectile_speed: 1.0,
    });
    battle.enemies[0].1 = HexSlot { column: 3, row: 4 };
    let mut engine = FightEngine::new(battle).unwrap();
    deploy(&mut engine, UnitId(1), HexSlot { column: 3, row: 5 });
    engine.receive(FightCommand::Start).unwrap();
    let initial = engine.snapshot();
    let events = engine.tick();
    assert!(events.contains(&FightEvent::ProjectileSpawned {
        projectile: 1,
        attacker: UnitId(1),
        target: UnitId(2)
    }));
    let launched = engine.snapshot();
    assert_eq!(launched.units[0].position, initial.units[0].position);
    assert_eq!(launched.units[1].health, initial.units[1].health);
    assert_eq!(launched.projectiles.len(), 1);
    assert_eq!(
        launched.projectiles[0].position,
        launched.units[0].position.unwrap()
    );
    let mut first_impact = None;
    let mut shots = vec![1];
    for _ in 0..50 {
        let events = engine.tick();
        let snapshot = engine.snapshot();
        assert_eq!(snapshot.units[0].position, initial.units[0].position);
        if events.iter().any(|event| {
            matches!(
                event,
                FightEvent::ProjectileSpawned {
                    attacker: UnitId(1),
                    ..
                }
            )
        }) {
            shots.push(snapshot.ticks);
        }
        if events.contains(&FightEvent::Damaged {
            unit: UnitId(2),
            amount: 10,
        }) {
            first_impact.get_or_insert(snapshot.ticks);
        }
    }
    assert!(first_impact.unwrap() > 1);
    assert!(shots.windows(2).all(|pair| pair[1] - pair[0] == 30));
    assert_eq!(engine.snapshot().units[1].health, 9_990);
}

#[test]
fn first_catalog_encounter_is_winnable_and_not_a_one_tick_stub() {
    let mut engine = FightEngine::new(spec()).unwrap();
    start(&mut engine);
    let events = finish(&mut engine);
    let result = engine.snapshot().result.unwrap();
    println!(
        "First encounter: {:?}, {} ticks ({:.2}s), {} kills",
        result.outcome,
        result.elapsed_ticks,
        result.elapsed_ticks as f32 / TICKS_PER_SECOND as f32,
        result.enemy_kills
    );
    assert_eq!(result.outcome, Outcome::Victory);
    assert_eq!(result.enemy_kills, 2);
    assert!(result.elapsed_ticks > TICKS_PER_SECOND);
    assert!(events.iter().any(|event| matches!(
        event,
        FightEvent::AttackStarted {
            attacker: UnitId(2),
            ..
        }
    )));
    for attacker in [UnitId(1), UnitId(3)] {
        assert!(events.iter().any(|event| matches!(event, FightEvent::ProjectileSpawned { attacker: id, .. } if *id == attacker)));
    }
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, FightEvent::Finished(_)))
            .count(),
        1
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(
                event,
                FightEvent::Died {
                    unit: UnitId(2) | UnitId(3)
                }
            ))
            .count(),
        2
    );
    let terminal = engine.snapshot();
    assert!(engine.tick().is_empty());
    assert_eq!(engine.snapshot(), terminal);
}

#[test]
fn actual_lethal_enemy_damage_produces_defeat_not_a_rewarded_victory() {
    let mut battle = spec();
    battle.allies[0].stats.health = 1;
    battle.allies[0].stats.damage = 0;
    let mut engine = FightEngine::new(battle).unwrap();
    start(&mut engine);
    let events = finish(&mut engine);
    let result = engine.snapshot().result.unwrap();
    assert_eq!(result.outcome, Outcome::Defeat);
    assert_eq!(result.enemy_kills, 0);
    assert!(events.contains(&FightEvent::Died { unit: UnitId(1) }));
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, FightEvent::Finished(_)))
            .count(),
        1
    );
}

#[test]
fn target_death_reacquires_next_enemy_and_same_inputs_produce_same_result() {
    let mut first = FightEngine::new(spec()).unwrap();
    let mut second = FightEngine::new(spec()).unwrap();
    start(&mut first);
    start(&mut second);
    let mut death_observed = false;
    let mut reacquired = false;
    for _ in 0..MAX_FIGHT_TICKS {
        let events = first.tick();
        assert_eq!(events, second.tick());
        let snapshot = first.snapshot();
        assert_eq!(snapshot, second.snapshot());
        if events.contains(&FightEvent::Died { unit: UnitId(2) }) {
            death_observed = true;
        }
        if death_observed && snapshot.units[0].target == Some(UnitId(3)) {
            reacquired = true;
        }
        if snapshot.phase == FightPhase::Finished {
            break;
        }
    }
    assert!(death_observed && reacquired);
    assert_eq!(first.phase(), FightPhase::Finished);
}

#[test]
fn invalid_stats_duplicate_ids_teams_and_enemy_slots_are_rejected() {
    let mut cases = Vec::new();
    let mut battle = spec();
    battle.allies[0].stats.health = 0;
    cases.push(battle);
    let mut battle = spec();
    battle.allies[0].stats.movement_speed = f32::NAN;
    cases.push(battle);
    let mut battle = spec();
    battle.allies[0].stats.attack_range = f32::INFINITY;
    cases.push(battle);
    let mut battle = spec();
    battle.allies[0].stats.attack_period_ticks = 0;
    cases.push(battle);
    let mut battle = spec();
    battle.allies[0].attack = AttackKind::Ranged {
        projectile_speed: 0.0,
    };
    cases.push(battle);
    let mut battle = spec();
    battle.enemies[0].0.id = UnitId(1);
    cases.push(battle);
    let mut battle = spec();
    battle.allies[0].team = Team::Torment;
    cases.push(battle);
    let mut battle = spec();
    battle.enemies[0].1.row = 5;
    cases.push(battle);
    let mut battle = spec();
    battle.enemies[1].1 = battle.enemies[0].1;
    cases.push(battle);
    for battle in cases {
        assert!(matches!(
            FightEngine::new(battle),
            Err(DomainError::InvalidBattle)
        ));
    }
}

#[test]
fn first_encounter_finishes_from_every_legal_single_heroine_placement() {
    for row in ALLY_FIRST_ROW..ARENA_ROWS {
        for column in 0..ARENA_COLUMNS {
            let mut engine = FightEngine::new(spec()).unwrap();
            deploy(&mut engine, UnitId(1), HexSlot { column, row });
            engine.receive(FightCommand::Start).unwrap();
            finish(&mut engine);
            let summary = engine.snapshot().result.unwrap();
            assert_eq!(
                summary.outcome,
                Outcome::Victory,
                "failed placement ({column}, {row})"
            );
            assert_eq!(summary.enemy_kills, 2);
        }
    }
}

#[test]
fn congested_melee_routes_around_stationary_ranged_allies_instead_of_pushing_through() {
    let mut battle = duel(AttackKind::Melee);
    battle.enemies[0].0.id = UnitId(10);
    for id in [UnitId(2), UnitId(3)] {
        let mut blocker = catalog::combatant(AISLINN, id, Team::Allies).unwrap();
        blocker.stats.health = 10_000;
        blocker.stats.damage = 0;
        blocker.stats.radius = 0.5;
        battle.allies.push(blocker);
    }
    let mut engine = FightEngine::new(battle).unwrap();
    let origin = HexSlot { column: 3, row: 7 };
    deploy(&mut engine, UnitId(1), origin);
    let blockers = [
        (UnitId(2), HexSlot { column: 3, row: 5 }),
        (UnitId(3), HexSlot { column: 4, row: 5 }),
    ];
    for (id, slot) in blockers {
        deploy(&mut engine, id, slot);
    }
    engine.receive(FightCommand::Start).unwrap();
    let mut sideways = 0.0_f32;
    let mut attacked = false;
    for _ in 0..500 {
        let events = engine.tick();
        let snapshot = engine.snapshot();
        sideways = sideways.max((snapshot.units[0].position.unwrap().x - origin.center().x).abs());
        if events.iter().any(|event| {
            matches!(
                event,
                FightEvent::AttackStarted {
                    attacker: UnitId(1),
                    ..
                }
            )
        }) {
            attacked = true;
            break;
        }
    }
    assert!(
        attacked,
        "melee unit never reached its target: {:?}; sideways={sideways}",
        engine.snapshot()
    );
    assert!(
        sideways > 0.8,
        "melee unit did not take a lateral route: {sideways}"
    );
    let snapshot = engine.snapshot();
    for (id, slot) in blockers {
        let blocker = snapshot.units.iter().find(|unit| unit.id == id).unwrap();
        assert!(
            blocker.position.unwrap().distance(slot.center()) < 0.05,
            "stationary ranged ally was shoved through the arena"
        );
    }
}

#[test]
fn mutual_lethal_damage_is_simultaneous_draw_with_one_death_each() {
    let mut battle = duel(AttackKind::Melee);
    for unit in [&mut battle.allies[0], &mut battle.enemies[0].0] {
        unit.stats.health = 10;
        unit.stats.damage = u32::MAX;
        unit.stats.attack_range = 3.5;
    }
    let mut engine = FightEngine::new(battle).unwrap();
    start(&mut engine);
    let events = engine.tick();
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, FightEvent::Died { .. }))
            .count(),
        2
    );
    for unit in [UnitId(1), UnitId(2)] {
        assert!(events.contains(&FightEvent::Damaged { unit, amount: 10 }));
    }
    let summary = engine.snapshot().result.unwrap();
    assert_eq!(summary.outcome, Outcome::Draw);
    assert_eq!(summary.enemy_kills, 1);
    assert_eq!(summary.elapsed_ticks, 1);
    assert!(engine.tick().is_empty());
}

#[test]
fn timeout_is_one_terminal_draw_not_an_infinite_fight() {
    let mut battle = duel(AttackKind::Melee);
    battle.allies[0].stats.damage = 0;
    let mut engine = FightEngine::new(battle).unwrap();
    start(&mut engine);
    let events = finish(&mut engine);
    let summary = engine.snapshot().result.unwrap();
    assert_eq!(summary.outcome, Outcome::Draw);
    assert_eq!(summary.elapsed_ticks, MAX_FIGHT_TICKS);
    assert_eq!(summary.enemy_kills, 0);
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, FightEvent::Finished(_)))
            .count(),
        1
    );
    assert!(engine.tick().is_empty());
}

#[test]
fn projectile_expires_when_target_dies_and_never_retargets_another_enemy() {
    let mut battle = duel(AttackKind::Ranged {
        projectile_speed: 1.0,
    });
    let mut executioner = battle.allies[0].clone();
    executioner.id = UnitId(4);
    executioner.attack = AttackKind::Melee;
    executioner.stats.damage = 10_000;
    let mut survivor = battle.enemies[0].0.clone();
    survivor.id = UnitId(3);
    battle
        .enemies
        .push((survivor, HexSlot { column: 6, row: 0 }));
    battle.allies.push(executioner);
    let mut engine = FightEngine::new(battle).unwrap();
    deploy(&mut engine, UnitId(1), HexSlot { column: 4, row: 6 });
    deploy(&mut engine, UnitId(4), HexSlot { column: 3, row: 6 });
    engine.receive(FightCommand::Start).unwrap();
    let events = engine.tick();
    assert!(events.contains(&FightEvent::ProjectileSpawned {
        projectile: 1,
        attacker: UnitId(1),
        target: UnitId(2)
    }));
    assert!(events.contains(&FightEvent::Died { unit: UnitId(2) }));
    assert!(engine.snapshot().projectiles.is_empty());
    for _ in 0..20 {
        let events = engine.tick();
        assert!(!events.iter().any(|event| matches!(
            event,
            FightEvent::Damaged {
                unit: UnitId(3),
                ..
            }
        )));
    }
    assert_eq!(
        engine
            .snapshot()
            .units
            .iter()
            .find(|unit| unit.id == UnitId(3))
            .unwrap()
            .health,
        10_000
    );
}

#[test]
fn equal_distance_targets_choose_lowest_id_independent_of_input_order() {
    let mut battle = duel(AttackKind::Melee);
    battle.enemies[0].0.id = UnitId(10);
    battle.enemies[0].1 = HexSlot { column: 2, row: 3 };
    let mut enemy = battle.enemies[0].0.clone();
    enemy.id = UnitId(2);
    battle.enemies.push((enemy, HexSlot { column: 3, row: 3 }));
    let mut reversed = battle.clone();
    reversed.enemies.reverse();
    for spec in [battle, reversed] {
        let mut engine = FightEngine::new(spec).unwrap();
        start(&mut engine);
        engine.tick();
        assert_eq!(engine.snapshot().units[0].target, Some(UnitId(2)));
    }
}
