use torment::catalog::{self, FIRST_ENCOUNTER};
use torment::catalog::{AISLINN, GODDESSES};
use torment::domain::{BattleId, HexSlot, Outcome, UnitId};
use torment::domain::{CharacterId, DomainError, GoddessId};
use torment::domain::{ItemId, ItemInstanceId};
use torment::fight::{FightCommand, FightEngine, FightPhase, MAX_FIGHT_TICKS};
use torment::town::{TownCommand, TownEngine};

fn funded_town() -> TownEngine {
    let engine = TownEngine::new();
    let transition = engine
        .receive(TownCommand::NewCampaign {
            heroine: AISLINN,
            goddess: GODDESSES[0],
        })
        .unwrap();
    let mut campaign = transition.campaign().clone();
    campaign.wrath = 200;
    TownEngine::restore(campaign).unwrap()
}

fn apply(engine: TownEngine, command: TownCommand) -> TownEngine {
    let transition = engine.receive(command).unwrap();
    TownEngine::restore(transition.campaign().clone()).unwrap()
}

#[test]
fn staged_campaign_choice_does_not_mutate_town_before_commit() {
    let engine = TownEngine::new();
    let transition = engine
        .receive(TownCommand::NewCampaign {
            heroine: AISLINN,
            goddess: GODDESSES[2],
        })
        .unwrap();
    assert!(engine.snapshot().campaign.is_none());
    assert_eq!(transition.campaign().starting_heroine, AISLINN);
    assert_eq!(transition.campaign().goddess, GODDESSES[2]);
    assert_eq!(transition.campaign().wrath, 0);
}

#[test]
fn unknown_heroine_and_goddess_are_rejected_directly_by_town() {
    let engine = TownEngine::new();
    for (heroine, goddess) in [(CharacterId(2), GODDESSES[0]), (AISLINN, GoddessId(99))] {
        assert!(matches!(
            engine.receive(TownCommand::NewCampaign { heroine, goddess }),
            Err(DomainError::InvalidChoice)
        ));
        assert!(engine.snapshot().campaign.is_none());
    }
}

#[test]
fn invalid_restored_campaign_cannot_be_loaded_as_a_new_game() {
    let engine = TownEngine::new();
    let transition = engine
        .receive(TownCommand::NewCampaign {
            heroine: AISLINN,
            goddess: GODDESSES[0],
        })
        .unwrap();
    let mut campaign = transition.campaign().clone();
    campaign.next_battle_id.0 = 0;
    assert!(matches!(
        TownEngine::restore(campaign),
        Err(DomainError::InvalidCampaign)
    ));
}

#[test]
fn real_defeat_keeps_existing_progress_and_awards_only_confirmed_kills() {
    let engine = TownEngine::new();
    let initial = engine
        .receive(TownCommand::NewCampaign {
            heroine: AISLINN,
            goddess: GODDESSES[1],
        })
        .unwrap();
    let mut campaign = initial.campaign().clone();
    campaign.wrath = 55;
    let engine = TownEngine::restore(campaign.clone()).unwrap();
    let reservation = engine
        .receive(TownCommand::EnterDungeon {
            encounter: FIRST_ENCOUNTER,
        })
        .unwrap();
    let town = TownEngine::restore(reservation.campaign().clone()).unwrap();
    let mut battle = catalog::battle_spec(BattleId(1), FIRST_ENCOUNTER).unwrap();
    // A deliberately fragile fixture kills the melee enemy, then dies to ranged damage.
    battle.allies[0].stats.health = 1;
    battle.enemies[0].0.stats.health = 1;
    let mut fight = FightEngine::new(battle).unwrap();
    fight
        .receive(FightCommand::Place {
            unit: UnitId(1),
            slot: HexSlot { column: 3, row: 4 },
        })
        .unwrap();
    fight.receive(FightCommand::Start).unwrap();
    for _ in 0..MAX_FIGHT_TICKS {
        fight.tick();
        if fight.phase() == FightPhase::Finished {
            break;
        }
    }
    let summary = fight.snapshot().result.unwrap();
    assert_eq!(summary.outcome, Outcome::Defeat);
    assert_eq!(summary.enemy_kills, 1);
    let settlement = town.receive(TownCommand::Settle(summary.clone())).unwrap();
    let next = settlement.campaign();
    assert_eq!(next.wrath, 60);
    assert_eq!(next.roster, campaign.roster);
    assert_eq!(next.goddess, campaign.goddess);
    assert_eq!(next.highest_unlocked, campaign.highest_unlocked);
    assert_eq!(next.last_settled, Some(BattleId(1)));
    // Staging never prematurely mutates committed state.
    assert_eq!(town.snapshot().campaign.unwrap().wrath, 55);
    let committed = TownEngine::restore(next.clone()).unwrap();
    assert!(matches!(
        committed.receive(TownCommand::Settle(summary)),
        Err(DomainError::AlreadySettled)
    ));
}

#[test]
fn settlement_rejects_impossible_kills_incomplete_victory_and_invalid_duration() {
    let engine = TownEngine::new();
    let initial = engine
        .receive(TownCommand::NewCampaign {
            heroine: AISLINN,
            goddess: GODDESSES[0],
        })
        .unwrap();
    let mut campaign = initial.campaign().clone();
    campaign.next_battle_id = BattleId(2);
    let town = TownEngine::restore(campaign.clone()).unwrap();
    for (kills, ticks) in [(3, 100), (1, 100), (2, 0), (2, MAX_FIGHT_TICKS + 1)] {
        let summary = torment::domain::BattleSummary {
            id: BattleId(1),
            encounter: FIRST_ENCOUNTER,
            outcome: Outcome::Victory,
            enemy_kills: kills,
            elapsed_ticks: ticks,
        };
        assert!(matches!(
            town.receive(TownCommand::Settle(summary)),
            Err(DomainError::InvalidBattle)
        ));
        assert_eq!(town.snapshot().campaign.as_ref(), Some(&campaign));
    }
}

#[test]
fn purchase_charges_exact_price_and_insufficient_funds_never_mutate_state() {
    let town = funded_town();
    let town = apply(town, TownCommand::Buy { item: ItemId(1) });
    let snapshot = town.snapshot();
    let campaign = snapshot.campaign.unwrap();
    assert_eq!(campaign.wrath, 180);
    assert_eq!(campaign.inventory[0].instance, ItemInstanceId(1));
    assert_eq!(campaign.inventory[0].equipped_to, None);
    assert_eq!(campaign.next_item_id, ItemInstanceId(2));
    let town = TownEngine::restore(torment::town::Campaign {
        wrath: 19,
        ..campaign
    })
    .unwrap();
    let original = town.snapshot();
    assert!(matches!(
        town.receive(TownCommand::Buy { item: ItemId(1) }),
        Err(DomainError::InsufficientWrath)
    ));
    assert!(matches!(
        town.receive(TownCommand::Buy { item: ItemId(99) }),
        Err(DomainError::UnknownItem)
    ));
    assert_eq!(town.snapshot(), original);
}

#[test]
fn equipment_requires_owned_instance_and_female_campaign_roster_member() {
    let town = apply(funded_town(), TownCommand::Buy { item: ItemId(1) });
    for character in [
        catalog::SILENCER,
        catalog::FINELLA,
        catalog::ATLANTA,
        CharacterId(999),
    ] {
        assert!(matches!(
            town.receive(TownCommand::Equip {
                instance: ItemInstanceId(1),
                character
            }),
            Err(DomainError::InvalidRecipient)
        ));
    }
    assert!(matches!(
        town.receive(TownCommand::Equip {
            instance: ItemInstanceId(99),
            character: AISLINN
        }),
        Err(DomainError::UnknownItem)
    ));
    assert!(
        town.snapshot().campaign.unwrap().inventory[0]
            .equipped_to
            .is_none()
    );
}

#[test]
fn two_item_limit_and_duplicate_equipped_definition_are_enforced() {
    let mut town = funded_town();
    for item in [ItemId(1), ItemId(1), ItemId(2), ItemId(3)] {
        town = apply(town, TownCommand::Buy { item });
    }
    town = apply(
        town,
        TownCommand::Equip {
            instance: ItemInstanceId(1),
            character: AISLINN,
        },
    );
    assert!(matches!(
        town.receive(TownCommand::Equip {
            instance: ItemInstanceId(2),
            character: AISLINN
        }),
        Err(DomainError::EquipmentFull)
    ));
    town = apply(
        town,
        TownCommand::Equip {
            instance: ItemInstanceId(3),
            character: AISLINN,
        },
    );
    let full = town.snapshot();
    assert!(matches!(
        town.receive(TownCommand::Equip {
            instance: ItemInstanceId(4),
            character: AISLINN
        }),
        Err(DomainError::EquipmentFull)
    ));
    assert_eq!(town.snapshot(), full);
    town = apply(
        town,
        TownCommand::Unequip {
            instance: ItemInstanceId(1),
        },
    );
    town = apply(
        town,
        TownCommand::Equip {
            instance: ItemInstanceId(4),
            character: AISLINN,
        },
    );
    assert_eq!(
        town.snapshot()
            .campaign
            .unwrap()
            .inventory
            .iter()
            .filter(|owned| owned.equipped_to.is_some())
            .count(),
        2
    );
}

#[test]
fn invalid_equipment_in_save_is_rejected_before_campaign_restore() {
    let town = apply(funded_town(), TownCommand::Buy { item: ItemId(1) });
    let original = town.snapshot().campaign.unwrap();
    for recipient in [catalog::SILENCER, catalog::FINELLA] {
        let mut campaign = original.clone();
        campaign.inventory[0].equipped_to = Some(recipient);
        assert!(matches!(
            TownEngine::restore(campaign),
            Err(DomainError::InvalidCampaign)
        ));
    }
    let mut campaign = original.clone();
    campaign.inventory.push(campaign.inventory[0].clone());
    assert!(matches!(
        TownEngine::restore(campaign),
        Err(DomainError::InvalidCampaign)
    ));
}

#[test]
fn overflowing_currency_and_persisted_identifiers_are_rejected_without_mutation() {
    let baseline = funded_town().snapshot().campaign.unwrap();
    let town = TownEngine::restore(torment::town::Campaign {
        wrath: u64::MAX,
        next_battle_id: BattleId(2),
        ..baseline.clone()
    })
    .unwrap();
    let before = town.snapshot();
    let summary = torment::domain::BattleSummary {
        id: BattleId(1),
        encounter: FIRST_ENCOUNTER,
        outcome: Outcome::Victory,
        enemy_kills: 2,
        elapsed_ticks: 100,
    };
    assert!(matches!(
        town.receive(TownCommand::Settle(summary)),
        Err(DomainError::Overflow)
    ));
    assert_eq!(town.snapshot(), before);
    let town = TownEngine::restore(torment::town::Campaign {
        next_battle_id: BattleId(u64::MAX),
        ..baseline.clone()
    })
    .unwrap();
    let before = town.snapshot();
    assert!(matches!(
        town.receive(TownCommand::EnterDungeon {
            encounter: FIRST_ENCOUNTER
        }),
        Err(DomainError::Overflow)
    ));
    assert_eq!(town.snapshot(), before);
    let town = TownEngine::restore(torment::town::Campaign {
        next_item_id: ItemInstanceId(u64::MAX),
        ..baseline
    })
    .unwrap();
    let before = town.snapshot();
    assert!(matches!(
        town.receive(TownCommand::Buy { item: ItemId(1) }),
        Err(DomainError::Overflow)
    ));
    assert_eq!(town.snapshot(), before);
}

#[test]
fn draws_keep_progress_and_award_kills_but_never_victory_bonus_or_unlock() {
    let baseline = funded_town().snapshot().campaign.unwrap();
    let town = TownEngine::restore(torment::town::Campaign {
        next_battle_id: BattleId(2),
        ..baseline.clone()
    })
    .unwrap();
    let summary = torment::domain::BattleSummary {
        id: BattleId(1),
        encounter: FIRST_ENCOUNTER,
        outcome: Outcome::Draw,
        enemy_kills: 1,
        elapsed_ticks: 1,
    };
    let transition = town.receive(TownCommand::Settle(summary)).unwrap();
    assert_eq!(transition.campaign().wrath, baseline.wrath + 5);
    assert_eq!(
        transition.campaign().highest_unlocked,
        baseline.highest_unlocked
    );
    assert_eq!(transition.campaign().inventory, baseline.inventory);
}
