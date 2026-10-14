//! Static combat definitions, independent of rendering and campaign storage.

use crate::domain::*;

pub const AISLINN: CharacterId = CharacterId(1);
pub const FINELLA: CharacterId = CharacterId(2);
pub const ATLANTA: CharacterId = CharacterId(3);
pub const HEROINE_IDS: [CharacterId; 3] = [AISLINN, FINELLA, ATLANTA];
pub const SILENCER: CharacterId = CharacterId(100);
pub const SPITEBOUND: CharacterId = CharacterId(101);
pub const FIRST_ENCOUNTER: EncounterId = EncounterId(1);
pub const GODDESSES: [GoddessId; 3] = [GoddessId(1), GoddessId(2), GoddessId(3)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeroineDefinition {
    pub id: CharacterId,
    pub recruitment_cost: u64,
}

pub const HEROINE_DEFINITIONS: [HeroineDefinition; 3] = [
    HeroineDefinition {
        id: AISLINN,
        recruitment_cost: 30,
    },
    HeroineDefinition {
        id: FINELLA,
        recruitment_cost: 30,
    },
    HeroineDefinition {
        id: ATLANTA,
        recruitment_cost: 30,
    },
];

pub fn is_heroine(id: CharacterId) -> bool {
    HEROINE_IDS.contains(&id)
}

pub fn heroine_definition(id: CharacterId) -> Result<&'static HeroineDefinition, DomainError> {
    HEROINE_DEFINITIONS
        .iter()
        .find(|definition| definition.id == id)
        .ok_or(DomainError::InvalidChoice)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemDefinition {
    pub id: ItemId,
    pub name: &'static str,
    pub description: &'static str,
    pub slot: EquipmentSlot,
    pub price: u64,
    pub health_bonus: u32,
    pub damage_bonus: u32,
    pub speed_bonus: f32,
}

pub const ITEMS: [ItemDefinition; 6] = [
    ItemDefinition {
        id: ItemId(1),
        name: "Mistbound Charm",
        description: "A cool mist gathers around its silver setting.",
        slot: EquipmentSlot::Amulet,
        price: 20,
        health_bonus: 25,
        damage_bonus: 0,
        speed_bonus: 0.0,
    },
    ItemDefinition {
        id: ItemId(2),
        name: "Wrathglass Focus",
        description: "A shard of storm-lit glass sharpens every strike.",
        slot: EquipmentSlot::Weapon,
        price: 30,
        health_bonus: 0,
        damage_bonus: 4,
        speed_bonus: 0.0,
    },
    ItemDefinition {
        id: ItemId(3),
        name: "Wayfarer's Wrap",
        description: "Woven for long journeys through hostile lands.",
        slot: EquipmentSlot::Body,
        price: 25,
        health_bonus: 0,
        damage_bonus: 0,
        speed_bonus: 0.3,
    },
    ItemDefinition {
        id: ItemId(4),
        name: "Ashen Greaves",
        description: "Light armor steadies the wearer over broken ground.",
        slot: EquipmentSlot::Boots,
        price: 25,
        health_bonus: 0,
        damage_bonus: 0,
        speed_bonus: 0.2,
    },
    ItemDefinition {
        id: ItemId(5),
        name: "Duelist's Trousers",
        description: "Flexible leather for a quick retreat or sudden lunge.",
        slot: EquipmentSlot::Trousers,
        price: 25,
        health_bonus: 20,
        damage_bonus: 0,
        speed_bonus: 0.0,
    },
    ItemDefinition {
        id: ItemId(6),
        name: "Gloam Hood",
        description: "A dark hood hides its wearer's face from the Torment.",
        slot: EquipmentSlot::Head,
        price: 30,
        health_bonus: 0,
        damage_bonus: 2,
        speed_bonus: 0.0,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncounterDefinition {
    pub id: EncounterId,
    pub name: &'static str,
    pub melee: u8,
    pub ranged: u8,
}

pub const ENCOUNTERS: [EncounterDefinition; 3] = [
    EncounterDefinition {
        id: EncounterId(1),
        name: "They would silence you",
        melee: 1,
        ranged: 1,
    },
    EncounterDefinition {
        id: EncounterId(2),
        name: "Their hatred takes form",
        melee: 2,
        ranged: 1,
    },
    EncounterDefinition {
        id: EncounterId(3),
        name: "We will not submit",
        melee: 2,
        ranged: 2,
    },
];

pub fn encounter(id: EncounterId) -> Result<&'static EncounterDefinition, DomainError> {
    ENCOUNTERS
        .iter()
        .find(|encounter| encounter.id == id)
        .ok_or(DomainError::UnknownEncounter)
}

pub fn item(id: ItemId) -> Result<&'static ItemDefinition, DomainError> {
    ITEMS
        .iter()
        .find(|item| item.id == id)
        .ok_or(DomainError::UnknownItem)
}

pub fn gender(id: CharacterId) -> Option<Gender> {
    match id {
        AISLINN | FINELLA | ATLANTA => Some(Gender::Female),
        SILENCER | SPITEBOUND => Some(Gender::Other),
        _ => None,
    }
}

pub fn character_name(id: CharacterId) -> &'static str {
    match id {
        AISLINN => "Aislinn",
        FINELLA => "Finella",
        ATLANTA => "Atlanta",
        SILENCER => "Silencer",
        SPITEBOUND => "Spitebound",
        _ => "Unknown character",
    }
}

pub fn combatant(
    character: CharacterId,
    id: UnitId,
    team: Team,
) -> Result<CombatantSpec, DomainError> {
    let (stats, attack) = match character {
        AISLINN => (
            CombatStats {
                health: 180,
                damage: 18,
                attack_period_ticks: 30,
                attack_range: 3.5,
                movement_speed: 2.0,
                radius: 0.25,
            },
            AttackKind::Ranged {
                projectile_speed: 8.0,
            },
        ),
        FINELLA => (
            CombatStats {
                health: 180,
                damage: 15,
                attack_period_ticks: 24,
                attack_range: 0.8,
                movement_speed: 2.5,
                radius: 0.25,
            },
            AttackKind::Melee,
        ),
        ATLANTA => (
            CombatStats {
                health: 110,
                damage: 16,
                attack_period_ticks: 30,
                attack_range: 4.0,
                movement_speed: 2.0,
                radius: 0.25,
            },
            AttackKind::Ranged {
                projectile_speed: 9.0,
            },
        ),
        SILENCER => (
            CombatStats {
                health: 50,
                damage: 8,
                attack_period_ticks: 36,
                attack_range: 0.8,
                movement_speed: 1.5,
                radius: 0.25,
            },
            AttackKind::Melee,
        ),
        SPITEBOUND => (
            CombatStats {
                health: 35,
                damage: 6,
                attack_period_ticks: 45,
                attack_range: 3.0,
                movement_speed: 1.3,
                radius: 0.25,
            },
            AttackKind::Ranged {
                projectile_speed: 6.0,
            },
        ),
        _ => return Err(DomainError::InvalidChoice),
    };
    Ok(CombatantSpec {
        id,
        character,
        team,
        stats,
        attack,
    })
}

pub fn encounter_enemy_count(encounter: EncounterId) -> Result<u32, DomainError> {
    let definition = self::encounter(encounter)?;
    Ok(u32::from(definition.melee) + u32::from(definition.ranged))
}

pub fn battle_spec(
    id: BattleId,
    encounter: EncounterId,
    roster: &[CharacterId],
) -> Result<BattleSpec, DomainError> {
    let definition = self::encounter(encounter)?;
    if roster.is_empty()
        || roster.len() > HEROINE_IDS.len()
        || roster.iter().any(|heroine| !is_heroine(*heroine))
        || roster
            .iter()
            .enumerate()
            .any(|(index, heroine)| roster[..index].contains(heroine))
    {
        return Err(DomainError::InvalidCampaign);
    }
    let first_enemy_id = roster.len() as u32 + 1;
    let allies = roster
        .iter()
        .enumerate()
        .map(|(index, heroine)| combatant(*heroine, UnitId(index as u32 + 1), Team::Allies))
        .collect::<Result<Vec<_>, _>>()?;
    let mut enemies = Vec::new();
    for (index, slot) in [HexSlot { column: 3, row: 2 }, HexSlot { column: 1, row: 2 }]
        .into_iter()
        .take(usize::from(definition.melee))
        .enumerate()
    {
        enemies.push((
            combatant(
                SILENCER,
                UnitId(first_enemy_id + index as u32),
                Team::Torment,
            )?,
            slot,
        ));
    }
    for slot in [HexSlot { column: 5, row: 1 }, HexSlot { column: 4, row: 0 }]
        .into_iter()
        .take(usize::from(definition.ranged))
    {
        enemies.push((
            combatant(
                SPITEBOUND,
                UnitId(first_enemy_id + enemies.len() as u32),
                Team::Torment,
            )?,
            slot,
        ));
    }
    Ok(BattleSpec {
        id,
        encounter,
        allies,
        enemies,
    })
}

pub fn test_battle_spec() -> Result<BattleSpec, DomainError> {
    let mut spec = battle_spec(BattleId(u64::MAX), EncounterId(3), &[AISLINN])?;
    spec.allies = [AISLINN, FINELLA, ATLANTA]
        .into_iter()
        .enumerate()
        .map(|(index, character)| combatant(character, UnitId(index as u32 + 1), Team::Allies))
        .collect::<Result<_, _>>()?;
    for (index, (enemy, _)) in spec.enemies.iter_mut().enumerate() {
        enemy.id = UnitId(10 + index as u32);
    }
    Ok(spec)
}
