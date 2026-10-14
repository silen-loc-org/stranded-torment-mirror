mod support;

use std::fs;
use std::path::PathBuf;
use support::TempDirectory;
use torment::app::{AppCommand, AppEvent, Game, GameMode, SaveStatus};
use torment::catalog::{AISLINN, GODDESSES};
use torment::domain::*;
use torment::persistence::{
    CampaignStore, FileCampaignStore, LoadOutcome, SAVE_VERSION, SaveDocument,
};
use torment::town::{Campaign, OwnedItem, TownCommand, TownEngine};

fn campaign() -> Campaign {
    TownEngine::new()
        .receive(TownCommand::NewCampaign {
            heroine: AISLINN,
            goddess: GODDESSES[2],
        })
        .unwrap()
        .campaign()
        .clone()
}

fn store(directory: &TempDirectory) -> FileCampaignStore {
    FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap()
}

fn version_one_bytes(campaign: Campaign) -> Vec<u8> {
    let mut value = serde_json::to_value(SaveDocument {
        version: 1,
        campaign,
    })
    .unwrap();
    value["campaign"]
        .as_object_mut()
        .unwrap()
        .remove("battle_reports");
    serde_json::to_vec_pretty(&value).unwrap()
}

#[test]
fn campaign_round_trip_preserves_choices_large_ids_wrath_and_equipment() {
    let directory = TempDirectory::new();
    let mut disk = store(&directory);
    let mut expected = campaign();
    expected.wrath = (1_u64 << 54) + 3;
    expected.next_battle_id = BattleId((1_u64 << 54) + 5);
    expected.last_settled = Some(BattleId((1_u64 << 54) + 4));
    expected.inventory = torment::catalog::ITEMS
        .iter()
        .enumerate()
        .map(|(index, item)| OwnedItem {
            instance: ItemInstanceId(index as u64 + 1),
            item: item.id,
            equipped_to: Some(AISLINN),
        })
        .collect();
    expected.next_item_id = ItemInstanceId(7);
    disk.save(&expected).unwrap();
    let bytes = fs::read(directory.path().join("campaign.json")).unwrap();
    let document: SaveDocument = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(document.version, SAVE_VERSION);
    assert_eq!(document.campaign, expected);
    drop(disk);
    assert_eq!(
        store(&directory).load().unwrap(),
        LoadOutcome::Loaded(expected)
    );
}

#[test]
fn each_starting_heroine_choice_survives_a_file_save_and_reload() {
    let directory = TempDirectory::new();
    let mut disk = store(&directory);
    for heroine in torment::catalog::HEROINE_IDS {
        let selected = TownEngine::new()
            .receive(TownCommand::NewCampaign {
                heroine,
                goddess: GODDESSES[1],
            })
            .unwrap()
            .campaign()
            .clone();
        disk.save(&selected).unwrap();
        assert_eq!(disk.load().unwrap(), LoadOutcome::Loaded(selected.clone()));
        assert_eq!(selected.starting_heroine, heroine);
        assert_eq!(selected.roster, [heroine]);
    }
}

#[test]
fn version_one_campaign_migrates_without_recruiting_or_losing_progress() {
    let directory = TempDirectory::new();
    let mut disk = store(&directory);
    let mut expected = campaign();
    expected.wrath = 87;
    expected.highest_unlocked = EncounterId(2);
    expected.next_battle_id = BattleId(4);
    expected.last_settled = Some(BattleId(3));
    expected.inventory = vec![OwnedItem {
        instance: ItemInstanceId(1),
        item: ItemId(1),
        equipped_to: Some(AISLINN),
    }];
    expected.next_item_id = ItemInstanceId(2);
    let old_bytes = version_one_bytes(expected.clone());
    fs::write(directory.path().join("campaign.json"), &old_bytes).unwrap();

    assert_eq!(disk.load().unwrap(), LoadOutcome::Loaded(expected.clone()));
    disk.save(&expected).unwrap();

    let current: SaveDocument =
        serde_json::from_slice(&fs::read(directory.path().join("campaign.json")).unwrap()).unwrap();
    assert_eq!(current.version, SAVE_VERSION);
    assert_eq!(current.campaign, expected);
    assert_eq!(
        fs::read(directory.path().join("campaign.json.bak")).unwrap(),
        old_bytes
    );
}

#[test]
fn version_one_backup_is_migrated_only_after_explicit_recovery() {
    let directory = TempDirectory::new();
    let old_campaign = Campaign {
        wrath: 42,
        ..campaign()
    };
    let old_backup = version_one_bytes(old_campaign.clone());
    fs::write(directory.path().join("campaign.json"), b"corrupt primary").unwrap();
    fs::write(directory.path().join("campaign.json.bak"), &old_backup).unwrap();

    let store = store(&directory);
    let mut game = Game::load(store).unwrap();
    assert_eq!(game.snapshot().mode, GameMode::Recovery);
    assert!(game.snapshot().backup_available);
    assert!(game.snapshot().town.campaign.is_none());
    assert!(
        game.receive(AppCommand::RecoverBackup)
            .contains(&AppEvent::Saved)
    );
    assert_eq!(game.snapshot().town.campaign, Some(old_campaign.clone()));
    drop(game);

    let primary: SaveDocument =
        serde_json::from_slice(&fs::read(directory.path().join("campaign.json")).unwrap()).unwrap();
    assert_eq!(primary.version, SAVE_VERSION);
    assert_eq!(primary.campaign, old_campaign);
    assert_eq!(
        fs::read(directory.path().join("campaign.json.bak")).unwrap(),
        old_backup
    );
}

#[test]
fn invalid_persisted_battle_report_requires_recovery() {
    let directory = TempDirectory::new();
    let mut disk = store(&directory);
    let mut invalid = campaign();
    invalid.next_battle_id = BattleId(2);
    invalid.last_settled = Some(BattleId(1));
    invalid.battle_reports = vec![BattleReport {
        summary: BattleSummary {
            id: BattleId(1),
            encounter: torment::catalog::FIRST_ENCOUNTER,
            outcome: Outcome::Victory,
            enemy_kills: 2,
            elapsed_ticks: 100,
        },
        reward: RewardBreakdown {
            kill_wrath: 10,
            victory_wrath: 0,
            total_wrath: 10,
        },
    }];
    let bytes = serde_json::to_vec(&SaveDocument {
        version: SAVE_VERSION,
        campaign: invalid.clone(),
    })
    .unwrap();
    fs::write(directory.path().join("campaign.json"), &bytes).unwrap();

    assert!(matches!(
        disk.load().unwrap(),
        LoadOutcome::RecoveryRequired { backup: None, .. }
    ));
    assert!(disk.save(&campaign()).is_err());
    assert_eq!(
        fs::read(directory.path().join("campaign.json")).unwrap(),
        bytes
    );
}

#[test]
fn test_campaign_fixture_seeds_an_isolated_store_without_touching_normal_save() {
    let test_directory = TempDirectory::new();
    let normal_directory = TempDirectory::new();
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/campaign-with-finella.json");
    let fixture_bytes = fs::read(&fixture).unwrap();

    let mut normal = store(&normal_directory);
    normal.save(&campaign()).unwrap();
    let normal_save = fs::read(normal_directory.path().join("campaign.json")).unwrap();

    let mut test_store = FileCampaignStore::for_test_campaign_at(
        test_directory.path().to_path_buf(),
        fixture.clone(),
    )
    .unwrap();
    assert!(test_store.is_test_campaign());
    let seeded = match test_store.load().unwrap() {
        LoadOutcome::Loaded(campaign) => campaign,
        outcome => panic!("test fixture was not loaded: {outcome:?}"),
    };
    assert_eq!(seeded.starting_heroine, AISLINN);
    assert_eq!(seeded.roster, [AISLINN, torment::catalog::FINELLA]);
    assert_eq!(seeded.wrath, 100);
    let changed = Campaign {
        wrath: 65,
        ..seeded
    };
    test_store.save(&changed).unwrap();
    drop(test_store);

    let reopened = FileCampaignStore::for_test_campaign_at(
        test_directory.path().to_path_buf(),
        fixture.clone(),
    )
    .unwrap();
    assert_eq!(reopened.load().unwrap(), LoadOutcome::Loaded(changed));
    assert!(reopened.is_test_campaign());
    assert_eq!(fs::read(&fixture).unwrap(), fixture_bytes);
    assert_eq!(
        fs::read(normal_directory.path().join("campaign.json")).unwrap(),
        normal_save
    );
}

#[test]
fn corrupt_test_campaign_is_not_silently_reseeded_from_fixture() {
    let test_directory = TempDirectory::new();
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/campaign-with-finella.json");
    let store = FileCampaignStore::for_test_campaign_at(
        test_directory.path().to_path_buf(),
        fixture.clone(),
    )
    .unwrap();
    drop(store);

    let corrupt = b"bad local test save";
    fs::write(test_directory.path().join("campaign.json"), corrupt).unwrap();
    let store =
        FileCampaignStore::for_test_campaign_at(test_directory.path().to_path_buf(), fixture)
            .unwrap();
    assert!(matches!(
        store.load().unwrap(),
        LoadOutcome::RecoveryRequired { backup: None, .. }
    ));
    assert_eq!(
        fs::read(test_directory.path().join("campaign.json")).unwrap(),
        corrupt
    );
}

#[test]
fn absent_save_is_selection_but_corrupt_save_requires_non_destructive_recovery() {
    let directory = TempDirectory::new();
    let store = store(&directory);
    assert_eq!(store.load().unwrap(), LoadOutcome::Missing);
    let invalid = b"not json";
    fs::write(directory.path().join("campaign.json"), invalid).unwrap();
    let mut game = Game::load(store).unwrap();
    assert_eq!(game.snapshot().mode, GameMode::Recovery);
    assert_eq!(game.snapshot().save_status, SaveStatus::RecoveryRequired);
    assert!(!game.snapshot().backup_available);
    assert_eq!(
        game.receive(AppCommand::Town(TownCommand::NewCampaign {
            heroine: AISLINN,
            goddess: GODDESSES[0]
        })),
        [AppEvent::Rejected(DomainError::WrongPhase)]
    );
    assert_eq!(
        fs::read(directory.path().join("campaign.json")).unwrap(),
        invalid
    );
}

#[test]
fn future_version_and_invalid_catalog_references_never_overwrite_primary() {
    let directory = TempDirectory::new();
    let mut store = store(&directory);
    let expected = campaign();
    for document in [
        SaveDocument {
            version: SAVE_VERSION + 1,
            campaign: expected.clone(),
        },
        SaveDocument {
            version: SAVE_VERSION,
            campaign: Campaign {
                goddess: GoddessId(999),
                ..expected.clone()
            },
        },
    ] {
        let bytes = serde_json::to_vec(&document).unwrap();
        fs::write(directory.path().join("campaign.json"), &bytes).unwrap();
        assert!(matches!(
            store.load().unwrap(),
            LoadOutcome::RecoveryRequired { backup: None, .. }
        ));
        assert!(store.save(&expected).is_err());
        assert_eq!(
            fs::read(directory.path().join("campaign.json")).unwrap(),
            bytes
        );
    }
}

#[test]
fn stale_temp_does_not_replace_committed_save_or_create_a_new_campaign() {
    let directory = TempDirectory::new();
    let mut store = store(&directory);
    fs::write(directory.path().join("campaign.json.tmp"), b"partial").unwrap();
    assert_eq!(store.load().unwrap(), LoadOutcome::Missing);
    let expected = campaign();
    store.save(&expected).unwrap();
    fs::write(
        directory.path().join("campaign.json.tmp"),
        b"another partial",
    )
    .unwrap();
    assert_eq!(store.load().unwrap(), LoadOutcome::Loaded(expected));
}

#[test]
fn backup_remains_last_valid_save_and_explicit_recovery_restores_it() {
    let directory = TempDirectory::new();
    let mut disk = store(&directory);
    let previous = campaign();
    disk.save(&previous).unwrap();
    let current = Campaign {
        wrath: 35,
        ..previous.clone()
    };
    disk.save(&current).unwrap();
    let backup_bytes = fs::read(directory.path().join("campaign.json.bak")).unwrap();
    let backup: SaveDocument = serde_json::from_slice(&backup_bytes).unwrap();
    assert_eq!(backup.campaign, previous);
    fs::write(directory.path().join("campaign.json"), b"corrupt primary").unwrap();
    assert!(disk.save(&current).is_err());
    assert_eq!(
        fs::read(directory.path().join("campaign.json.bak")).unwrap(),
        backup_bytes
    );
    let mut game = Game::load(disk).unwrap();
    assert!(game.snapshot().backup_available);
    assert!(
        game.receive(AppCommand::RecoverBackup)
            .contains(&AppEvent::Saved)
    );
    assert_eq!(game.snapshot().mode, GameMode::Town);
    assert_eq!(game.snapshot().town.campaign, Some(previous.clone()));
    drop(game);
    assert_eq!(
        store(&directory).load().unwrap(),
        LoadOutcome::Loaded(previous)
    );
    assert_eq!(
        fs::read(directory.path().join("campaign.json.bak")).unwrap(),
        backup_bytes
    );
}

#[test]
fn reset_consent_does_not_overwrite_until_new_choices_are_committed() {
    let directory = TempDirectory::new();
    let disk = store(&directory);
    let path = directory.path().join("campaign.json");
    fs::write(&path, b"unreadable save").unwrap();
    let mut game = Game::load(disk).unwrap();
    game.receive(AppCommand::ConfirmStartOver);
    assert_eq!(game.snapshot().mode, GameMode::Selection);
    assert_eq!(fs::read(&path).unwrap(), b"unreadable save");
    assert!(
        game.receive(AppCommand::Town(TownCommand::NewCampaign {
            heroine: AISLINN,
            goddess: GODDESSES[0]
        }))
        .contains(&AppEvent::Saved)
    );
    assert_eq!(game.snapshot().mode, GameMode::Town);
    let document: SaveDocument = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(document.campaign.goddess, GODDESSES[0]);
}

#[test]
fn failed_recovery_keeps_primary_and_backup_and_retry_restores_once() {
    let directory = TempDirectory::new();
    let mut disk = store(&directory);
    let expected = campaign();
    disk.save(&expected).unwrap();
    disk.save(&Campaign {
        wrath: 35,
        ..expected.clone()
    })
    .unwrap();
    fs::write(directory.path().join("campaign.json"), b"corrupt").unwrap();
    let backup = fs::read(directory.path().join("campaign.json.bak")).unwrap();
    let mut game = Game::load(disk).unwrap();
    fs::create_dir(directory.path().join("campaign.json.tmp")).unwrap();
    let events = game.receive(AppCommand::RecoverBackup);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AppEvent::SaveFailed(_)))
    );
    assert!(!events.contains(&AppEvent::Saved));
    assert_eq!(game.snapshot().mode, GameMode::SaveBlocked);
    assert!(game.snapshot().town.campaign.is_none());
    assert_eq!(
        fs::read(directory.path().join("campaign.json")).unwrap(),
        b"corrupt"
    );
    assert_eq!(
        fs::read(directory.path().join("campaign.json.bak")).unwrap(),
        backup
    );
    fs::remove_dir(directory.path().join("campaign.json.tmp")).unwrap();
    assert!(
        game.receive(AppCommand::RetrySave)
            .contains(&AppEvent::Saved)
    );
    assert_eq!(game.snapshot().town.campaign, Some(expected));
    assert_eq!(game.snapshot().save_status, SaveStatus::Saved);
}

#[test]
fn another_writer_cannot_lock_the_same_campaign_until_owner_drops() {
    let directory = TempDirectory::new();
    let owner = store(&directory);
    let error = FileCampaignStore::at_directory(directory.path().to_path_buf())
        .err()
        .unwrap();
    assert!(error.message.contains("Another Torment process"));
    assert!(!directory.path().join("campaign.json").exists());
    drop(owner);
    assert!(FileCampaignStore::at_directory(directory.path().to_path_buf()).is_ok());
}

#[test]
fn missing_primary_with_backup_requires_recovery_and_future_backup_is_not_offered() {
    let directory = TempDirectory::new();
    let mut disk = store(&directory);
    let document = SaveDocument {
        version: SAVE_VERSION,
        campaign: campaign(),
    };
    let path = directory.path().join("campaign.json.bak");
    fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
    assert!(matches!(
        disk.load().unwrap(),
        LoadOutcome::RecoveryRequired {
            backup: Some(_),
            ..
        }
    ));
    assert!(disk.save(&document.campaign).is_err());
    fs::write(
        &path,
        serde_json::to_vec(&SaveDocument {
            version: SAVE_VERSION + 1,
            ..document
        })
        .unwrap(),
    )
    .unwrap();
    assert!(matches!(
        disk.load().unwrap(),
        LoadOutcome::RecoveryRequired { backup: None, .. }
    ));
}

#[test]
fn failed_backup_replacement_cannot_publish_a_new_primary() {
    let directory = TempDirectory::new();
    let mut disk = store(&directory);
    let previous = campaign();
    disk.save(&previous).unwrap();
    let bytes = fs::read(directory.path().join("campaign.json")).unwrap();
    fs::create_dir(directory.path().join("campaign.json.bak")).unwrap();
    let next = Campaign {
        wrath: 35,
        ..previous.clone()
    };
    assert!(disk.save(&next).is_err());
    assert_eq!(
        fs::read(directory.path().join("campaign.json")).unwrap(),
        bytes
    );
    assert_eq!(disk.load().unwrap(), LoadOutcome::Loaded(previous));
    fs::remove_dir(directory.path().join("campaign.json.bak")).unwrap();
    disk.save(&next).unwrap();
    assert_eq!(disk.load().unwrap(), LoadOutcome::Loaded(next));
}
