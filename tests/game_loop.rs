//! Headless integration proofs through real combat and Town settlement.

mod support;

use std::sync::{Arc, Mutex};

use torment::app::{AppCommand, AppEvent, Game, GameMode};
use torment::catalog::{AISLINN, FIRST_ENCOUNTER, GODDESSES};
use torment::domain::*;
use torment::fight::{FightCommand, FightEvent};
use torment::persistence::{CampaignStore, LoadOutcome, SaveError};
use torment::town::{Campaign, TownCommand, TownEvent};

#[derive(Default)]
struct StoreState {
    campaign: Option<Campaign>,
    fail_next_save: bool,
    writes: u32,
}

#[derive(Clone, Default)]
struct SharedStore(Arc<Mutex<StoreState>>);

impl CampaignStore for SharedStore {
    fn load(&self) -> Result<LoadOutcome, SaveError> {
        Ok(match &self.0.lock().unwrap().campaign {
            Some(campaign) => LoadOutcome::Loaded(campaign.clone()),
            None => LoadOutcome::Missing,
        })
    }

    fn save(&mut self, campaign: &Campaign) -> Result<(), SaveError> {
        let mut state = self.0.lock().unwrap();
        if std::mem::take(&mut state.fail_next_save) {
            return Err(SaveError {
                message: "injected storage failure".into(),
            });
        }
        state.campaign = Some(campaign.clone());
        state.writes += 1;
        Ok(())
    }
}

fn begin<S: CampaignStore>(game: &mut Game<S>) -> Vec<AppEvent> {
    game.receive(AppCommand::Town(TownCommand::NewCampaign {
        heroine: AISLINN,
        goddess: GODDESSES[1],
    }))
}

fn enter_and_start<S: CampaignStore>(game: &mut Game<S>) {
    let entered = game.receive(AppCommand::Town(TownCommand::EnterDungeon {
        encounter: FIRST_ENCOUNTER,
    }));
    assert!(
        entered
            .iter()
            .any(|event| matches!(event, AppEvent::Town(TownEvent::DungeonPrepared(_))))
    );
    assert_eq!(game.snapshot().mode, GameMode::Dungeon);
    let placed = game.receive(AppCommand::Fight(FightCommand::Place {
        unit: UnitId(1),
        slot: HexSlot { column: 3, row: 6 },
    }));
    assert!(matches!(
        placed.as_slice(),
        [AppEvent::Fight(FightEvent::Placed { .. })]
    ));
    assert_eq!(
        game.receive(AppCommand::Fight(FightCommand::Start)),
        [AppEvent::Fight(FightEvent::Started)]
    );
}

fn finish<S: CampaignStore>(game: &mut Game<S>) -> Vec<AppEvent> {
    let mut events = Vec::new();
    for _ in 0..torment::fight::MAX_FIGHT_TICKS {
        events.extend(game.advance(1.0 / 30.0));
        if !matches!(
            game.snapshot().mode,
            GameMode::Dungeon | GameMode::CombatTest
        ) {
            return events;
        }
    }
    panic!("game failed to settle its real fight");
}

#[test]
fn filesystem_win_restart_and_mid_fight_exit_resume_only_committed_town_progress() {
    use torment::persistence::FileCampaignStore;
    let directory = support::TempDirectory::new();
    let mut game =
        Game::load(FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap())
            .unwrap();
    begin(&mut game);
    enter_and_start(&mut game);
    finish(&mut game);
    let expected = game.snapshot().town.campaign.unwrap();
    drop(game);
    let mut game =
        Game::load(FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap())
            .unwrap();
    assert_eq!(game.snapshot().mode, GameMode::Town);
    assert_eq!(game.snapshot().town.campaign.as_ref(), Some(&expected));
    enter_and_start(&mut game);
    game.advance(1.0 / 30.0);
    drop(game);
    let game = Game::load(FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap())
        .unwrap();
    assert_eq!(game.snapshot().mode, GameMode::Town);
    assert!(game.snapshot().fight.is_none());
    let campaign = game.snapshot().town.campaign.unwrap();
    assert_eq!(campaign.wrath, 35);
    assert_eq!(campaign.last_settled, Some(BattleId(1)));
    assert_eq!(campaign.next_battle_id, BattleId(3));
}

#[test]
fn failed_filesystem_settlement_preserves_checkpoint_then_retry_commits_exactly_once() {
    use torment::persistence::{FileCampaignStore, SaveDocument};
    let directory = support::TempDirectory::new();
    let mut game =
        Game::load(FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap())
            .unwrap();
    begin(&mut game);
    enter_and_start(&mut game);
    let path = directory.path().join("campaign.json");
    let committed = std::fs::read(&path).unwrap();
    std::fs::create_dir(directory.path().join("campaign.json.tmp")).unwrap();
    let events = finish(&mut game);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AppEvent::SaveFailed(_)))
    );
    assert_eq!(std::fs::read(&path).unwrap(), committed);
    assert_eq!(game.snapshot().town.campaign.unwrap().wrath, 0);
    assert_eq!(
        game.snapshot().save_status,
        torment::app::SaveStatus::Failed
    );
    std::fs::remove_dir(directory.path().join("campaign.json.tmp")).unwrap();
    assert!(
        game.receive(AppCommand::RetrySave)
            .contains(&AppEvent::Saved)
    );
    let document: SaveDocument = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(document.campaign.wrath, 35);
    assert_eq!(document.campaign.last_settled, Some(BattleId(1)));
    assert_eq!(
        game.receive(AppCommand::RetrySave),
        [AppEvent::Rejected(DomainError::WrongPhase)]
    );
    assert_eq!(
        serde_json::from_slice::<SaveDocument>(&std::fs::read(&path).unwrap()).unwrap(),
        document
    );
}

#[test]
fn persisted_purchase_equipment_and_unequip_rebuild_loadout_without_stacking_bonuses() {
    use torment::persistence::FileCampaignStore;
    let directory = support::TempDirectory::new();
    let mut game =
        Game::load(FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap())
            .unwrap();
    begin(&mut game);
    enter_and_start(&mut game);
    finish(&mut game);
    game.receive(AppCommand::Town(TownCommand::Buy { item: ItemId(1) }));
    assert_eq!(game.snapshot().town.campaign.unwrap().wrath, 15);
    let equip = AppCommand::Town(TownCommand::Equip {
        instance: ItemInstanceId(1),
        character: AISLINN,
    });
    assert!(game.receive(equip.clone()).contains(&AppEvent::Saved));
    assert!(game.receive(equip).contains(&AppEvent::Saved));
    let saved = game.snapshot().town.campaign.unwrap();
    drop(game);
    let mut game =
        Game::load(FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap())
            .unwrap();
    assert_eq!(game.snapshot().town.campaign, Some(saved));
    let events = game.receive(AppCommand::Town(TownCommand::EnterDungeon {
        encounter: FIRST_ENCOUNTER,
    }));
    let spec = events
        .iter()
        .find_map(|event| match event {
            AppEvent::Town(TownEvent::DungeonPrepared(spec)) => Some(spec),
            _ => None,
        })
        .unwrap();
    assert_eq!(spec.allies[0].stats.health, 205);
    assert_eq!(game.snapshot().fight.unwrap().units[0].max_health, 205);
    game.receive(AppCommand::ReturnToTown);
    game.receive(AppCommand::Town(TownCommand::Unequip {
        instance: ItemInstanceId(1),
    }));
    game.receive(AppCommand::Town(TownCommand::EnterDungeon {
        encounter: FIRST_ENCOUNTER,
    }));
    assert_eq!(game.snapshot().fight.unwrap().units[0].max_health, 180);
}

#[test]
fn failed_purchase_write_does_not_charge_or_duplicate_item_on_retry() {
    let store = SharedStore::default();
    let mut game = Game::load(store.clone()).unwrap();
    begin(&mut game);
    enter_and_start(&mut game);
    finish(&mut game);
    store.0.lock().unwrap().fail_next_save = true;
    let events = game.receive(AppCommand::Town(TownCommand::Buy { item: ItemId(1) }));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AppEvent::SaveFailed(_)))
    );
    let original = game.snapshot().town.campaign.unwrap();
    assert_eq!(original.wrath, 35);
    assert!(original.inventory.is_empty());
    assert_eq!(
        game.receive(AppCommand::Town(TownCommand::Buy { item: ItemId(1) })),
        [AppEvent::Rejected(DomainError::Busy)]
    );
    game.receive(AppCommand::RetrySave);
    let bought = game.snapshot().town.campaign.unwrap();
    assert_eq!(bought.wrath, 15);
    assert_eq!(bought.inventory.len(), 1);
    assert_eq!(bought.inventory[0].instance, ItemInstanceId(1));
    assert_eq!(game.snapshot().mode, GameMode::Town);
}

#[test]
fn selection_town_real_combat_result_town_round_trip() {
    let store = SharedStore::default();
    let mut game = Game::load(store.clone()).unwrap();
    assert_eq!(game.snapshot().mode, GameMode::Selection);
    assert_eq!(
        begin(&mut game),
        [
            AppEvent::Saved,
            AppEvent::Town(TownEvent::CampaignCreated),
            AppEvent::ModeChanged(GameMode::Town),
        ]
    );
    enter_and_start(&mut game);
    let events = finish(&mut game);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AppEvent::Fight(FightEvent::Finished(_))))
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AppEvent::Fight(FightEvent::Damaged { .. })))
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AppEvent::Fight(FightEvent::ProjectileSpawned { .. })))
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AppEvent::Town(TownEvent::BattleSettled { .. })))
    );
    let snapshot = game.snapshot();
    assert_eq!(snapshot.mode, GameMode::Town);
    assert!(snapshot.fight.is_none());
    let (summary, reward) = snapshot.last_result.unwrap();
    assert_eq!(summary.outcome, Outcome::Victory);
    assert!(summary.elapsed_ticks > 30);
    assert_eq!(summary.enemy_kills, 2);
    assert_eq!(
        reward,
        RewardBreakdown {
            kill_wrath: 10,
            victory_wrath: 25,
            total_wrath: 35
        }
    );
    let campaign = snapshot.town.campaign.unwrap();
    assert_eq!(campaign.wrath, 35);
    assert_eq!(campaign.goddess, GODDESSES[1]);
    assert_eq!(campaign.roster, [AISLINN]);
    assert_eq!(campaign.last_settled, Some(BattleId(1)));
    assert_eq!(store.0.lock().unwrap().writes, 3);
    assert!(game.advance(10.0).is_empty());
    assert_eq!(game.snapshot().town.campaign.unwrap().wrath, 35);
}

#[test]
fn failed_settlement_stays_uncommitted_then_retry_commits_once() {
    let store = SharedStore::default();
    let mut game = Game::load(store.clone()).unwrap();
    begin(&mut game);
    enter_and_start(&mut game);
    store.0.lock().unwrap().fail_next_save = true;
    let events = finish(&mut game);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AppEvent::SaveFailed(_)))
    );
    assert!(!events.contains(&AppEvent::Saved));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AppEvent::Town(TownEvent::BattleSettled { .. })))
    );
    assert_eq!(game.snapshot().mode, GameMode::SaveBlocked);
    assert_eq!(game.snapshot().town.campaign.unwrap().wrath, 0);
    assert!(game.snapshot().last_result.is_none());
    assert_eq!(
        game.receive(AppCommand::OpenShop),
        [AppEvent::Rejected(DomainError::Busy)]
    );
    assert!(
        game.receive(AppCommand::RetrySave)
            .contains(&AppEvent::Saved)
    );
    assert_eq!(game.snapshot().mode, GameMode::Town);
    assert_eq!(game.snapshot().town.campaign.unwrap().wrath, 35);
    assert_eq!(store.0.lock().unwrap().writes, 3);
    assert_eq!(
        game.receive(AppCommand::RetrySave),
        [AppEvent::Rejected(DomainError::WrongPhase)]
    );
    assert_eq!(store.0.lock().unwrap().writes, 3);
}

#[test]
fn application_rejects_fabricated_settlement_and_campaign_reset() {
    let store = SharedStore::default();
    let mut game = Game::load(store.clone()).unwrap();
    begin(&mut game);
    let original = game.snapshot().town;
    let fabricated = BattleSummary {
        id: BattleId(1),
        encounter: FIRST_ENCOUNTER,
        outcome: Outcome::Victory,
        enemy_kills: 1,
        elapsed_ticks: 1,
    };
    assert_eq!(
        game.receive(AppCommand::Town(TownCommand::Settle(fabricated))),
        [AppEvent::Rejected(DomainError::WrongPhase)]
    );
    assert_eq!(
        begin(&mut game),
        [AppEvent::Rejected(DomainError::WrongPhase)]
    );
    assert_eq!(game.snapshot().town, original);
    assert_eq!(store.0.lock().unwrap().writes, 1);
}

#[test]
fn in_memory_reload_returns_to_town_with_committed_choices_and_wrath() {
    let store = SharedStore::default();
    let mut game = Game::load(store.clone()).unwrap();
    begin(&mut game);
    enter_and_start(&mut game);
    finish(&mut game);
    let expected = game.snapshot().town;
    drop(game);
    let restored = Game::load(store).unwrap();
    assert_eq!(restored.snapshot().mode, GameMode::Town);
    assert_eq!(restored.snapshot().town, expected);
    assert!(restored.snapshot().fight.is_none());
}

#[test]
fn selection_validates_choices_and_opening_shop_does_not_change_campaign() {
    let mut game = Game::load(SharedStore::default()).unwrap();
    assert_eq!(
        game.receive(AppCommand::Town(TownCommand::NewCampaign {
            heroine: CharacterId(2),
            goddess: GODDESSES[0],
        })),
        [AppEvent::Rejected(DomainError::InvalidChoice)]
    );
    assert_eq!(game.snapshot().mode, GameMode::Selection);
    assert!(game.snapshot().town.campaign.is_none());
    begin(&mut game);
    let original = game.snapshot().town;
    game.receive(AppCommand::OpenShop);
    assert!(game.snapshot().shop_open);
    game.receive(AppCommand::CloseShop);
    assert!(!game.snapshot().shop_open);
    assert_eq!(game.snapshot().town, original);
}

#[test]
fn combat_test_exercises_both_attack_types_without_campaign_rewards_or_writes() {
    let store = SharedStore::default();
    let mut game = Game::load(store.clone()).unwrap();
    begin(&mut game);
    let original = game.snapshot().town;
    let writes = store.0.lock().unwrap().writes;
    for _ in 0..2 {
        game.receive(AppCommand::StartCombatTest);
        assert_eq!(game.snapshot().mode, GameMode::CombatTest);
        let fight = game.snapshot().fight.unwrap();
        assert_eq!(
            fight
                .units
                .iter()
                .filter(|unit| unit.team == Team::Allies)
                .map(|unit| unit.character)
                .collect::<Vec<_>>(),
            [
                AISLINN,
                torment::catalog::FINELLA,
                torment::catalog::ATLANTA
            ]
        );
        for (id, slot) in [
            (UnitId(1), HexSlot { column: 3, row: 6 }),
            (UnitId(2), HexSlot { column: 2, row: 4 }),
            (UnitId(3), HexSlot { column: 5, row: 7 }),
        ] {
            game.receive(AppCommand::Fight(FightCommand::Place { unit: id, slot }));
        }
        game.receive(AppCommand::Fight(FightCommand::Start));
        let events = finish(&mut game);
        assert!(events.iter().any(|event| matches!(
            event,
            AppEvent::Fight(FightEvent::AttackStarted {
                attacker: UnitId(2),
                ..
            })
        )));
        assert!(events.iter().any(|event| matches!(
            event,
            AppEvent::Fight(FightEvent::ProjectileSpawned {
                attacker: UnitId(3),
                ..
            })
        )));
        assert!(!events.iter().any(|event| matches!(
            event,
            AppEvent::Saved | AppEvent::Town(TownEvent::BattleSettled { .. })
        )));
        assert_eq!(game.snapshot().mode, GameMode::Town);
        assert!(game.snapshot().last_result_is_test);
        assert_eq!(game.snapshot().last_result.unwrap().1.total_wrath, 0);
        assert_eq!(game.snapshot().town, original);
        assert_eq!(store.0.lock().unwrap().writes, writes);
    }
    game.receive(AppCommand::StartCombatTest);
    game.receive(AppCommand::Fight(FightCommand::Place {
        unit: UnitId(2),
        slot: HexSlot { column: 2, row: 4 },
    }));
    game.receive(AppCommand::Fight(FightCommand::Start));
    assert_eq!(
        game.receive(AppCommand::ReturnToTown),
        [AppEvent::ModeChanged(GameMode::Town)]
    );
    assert_eq!(game.snapshot().town, original);
    assert_eq!(store.0.lock().unwrap().writes, writes);
}

#[test]
fn equipment_backed_progression_unlocked_encounters_and_cap_are_persisted() {
    use torment::persistence::FileCampaignStore;
    let directory = support::TempDirectory::new();
    let mut game =
        Game::load(FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap())
            .unwrap();
    begin(&mut game);
    assert_eq!(
        game.receive(AppCommand::Town(TownCommand::EnterDungeon {
            encounter: EncounterId(2)
        })),
        [AppEvent::Rejected(DomainError::EncounterLocked)]
    );
    for _ in 0..2 {
        enter_and_start(&mut game);
        finish(&mut game);
    }
    for item in [ItemId(1), ItemId(2)] {
        game.receive(AppCommand::Town(TownCommand::Buy { item }));
    }
    for instance in [ItemInstanceId(1), ItemInstanceId(2)] {
        game.receive(AppCommand::Town(TownCommand::Equip {
            instance,
            character: AISLINN,
        }));
    }
    for level in 2..=3 {
        let events = game.receive(AppCommand::Town(TownCommand::EnterDungeon {
            encounter: EncounterId(level),
        }));
        assert!(
            events
                .iter()
                .any(|event| matches!(event, AppEvent::Town(TownEvent::DungeonPrepared(_))))
        );
        game.receive(AppCommand::Fight(FightCommand::Place {
            unit: UnitId(1),
            slot: HexSlot { column: 3, row: 6 },
        }));
        game.receive(AppCommand::Fight(FightCommand::Start));
        finish(&mut game);
        let (summary, reward) = game.snapshot().last_result.unwrap();
        println!(
            "Dungeon {level}: {:?}, {} ticks, {} kills, {} Wrath",
            summary.outcome, summary.elapsed_ticks, summary.enemy_kills, reward.total_wrath
        );
        assert_eq!(summary.outcome, Outcome::Victory);
        assert_eq!(summary.enemy_kills, level + 1);
        assert_eq!(reward.total_wrath, u64::from(level + 1) * 5 + 25);
    }
    assert_eq!(
        game.snapshot()
            .town
            .campaign
            .as_ref()
            .unwrap()
            .highest_unlocked,
        EncounterId(3)
    );
    assert_eq!(
        game.receive(AppCommand::Town(TownCommand::EnterDungeon {
            encounter: EncounterId(4)
        })),
        [AppEvent::Rejected(DomainError::UnknownEncounter)]
    );
    let expected = game.snapshot().town;
    drop(game);
    let game = Game::load(FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap())
        .unwrap();
    assert_eq!(game.snapshot().town, expected);
}

#[test]
fn accumulator_limits_work_retains_remainder_and_ignores_invalid_elapsed_time() {
    let mut game = Game::load(SharedStore::default()).unwrap();
    begin(&mut game);
    enter_and_start(&mut game);
    let before = game.snapshot();
    for elapsed in [f64::NAN, f64::INFINITY, -1.0] {
        assert!(game.advance(elapsed).is_empty());
        assert_eq!(game.snapshot(), before);
    }
    game.advance(0.4);
    assert_eq!(game.snapshot().fight.unwrap().ticks, 8);
    game.advance(0.0);
    assert_eq!(game.snapshot().fight.unwrap().ticks, 12);
    game.advance(0.0);
    assert_eq!(game.snapshot().fight.unwrap().ticks, 12);
}

#[test]
fn render_frame_partition_does_not_change_authoritative_combat_or_rewards() {
    let mut games = Vec::new();
    for _ in 0..3 {
        let mut game = Game::load(SharedStore::default()).unwrap();
        begin(&mut game);
        enter_and_start(&mut game);
        games.push(game);
    }
    for _ in 0..30 {
        games[0].advance(1.0 / 30.0);
    }
    for _ in 0..60 {
        games[1].advance(1.0 / 60.0);
    }
    games[2].advance(1.0);
    for _ in 0..4 {
        games[2].advance(0.0);
    }
    assert_eq!(games[0].snapshot(), games[1].snapshot());
    assert_eq!(games[0].snapshot(), games[2].snapshot());
    for game in &mut games {
        finish(game);
    }
    assert_eq!(games[0].snapshot(), games[1].snapshot());
    assert_eq!(games[0].snapshot(), games[2].snapshot());
}

#[test]
fn placement_can_be_cancelled_but_active_campaign_combat_cannot() {
    let mut game = Game::load(SharedStore::default()).unwrap();
    begin(&mut game);
    game.receive(AppCommand::Town(TownCommand::EnterDungeon {
        encounter: FIRST_ENCOUNTER,
    }));
    assert_eq!(
        game.receive(AppCommand::ReturnToTown),
        [AppEvent::ModeChanged(GameMode::Town)]
    );
    assert!(game.snapshot().fight.is_none());
    enter_and_start(&mut game);
    assert_eq!(
        game.receive(AppCommand::ReturnToTown),
        [AppEvent::Rejected(DomainError::WrongPhase)]
    );
    assert_eq!(game.snapshot().mode, GameMode::Dungeon);
}

#[test]
fn repeated_real_fights_reset_units_and_settle_each_battle_once() {
    let store = SharedStore::default();
    let mut game = Game::load(store.clone()).unwrap();
    begin(&mut game);
    let mut durations = Vec::new();
    for id in 1..=2 {
        enter_and_start(&mut game);
        assert!(
            game.snapshot()
                .fight
                .unwrap()
                .units
                .iter()
                .all(|unit| unit.health == unit.max_health)
        );
        let events = finish(&mut game);
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, AppEvent::Town(TownEvent::BattleSettled { .. })))
                .count(),
            1
        );
        let snapshot = game.snapshot();
        let (summary, reward) = snapshot.last_result.unwrap();
        assert_eq!(summary.id, BattleId(id));
        assert_eq!(reward.total_wrath, 35);
        assert_eq!(snapshot.town.campaign.unwrap().wrath, id * 35);
        durations.push(summary.elapsed_ticks);
        assert!(game.advance(100.0).is_empty());
    }
    assert_eq!(durations[0], durations[1]);
    assert_eq!(store.0.lock().unwrap().writes, 5);
}
