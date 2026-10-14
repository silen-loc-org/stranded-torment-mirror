//! Small coordinator: owns engines and storage, never rendering objects.

use crate::domain::*;
use crate::fight::{
    FightCommand, FightEngine, FightEvent, FightPhase, FightSnapshot, TICKS_PER_SECOND,
};
use crate::persistence::{CampaignStore, LoadOutcome, SaveError};
use crate::town::{Campaign, TownCommand, TownEngine, TownEvent, TownSnapshot, TownTransition};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Selection,
    Town,
    Dungeon,
    CombatTest,
    SaveBlocked,
    Recovery,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{self, AISLINN, FIRST_ENCOUNTER, GODDESSES};
    use crate::persistence::FileCampaignStore;
    use crate::town::OwnedItem;

    mod support {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/mod.rs"));
    }

    #[test]
    fn twenty_real_two_hero_win_loss_restarts_preserve_reports_and_progress() {
        let directory = support::TempDirectory::new();
        let transition = TownEngine::new()
            .receive(TownCommand::NewCampaign {
                heroine: AISLINN,
                goddess: GODDESSES[1],
            })
            .unwrap();
        let mut initial = transition.campaign().clone();
        initial.roster.push(crate::catalog::FINELLA);
        initial.wrath = 100;
        initial.inventory = vec![
            OwnedItem {
                instance: ItemInstanceId(1),
                item: ItemId(1),
                equipped_to: Some(AISLINN),
            },
            OwnedItem {
                instance: ItemInstanceId(2),
                item: ItemId(2),
                equipped_to: Some(AISLINN),
            },
        ];
        initial.next_item_id = ItemInstanceId(3);
        let mut disk = FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap();
        disk.save(&initial).unwrap();
        drop(disk);
        let mut expected_wrath = initial.wrath;
        for cycle in 0..20 {
            let mut game = Game::load(
                FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap(),
            )
            .unwrap();
            game.receive(AppCommand::Town(TownCommand::EnterDungeon {
                encounter: FIRST_ENCOUNTER,
            }));
            if cycle % 2 == 1 {
                // Test-only wound fixture, not a public result/cheat command:
                // deploy both recruited heroines, kill one enemy, then lose.
                let mut spec = game.active_battle.as_ref().unwrap().clone();
                for ally in &mut spec.allies {
                    ally.stats.health = 1;
                    ally.stats.attack_range = 10.0;
                }
                spec.allies[0].stats.damage = 0;
                spec.allies[1].stats.damage = 100;
                spec.enemies[0].0.stats.health = 1;
                spec.enemies[1].1 = HexSlot { column: 8, row: 4 };
                spec.enemies[1].0.attack = AttackKind::Melee;
                for (enemy, _) in &mut spec.enemies {
                    enemy.stats.attack_range = 10.0;
                    enemy.stats.damage = 100;
                }
                game.fight = Some(FightEngine::new(spec).unwrap());
            }
            let (aislinn_slot, finella_slot) = if cycle % 2 == 1 {
                (HexSlot { column: 8, row: 5 }, HexSlot { column: 3, row: 5 })
            } else {
                (HexSlot { column: 3, row: 6 }, HexSlot { column: 4, row: 7 })
            };
            game.receive(AppCommand::Fight(FightCommand::Place {
                unit: UnitId(1),
                slot: aislinn_slot,
            }));
            game.receive(AppCommand::Fight(FightCommand::Place {
                unit: UnitId(2),
                slot: finella_slot,
            }));
            game.receive(AppCommand::Fight(FightCommand::Start));
            let mut damage_seen = false;
            let mut deaths = 0;
            for _ in 0..crate::fight::MAX_FIGHT_TICKS {
                let events = game.advance(1.0 / f64::from(TICKS_PER_SECOND));
                damage_seen |= events
                    .iter()
                    .any(|event| matches!(event, AppEvent::Fight(FightEvent::Damaged { .. })));
                deaths += events
                    .iter()
                    .filter(|event| matches!(event, AppEvent::Fight(FightEvent::Died { .. })))
                    .count();
                if game.mode != GameMode::Dungeon {
                    break;
                }
            }
            assert!(damage_seen && deaths >= 2);
            assert_eq!(game.mode, GameMode::Town);
            assert_eq!(game.save_status, SaveStatus::Saved);
            let (summary, reward) = game.last_result.as_ref().unwrap();
            assert_eq!(summary.id, BattleId(cycle + 1));
            assert_eq!(
                summary.outcome,
                if cycle % 2 == 0 {
                    Outcome::Victory
                } else {
                    Outcome::Defeat
                }
            );
            assert_eq!(reward.total_wrath, if cycle % 2 == 0 { 35 } else { 5 });
            let expected = game.snapshot().town.campaign.unwrap();
            assert_eq!(expected.battle_reports.len(), cycle as usize + 1);
            assert_eq!(expected.battle_reports[0].summary.id, BattleId(cycle + 1));
            assert_eq!(expected.battle_reports[0].summary.outcome, summary.outcome);
            expected_wrath += reward.total_wrath;
            assert_eq!(expected.wrath, expected_wrath);
            assert_eq!(expected.goddess, initial.goddess);
            assert_eq!(expected.roster, initial.roster);
            assert_eq!(expected.inventory, initial.inventory);
            assert_eq!(expected.highest_unlocked, EncounterId(2));
            assert_eq!(expected.next_item_id, initial.next_item_id);
            assert!(game.advance(100.0).is_empty());
            drop(game);
            let reloaded = Game::load(
                FileCampaignStore::at_directory(directory.path().to_path_buf()).unwrap(),
            )
            .unwrap();
            assert_eq!(reloaded.mode, GameMode::Town);
            assert!(reloaded.fight.is_none());
            assert_eq!(reloaded.snapshot().town.campaign, Some(expected));
        }
        assert_eq!(expected_wrath, 500);
        assert_eq!(catalog::gender(AISLINN), Some(Gender::Female));
        println!(
            "20/20 real two-hero fight + disk restart cycles passed: 10 victories, 10 defeats, retained roster/equipment/reports, final Wrath {expected_wrath}"
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveStatus {
    NotCreated,
    Saved,
    Failed,
    RecoveryRequired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TownDestination {
    Square,
    Marketplace,
    Inventory,
    Recruitment,
    Library,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppCommand {
    Town(TownCommand),
    Fight(FightCommand),
    OpenMarketplace,
    OpenInventory,
    OpenRecruitment,
    OpenLibrary,
    ReturnToTown,
    DismissResult,
    RetrySave,
    RecoverBackup,
    ConfirmStartOver,
    StartCombatTest,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppEvent {
    Town(TownEvent),
    Fight(FightEvent),
    Saved,
    SaveFailed(String),
    Rejected(DomainError),
    ModeChanged(GameMode),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppSnapshot {
    pub mode: GameMode,
    pub town_destination: TownDestination,
    pub is_test_campaign: bool,
    pub town: TownSnapshot,
    pub fight: Option<FightSnapshot>,
    pub last_result: Option<(BattleSummary, RewardBreakdown)>,
    pub message: Option<String>,
    pub save_status: SaveStatus,
    pub backup_available: bool,
    pub last_result_is_test: bool,
}

pub struct Game<S: CampaignStore> {
    town: TownEngine,
    fight: Option<FightEngine>,
    active_battle: Option<BattleSpec>,
    store: S,
    mode: GameMode,
    town_destination: TownDestination,
    is_test_campaign: bool,
    pending: Option<TownTransition>,
    accumulator: f64,
    last_result: Option<(BattleSummary, RewardBreakdown)>,
    message: Option<String>,
    save_status: SaveStatus,
    recovery_backup: Option<Campaign>,
    recovery_write: bool,
    last_result_is_test: bool,
}

impl<S: CampaignStore> Game<S> {
    pub fn load(store: S) -> Result<Self, SaveError> {
        let is_test_campaign = store.is_test_campaign();
        let loaded = store.load()?;
        let (town, mode, save_status, recovery_backup, message) = match loaded {
            LoadOutcome::Missing => (
                TownEngine::new(),
                GameMode::Selection,
                SaveStatus::NotCreated,
                None,
                None,
            ),
            LoadOutcome::Loaded(campaign) => (
                TownEngine::restore(campaign).map_err(|error| SaveError {
                    message: format!("Invalid campaign: {error}"),
                })?,
                GameMode::Town,
                SaveStatus::Saved,
                None,
                None,
            ),
            LoadOutcome::RecoveryRequired { backup, reason } => (
                TownEngine::new(),
                GameMode::Recovery,
                SaveStatus::RecoveryRequired,
                backup,
                Some(reason),
            ),
        };
        Ok(Self {
            town,
            fight: None,
            active_battle: None,
            store,
            mode,
            town_destination: TownDestination::Square,
            is_test_campaign,
            pending: None,
            accumulator: 0.0,
            last_result: None,
            message,
            save_status,
            recovery_backup,
            recovery_write: false,
            last_result_is_test: false,
        })
    }

    pub fn receive(&mut self, command: AppCommand) -> Vec<AppEvent> {
        if self.pending.is_some() {
            return if command == AppCommand::RetrySave {
                self.persist_pending()
            } else {
                self.reject(DomainError::Busy)
            };
        }
        if self.mode == GameMode::Recovery {
            return match command {
                AppCommand::RecoverBackup => {
                    let Some(campaign) = self.recovery_backup.clone() else {
                        return self.reject(DomainError::InvalidCampaign);
                    };
                    match self.town.stage_restore(campaign) {
                        Ok(transition) => {
                            self.pending = Some(transition);
                            self.recovery_write = true;
                            self.persist_pending()
                        }
                        Err(error) => self.reject(error),
                    }
                }
                AppCommand::ConfirmStartOver => {
                    // Consent only: original files remain untouched until a new
                    // heroine/goddess choice is successfully persisted.
                    self.mode = GameMode::Selection;
                    self.recovery_write = true;
                    self.save_status = SaveStatus::NotCreated;
                    self.message = Some("Choose a heroine and goddess to replace the unreadable campaign. Nothing has been overwritten yet.".into());
                    vec![AppEvent::ModeChanged(self.mode)]
                }
                _ => self.reject(DomainError::WrongPhase),
            };
        }
        self.message = None;
        match command {
            AppCommand::Town(command) => self.receive_town(command),
            AppCommand::Fight(command) => self.receive_fight(command),
            AppCommand::OpenMarketplace
                if self.mode == GameMode::Town
                    && self.town_destination == TownDestination::Square =>
            {
                self.town_destination = TownDestination::Marketplace;
                Vec::new()
            }
            AppCommand::OpenInventory
                if self.mode == GameMode::Town
                    && self.town_destination == TownDestination::Square =>
            {
                self.town_destination = TownDestination::Inventory;
                Vec::new()
            }
            AppCommand::OpenRecruitment
                if self.mode == GameMode::Town
                    && self.town_destination == TownDestination::Square =>
            {
                self.town_destination = TownDestination::Recruitment;
                Vec::new()
            }
            AppCommand::OpenLibrary
                if self.mode == GameMode::Town
                    && self.town_destination == TownDestination::Square =>
            {
                self.town_destination = TownDestination::Library;
                Vec::new()
            }
            AppCommand::DismissResult if self.mode == GameMode::Town => {
                self.last_result = None;
                self.last_result_is_test = false;
                Vec::new()
            }
            AppCommand::ReturnToTown
                if self.mode == GameMode::Town
                    && self.town_destination != TownDestination::Square =>
            {
                self.town_destination = TownDestination::Square;
                Vec::new()
            }
            AppCommand::ReturnToTown
                if self.mode == GameMode::CombatTest
                    || (self.mode == GameMode::Dungeon
                        && self
                            .fight
                            .as_ref()
                            .is_some_and(|fight| fight.phase() == FightPhase::Placement)) =>
            {
                self.fight = None;
                self.active_battle = None;
                self.mode = GameMode::Town;
                self.accumulator = 0.0;
                vec![AppEvent::ModeChanged(self.mode)]
            }
            AppCommand::StartCombatTest
                if self.mode == GameMode::Town
                    && self.town_destination == TownDestination::Square =>
            {
                let spec =
                    crate::catalog::test_battle_spec().expect("valid static combat-test catalog");
                self.fight =
                    Some(FightEngine::new(spec.clone()).expect("validated combat-test loadout"));
                self.active_battle = Some(spec);
                self.mode = GameMode::CombatTest;
                self.accumulator = 0.0;
                self.last_result = None;
                self.last_result_is_test = false;
                vec![AppEvent::ModeChanged(self.mode)]
            }
            _ => self.reject(DomainError::WrongPhase),
        }
    }

    fn receive_town(&mut self, command: TownCommand) -> Vec<AppEvent> {
        let allowed = match &command {
            TownCommand::NewCampaign { .. } => self.mode == GameMode::Selection,
            TownCommand::EnterDungeon { .. } => {
                self.mode == GameMode::Town && self.town_destination == TownDestination::Square
            }
            TownCommand::Recruit { .. } => {
                self.mode == GameMode::Town && self.town_destination == TownDestination::Recruitment
            }
            TownCommand::Buy { .. } => {
                self.mode == GameMode::Town && self.town_destination == TownDestination::Marketplace
            }
            TownCommand::Equip { .. } | TownCommand::Unequip { .. } => {
                self.mode == GameMode::Town && self.town_destination == TownDestination::Inventory
            }
            // Only observed engine completion can enter the settlement path.
            TownCommand::Settle(_) => false,
        };
        if !allowed {
            return self.reject(DomainError::WrongPhase);
        }
        self.stage(command)
    }

    fn receive_fight(&mut self, command: FightCommand) -> Vec<AppEvent> {
        if !matches!(self.mode, GameMode::Dungeon | GameMode::CombatTest) {
            return self.reject(DomainError::WrongPhase);
        }
        let Some(fight) = &mut self.fight else {
            return self.reject(DomainError::WrongPhase);
        };
        match fight.receive(command) {
            Ok(events) => events.into_iter().map(AppEvent::Fight).collect(),
            Err(error) => self.reject(error),
        }
    }

    fn stage(&mut self, command: TownCommand) -> Vec<AppEvent> {
        match self.town.receive(command) {
            Ok(transition) => {
                self.pending = Some(transition);
                self.persist_pending()
            }
            Err(error) => self.reject(error),
        }
    }

    fn persist_pending(&mut self) -> Vec<AppEvent> {
        let Some(transition) = self.pending.as_ref() else {
            return self.reject(DomainError::WrongPhase);
        };
        let saved = if self.recovery_write {
            self.store.recover(transition.campaign())
        } else {
            self.store.save(transition.campaign())
        };
        if let Err(error) = saved {
            self.mode = GameMode::SaveBlocked;
            self.save_status = SaveStatus::Failed;
            self.message = Some(error.message.clone());
            return vec![
                AppEvent::SaveFailed(error.message),
                AppEvent::ModeChanged(self.mode),
            ];
        }
        let transition = self
            .pending
            .take()
            .expect("pending transition was just saved");
        let town_events = self.town.commit(transition);
        let mut events = vec![AppEvent::Saved];
        self.message = None;
        self.save_status = SaveStatus::Saved;
        self.recovery_write = false;
        self.recovery_backup = None;
        for event in town_events {
            match &event {
                TownEvent::CampaignCreated | TownEvent::CampaignRestored => {
                    self.mode = GameMode::Town;
                    self.town_destination = TownDestination::Square;
                }
                TownEvent::HeroineRecruited { .. }
                | TownEvent::Purchased { .. }
                | TownEvent::EquipmentChanged { .. } => self.mode = GameMode::Town,
                TownEvent::DungeonPrepared(spec) => {
                    // Town emits only validated catalog-backed specifications.
                    self.fight =
                        Some(FightEngine::new(spec.clone()).expect("validated Town battle"));
                    self.active_battle = Some(spec.clone());
                    self.mode = GameMode::Dungeon;
                    self.town_destination = TownDestination::Square;
                    self.accumulator = 0.0;
                    self.last_result = None;
                    self.last_result_is_test = false;
                }
                TownEvent::BattleSettled { summary, reward } => {
                    self.last_result = Some((summary.clone(), *reward));
                    self.last_result_is_test = false;
                    self.fight = None;
                    self.active_battle = None;
                    self.mode = GameMode::Town;
                    self.town_destination = TownDestination::Square;
                    self.accumulator = 0.0;
                }
            }
            events.push(AppEvent::Town(event));
        }
        events.push(AppEvent::ModeChanged(self.mode));
        events
    }

    pub fn advance(&mut self, elapsed_seconds: f64) -> Vec<AppEvent> {
        if !matches!(self.mode, GameMode::Dungeon | GameMode::CombatTest)
            || !elapsed_seconds.is_finite()
            || elapsed_seconds < 0.0
            || !self
                .fight
                .as_ref()
                .is_some_and(|fight| fight.phase() == FightPhase::Fighting)
        {
            return Vec::new();
        }
        self.accumulator += elapsed_seconds;
        let mut events = Vec::new();
        for _ in 0..8 {
            if self.accumulator < 1.0 / f64::from(TICKS_PER_SECOND) {
                break;
            }
            self.accumulator -= 1.0 / f64::from(TICKS_PER_SECOND);
            let fight_events = self.fight.as_mut().expect("active fight").tick();
            for event in fight_events {
                let summary = match &event {
                    FightEvent::Finished(summary) => Some(summary.clone()),
                    _ => None,
                };
                events.push(AppEvent::Fight(event));
                if let Some(summary) = summary {
                    if self.mode == GameMode::CombatTest {
                        self.last_result = Some((
                            summary,
                            RewardBreakdown {
                                kill_wrath: 0,
                                victory_wrath: 0,
                                total_wrath: 0,
                            },
                        ));
                        self.last_result_is_test = true;
                        self.fight = None;
                        self.active_battle = None;
                        self.mode = GameMode::Town;
                        self.accumulator = 0.0;
                        events.push(AppEvent::ModeChanged(self.mode));
                        return events;
                    }
                    if !self.active_battle.as_ref().is_some_and(|spec| {
                        spec.id == summary.id
                            && spec.encounter == summary.encounter
                            && summary.enemy_kills <= spec.enemies.len() as u32
                    }) {
                        events.extend(self.reject(DomainError::InvalidBattle));
                    } else {
                        events.extend(self.stage(TownCommand::Settle(summary)));
                    }
                    return events;
                }
            }
        }
        events
    }

    fn reject(&mut self, error: DomainError) -> Vec<AppEvent> {
        if !matches!(self.mode, GameMode::SaveBlocked | GameMode::Recovery) {
            self.message = Some(error.to_string());
        }
        vec![AppEvent::Rejected(error)]
    }

    pub fn snapshot(&self) -> AppSnapshot {
        AppSnapshot {
            mode: self.mode,
            town_destination: self.town_destination,
            is_test_campaign: self.is_test_campaign,
            town: self.town.snapshot(),
            fight: self.fight.as_ref().map(FightEngine::snapshot),
            last_result: self.last_result.clone(),
            message: self.message.clone(),
            save_status: self.save_status,
            backup_available: self.recovery_backup.is_some(),
            last_result_is_test: self.last_result_is_test,
        }
    }
}
