//! Campaign transitions are staged, then committed only after storage succeeds.

use serde::{Deserialize, Serialize};

use crate::catalog::{self, FIRST_ENCOUNTER, GODDESSES};
use crate::domain::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnedItem {
    pub instance: ItemInstanceId,
    pub item: ItemId,
    pub equipped_to: Option<CharacterId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    pub starting_heroine: CharacterId,
    pub goddess: GoddessId,
    pub roster: Vec<CharacterId>,
    pub wrath: u64,
    pub inventory: Vec<OwnedItem>,
    pub highest_unlocked: EncounterId,
    pub next_battle_id: BattleId,
    pub next_item_id: ItemInstanceId,
    pub last_settled: Option<BattleId>,
    pub battle_reports: Vec<BattleReport>,
}

impl Campaign {
    pub fn validate(&self) -> Result<(), DomainError> {
        if !catalog::is_heroine(self.starting_heroine)
            || self.roster.first() != Some(&self.starting_heroine)
            || self.roster.len() > catalog::HEROINE_IDS.len()
            || self
                .roster
                .iter()
                .any(|heroine| !catalog::is_heroine(*heroine))
            || self
                .roster
                .iter()
                .enumerate()
                .any(|(index, heroine)| self.roster[..index].contains(heroine))
            || !GODDESSES.contains(&self.goddess)
            || catalog::encounter(self.highest_unlocked).is_err()
            || self.next_battle_id.0 == 0
            || self.next_item_id.0 == 0
            || self.battle_reports.len() > MAX_BATTLE_REPORTS
            || self
                .last_settled
                .is_some_and(|id| id.0 == 0 || id.0 >= self.next_battle_id.0)
        {
            return Err(DomainError::InvalidCampaign);
        }
        let mut previous_report_id = None;
        for report in &self.battle_reports {
            let summary = &report.summary;
            let Ok(enemy_count) = catalog::encounter_enemy_count(summary.encounter) else {
                return Err(DomainError::InvalidCampaign);
            };
            let expected_reward = RewardBreakdown {
                kill_wrath: u64::from(summary.enemy_kills) * 5,
                victory_wrath: if summary.outcome == Outcome::Victory {
                    25
                } else {
                    0
                },
                total_wrath: u64::from(summary.enemy_kills) * 5
                    + if summary.outcome == Outcome::Victory {
                        25
                    } else {
                        0
                    },
            };
            if summary.id.0 == 0
                || summary.id.0 >= self.next_battle_id.0
                || previous_report_id.is_some_and(|previous| previous <= summary.id.0)
                || summary.enemy_kills > enemy_count
                || (summary.outcome == Outcome::Victory && summary.enemy_kills != enemy_count)
                || summary.elapsed_ticks == 0
                || summary.elapsed_ticks > crate::fight::MAX_FIGHT_TICKS
                || report.reward != expected_reward
            {
                return Err(DomainError::InvalidCampaign);
            }
            previous_report_id = Some(summary.id.0);
        }
        if self
            .battle_reports
            .first()
            .is_some_and(|report| self.last_settled != Some(report.summary.id))
        {
            return Err(DomainError::InvalidCampaign);
        }
        let mut instances = std::collections::HashSet::new();
        let mut equipped_slots = std::collections::HashSet::new();
        for owned in &self.inventory {
            let Ok(definition) = catalog::item(owned.item) else {
                return Err(DomainError::InvalidCampaign);
            };
            if owned.instance.0 == 0
                || owned.instance.0 >= self.next_item_id.0
                || !instances.insert(owned.instance.0)
            {
                return Err(DomainError::InvalidCampaign);
            }
            if let Some(character) = owned.equipped_to
                && (!self.roster.contains(&character)
                    || catalog::gender(character) != Some(Gender::Female)
                    || !equipped_slots.insert((character, definition.slot)))
            {
                return Err(DomainError::InvalidCampaign);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TownCommand {
    NewCampaign {
        heroine: CharacterId,
        goddess: GoddessId,
    },
    Recruit {
        heroine: CharacterId,
    },
    EnterDungeon {
        encounter: EncounterId,
    },
    Buy {
        item: ItemId,
    },
    Equip {
        instance: ItemInstanceId,
        character: CharacterId,
        slot: EquipmentSlot,
    },
    Unequip {
        instance: ItemInstanceId,
    },
    Settle(BattleSummary),
}

#[derive(Clone, Debug, PartialEq)]
pub enum TownEvent {
    CampaignCreated,
    CampaignRestored,
    HeroineRecruited {
        heroine: CharacterId,
        cost: u64,
    },
    Purchased {
        instance: ItemInstanceId,
        item: ItemId,
    },
    EquipmentChanged {
        instance: ItemInstanceId,
    },
    DungeonPrepared(BattleSpec),
    BattleSettled {
        summary: BattleSummary,
        reward: RewardBreakdown,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TownSnapshot {
    pub campaign: Option<Campaign>,
}

pub struct TownTransition {
    campaign: Campaign,
    events: Vec<TownEvent>,
    generation: u64,
}

impl TownTransition {
    pub fn campaign(&self) -> &Campaign {
        &self.campaign
    }
}

#[derive(Default)]
pub struct TownEngine {
    campaign: Option<Campaign>,
    generation: u64,
}

impl TownEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn restore(campaign: Campaign) -> Result<Self, DomainError> {
        campaign.validate()?;
        Ok(Self {
            campaign: Some(campaign),
            generation: 0,
        })
    }

    pub(crate) fn stage_restore(&self, campaign: Campaign) -> Result<TownTransition, DomainError> {
        campaign.validate()?;
        Ok(TownTransition {
            campaign,
            events: vec![TownEvent::CampaignRestored],
            generation: self.generation,
        })
    }

    pub fn receive(&self, command: TownCommand) -> Result<TownTransition, DomainError> {
        let (campaign, event) = match command {
            TownCommand::NewCampaign { heroine, goddess } => {
                if self.campaign.is_some() {
                    return Err(DomainError::WrongPhase);
                }
                if !catalog::is_heroine(heroine) || !GODDESSES.contains(&goddess) {
                    return Err(DomainError::InvalidChoice);
                }
                (
                    Campaign {
                        starting_heroine: heroine,
                        goddess,
                        roster: vec![heroine],
                        wrath: 0,
                        inventory: Vec::new(),
                        highest_unlocked: FIRST_ENCOUNTER,
                        next_battle_id: BattleId(1),
                        next_item_id: ItemInstanceId(1),
                        last_settled: None,
                        battle_reports: Vec::new(),
                    },
                    TownEvent::CampaignCreated,
                )
            }
            TownCommand::Recruit { heroine } => {
                let definition = catalog::heroine_definition(heroine)?;
                let mut campaign = self.current()?.clone();
                if campaign.roster.contains(&heroine) {
                    return Err(DomainError::AlreadyRecruited);
                }
                campaign.wrath = campaign
                    .wrath
                    .checked_sub(definition.recruitment_cost)
                    .ok_or(DomainError::InsufficientWrath)?;
                campaign.roster.push(heroine);
                (
                    campaign,
                    TownEvent::HeroineRecruited {
                        heroine,
                        cost: definition.recruitment_cost,
                    },
                )
            }
            TownCommand::EnterDungeon { encounter } => {
                catalog::encounter_enemy_count(encounter)?;
                let mut campaign = self.current()?.clone();
                if encounter.0 > campaign.highest_unlocked.0 {
                    return Err(DomainError::EncounterLocked);
                }
                let id = campaign.next_battle_id;
                campaign.next_battle_id =
                    BattleId(id.0.checked_add(1).ok_or(DomainError::Overflow)?);
                (
                    campaign,
                    TownEvent::DungeonPrepared(self.loadout(id, encounter)?),
                )
            }
            TownCommand::Buy { item } => {
                let definition = catalog::item(item)?;
                let mut campaign = self.current()?.clone();
                let wrath = campaign
                    .wrath
                    .checked_sub(definition.price)
                    .ok_or(DomainError::InsufficientWrath)?;
                let instance = campaign.next_item_id;
                campaign.next_item_id =
                    ItemInstanceId(instance.0.checked_add(1).ok_or(DomainError::Overflow)?);
                campaign.wrath = wrath;
                campaign.inventory.push(OwnedItem {
                    instance,
                    item,
                    equipped_to: None,
                });
                (campaign, TownEvent::Purchased { instance, item })
            }
            TownCommand::Equip {
                instance,
                character,
                slot,
            } => {
                let mut campaign = self.current()?.clone();
                if !campaign.roster.contains(&character)
                    || catalog::gender(character) != Some(Gender::Female)
                {
                    return Err(DomainError::InvalidRecipient);
                }
                let index = campaign
                    .inventory
                    .iter()
                    .position(|owned| owned.instance == instance)
                    .ok_or(DomainError::UnknownItem)?;
                let item = campaign.inventory[index].item;
                let definition = catalog::item(item)?;
                if definition.slot != slot {
                    return Err(DomainError::InvalidEquipmentSlot);
                }
                for owned in &mut campaign.inventory {
                    if owned.instance != instance
                        && owned.equipped_to == Some(character)
                        && catalog::item(owned.item).is_ok_and(|existing| existing.slot == slot)
                    {
                        owned.equipped_to = None;
                    }
                }
                campaign.inventory[index].equipped_to = Some(character);
                (campaign, TownEvent::EquipmentChanged { instance })
            }
            TownCommand::Unequip { instance } => {
                let mut campaign = self.current()?.clone();
                let owned = campaign
                    .inventory
                    .iter_mut()
                    .find(|owned| owned.instance == instance)
                    .ok_or(DomainError::UnknownItem)?;
                owned.equipped_to = None;
                (campaign, TownEvent::EquipmentChanged { instance })
            }
            TownCommand::Settle(summary) => {
                let mut campaign = self.current()?.clone();
                if campaign.last_settled.is_some_and(|id| summary.id.0 <= id.0) {
                    return Err(DomainError::AlreadySettled);
                }
                let enemy_count = catalog::encounter_enemy_count(summary.encounter)?;
                if summary.id.0 == 0
                    || summary.id.0 != campaign.next_battle_id.0 - 1
                    || summary.encounter.0 > campaign.highest_unlocked.0
                    || summary.enemy_kills > enemy_count
                    || (summary.outcome == Outcome::Victory && summary.enemy_kills != enemy_count)
                    || summary.elapsed_ticks == 0
                    || summary.elapsed_ticks > crate::fight::MAX_FIGHT_TICKS
                {
                    return Err(DomainError::InvalidBattle);
                }
                let kill_wrath = u64::from(summary.enemy_kills) * 5;
                let victory_wrath = if summary.outcome == Outcome::Victory {
                    25
                } else {
                    0
                };
                let reward = RewardBreakdown {
                    kill_wrath,
                    victory_wrath,
                    total_wrath: kill_wrath + victory_wrath,
                };
                campaign.wrath = campaign
                    .wrath
                    .checked_add(reward.total_wrath)
                    .ok_or(DomainError::Overflow)?;
                campaign.last_settled = Some(summary.id);
                campaign.battle_reports.insert(
                    0,
                    BattleReport {
                        summary: summary.clone(),
                        reward,
                    },
                );
                campaign.battle_reports.truncate(MAX_BATTLE_REPORTS);
                if summary.outcome == Outcome::Victory {
                    let next = (summary.encounter.0 + 1).min(catalog::ENCOUNTERS.len() as u32);
                    campaign.highest_unlocked = EncounterId(campaign.highest_unlocked.0.max(next));
                }
                (campaign, TownEvent::BattleSettled { summary, reward })
            }
        };
        Ok(TownTransition {
            campaign,
            events: vec![event],
            generation: self.generation,
        })
    }

    fn current(&self) -> Result<&Campaign, DomainError> {
        self.campaign.as_ref().ok_or(DomainError::WrongPhase)
    }

    fn loadout(&self, id: BattleId, encounter: EncounterId) -> Result<BattleSpec, DomainError> {
        let mut spec = catalog::battle_spec(id, encounter, &self.current()?.roster)?;
        for unit in &mut spec.allies {
            for owned in self
                .current()?
                .inventory
                .iter()
                .filter(|owned| owned.equipped_to == Some(unit.character))
            {
                let item = catalog::item(owned.item)?;
                unit.stats.health = unit
                    .stats
                    .health
                    .checked_add(item.health_bonus)
                    .ok_or(DomainError::Overflow)?;
                unit.stats.damage = unit
                    .stats
                    .damage
                    .checked_add(item.damage_bonus)
                    .ok_or(DomainError::Overflow)?;
                unit.stats.movement_speed += item.speed_bonus;
                if !unit.stats.movement_speed.is_finite() {
                    return Err(DomainError::Overflow);
                }
            }
        }
        Ok(spec)
    }

    // Only the coordinator can commit, and it serializes transitions.
    pub(crate) fn commit(&mut self, transition: TownTransition) -> Vec<TownEvent> {
        assert_eq!(
            transition.generation, self.generation,
            "stale Town transition"
        );
        self.campaign = Some(transition.campaign);
        self.generation += 1;
        transition.events
    }

    pub fn snapshot(&self) -> TownSnapshot {
        TownSnapshot {
            campaign: self.campaign.clone(),
        }
    }
}
