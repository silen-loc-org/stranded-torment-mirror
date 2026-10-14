//! Versioned local campaign storage; disk is committed before Town state.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::town::Campaign;
use serde::{Deserialize, Serialize};

pub const SAVE_VERSION: u32 = 2;
const MAX_SAVE_BYTES: u64 = 1_048_576;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveDocument {
    pub version: u32,
    pub campaign: Campaign,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveDocumentV1 {
    version: u32,
    campaign: CampaignV1,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CampaignV1 {
    starting_heroine: crate::domain::CharacterId,
    goddess: crate::domain::GoddessId,
    roster: Vec<crate::domain::CharacterId>,
    wrath: u64,
    inventory: Vec<crate::town::OwnedItem>,
    highest_unlocked: crate::domain::EncounterId,
    next_battle_id: crate::domain::BattleId,
    next_item_id: crate::domain::ItemInstanceId,
    last_settled: Option<crate::domain::BattleId>,
}

impl From<CampaignV1> for Campaign {
    fn from(old: CampaignV1) -> Self {
        Self {
            starting_heroine: old.starting_heroine,
            goddess: old.goddess,
            roster: old.roster,
            wrath: old.wrath,
            inventory: old.inventory,
            highest_unlocked: old.highest_unlocked,
            next_battle_id: old.next_battle_id,
            next_item_id: old.next_item_id,
            last_settled: old.last_settled,
            battle_reports: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadOutcome {
    Missing,
    Loaded(Campaign),
    RecoveryRequired {
        backup: Option<Campaign>,
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveError {
    pub message: String,
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}
impl std::error::Error for SaveError {}

pub trait CampaignStore {
    fn load(&self) -> Result<LoadOutcome, SaveError>;
    fn save(&mut self, campaign: &Campaign) -> Result<(), SaveError>;
    fn is_test_campaign(&self) -> bool {
        false
    }
    /// Only called after explicit recovery/reset consent, never for ordinary saves.
    fn recover(&mut self, campaign: &Campaign) -> Result<(), SaveError> {
        self.save(campaign)
    }
}

#[derive(Default, Clone, Debug)]
pub struct MemoryCampaignStore {
    campaign: Option<Campaign>,
}

impl CampaignStore for MemoryCampaignStore {
    fn load(&self) -> Result<LoadOutcome, SaveError> {
        Ok(match &self.campaign {
            Some(campaign) => LoadOutcome::Loaded(campaign.clone()),
            None => LoadOutcome::Missing,
        })
    }
    fn save(&mut self, campaign: &Campaign) -> Result<(), SaveError> {
        campaign.validate().map_err(|error| SaveError {
            message: error.to_string(),
        })?;
        self.campaign = Some(campaign.clone());
        Ok(())
    }
}

pub struct FileCampaignStore {
    directory: PathBuf,
    test_campaign: bool,
    // The open, exclusively locked file is retained until the store is dropped.
    lock: File,
}

enum ReadDocument {
    Missing,
    Valid { campaign: Campaign, bytes: Vec<u8> },
    Invalid(String),
}

impl FileCampaignStore {
    pub fn from_environment() -> Result<Self, SaveError> {
        let base = std::env::var_os("XDG_DATA_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .map(|home| PathBuf::from(home).join(".local/share"))
            })
            .ok_or_else(|| SaveError {
                message:
                    "Cannot locate save directory: set XDG_DATA_HOME to an absolute path or HOME."
                        .into(),
            })?;
        Self::at_directory(base.join("torment"))
    }

    pub fn at_directory(directory: PathBuf) -> Result<Self, SaveError> {
        Self::open(directory, false)
    }

    pub fn for_test_campaign() -> Result<Self, SaveError> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        Self::for_test_campaign_at(
            root.join("target/test-campaign"),
            root.join("tests/fixtures/campaign-with-finella.json"),
        )
    }

    pub fn for_test_campaign_at(directory: PathBuf, fixture: PathBuf) -> Result<Self, SaveError> {
        let mut store = Self::open(directory, true)?;
        if matches!(store.load()?, LoadOutcome::Missing) {
            let bytes = fs::read(&fixture).map_err(|error| io_error(&fixture, error))?;
            let campaign = decode_campaign(&bytes).map_err(|message| SaveError {
                message: format!(
                    "Invalid test campaign fixture {}: {message}",
                    fixture.display()
                ),
            })?;
            store.save(&campaign)?;
        }
        Ok(store)
    }

    fn open(directory: PathBuf, test_campaign: bool) -> Result<Self, SaveError> {
        fs::create_dir_all(&directory).map_err(|error| io_error(&directory, error))?;
        let path = directory.join("campaign.lock");
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|error| io_error(&path, error))?;
        lock.try_lock().map_err(|error| SaveError {
            message: format!("Cannot lock {}: {error}. Another Torment process may already be using this campaign.", path.display()),
        })?;
        Ok(Self {
            directory,
            test_campaign,
            lock,
        })
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    fn read_document(&self, name: &str) -> Result<ReadDocument, SaveError> {
        let path = self.directory.join(name);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(ReadDocument::Missing);
            }
            Err(error) => return Err(io_error(&path, error)),
        };
        let mut bytes = Vec::new();
        file.take(MAX_SAVE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| io_error(&path, error))?;
        if bytes.len() as u64 > MAX_SAVE_BYTES {
            return Ok(ReadDocument::Invalid(format!(
                "{} exceeds the save-size limit",
                path.display()
            )));
        }
        Ok(match decode_campaign(&bytes) {
            Ok(campaign) => ReadDocument::Valid { campaign, bytes },
            Err(reason) => ReadDocument::Invalid(format!("{}: {reason}", path.display())),
        })
    }

    fn write_atomic(&self, campaign: &Campaign, recovery: bool) -> Result<(), SaveError> {
        campaign.validate().map_err(|error| SaveError {
            message: format!("Refusing invalid campaign: {error}"),
        })?;
        let primary = self.read_document("campaign.json")?;
        if !recovery && matches!(primary, ReadDocument::Invalid(_)) {
            return Err(SaveError { message: "Existing campaign is invalid or unsupported. Explicit recovery is required before replacing it.".into() });
        }
        if !recovery
            && matches!(primary, ReadDocument::Missing)
            && !matches!(
                self.read_document("campaign.json.bak")?,
                ReadDocument::Missing
            )
        {
            return Err(SaveError {
                message:
                    "Primary save is missing but a backup exists. Explicit recovery is required."
                        .into(),
            });
        }
        let document = SaveDocument {
            version: SAVE_VERSION,
            campaign: campaign.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&document).map_err(|error| SaveError {
            message: error.to_string(),
        })?;
        if bytes.len() as u64 > MAX_SAVE_BYTES {
            return Err(SaveError {
                message: "Campaign exceeds the save-size limit.".into(),
            });
        }
        let temp = self.directory.join("campaign.json.tmp");
        write_synced(&temp, &bytes)?;
        if let ReadDocument::Valid { bytes, .. } = primary {
            let backup_temp = self.directory.join("campaign.json.bak.tmp");
            write_synced(&backup_temp, &bytes)?;
            let backup = self.directory.join("campaign.json.bak");
            fs::rename(&backup_temp, &backup).map_err(|error| io_error(&backup, error))?;
        }
        let destination = self.directory.join("campaign.json");
        fs::rename(&temp, &destination).map_err(|error| io_error(&destination, error))?;
        // Rename is the commit point. Never return a retryable failure afterwards.
        if let Ok(directory) = File::open(&self.directory) {
            let _ = directory.sync_all();
        }
        Ok(())
    }
}

impl CampaignStore for FileCampaignStore {
    fn load(&self) -> Result<LoadOutcome, SaveError> {
        let primary = self.read_document("campaign.json")?;
        if let ReadDocument::Valid { campaign, .. } = primary {
            return Ok(LoadOutcome::Loaded(campaign));
        }
        let backup = self.read_document("campaign.json.bak")?;
        if matches!(primary, ReadDocument::Missing) && matches!(backup, ReadDocument::Missing) {
            return Ok(LoadOutcome::Missing);
        }
        let reason = match primary {
            ReadDocument::Invalid(reason) => reason,
            _ => "Primary campaign is missing; a backup requires explicit recovery.".into(),
        };
        let (backup, reason) = match backup {
            ReadDocument::Valid { campaign, .. } => (Some(campaign), reason),
            ReadDocument::Invalid(backup_reason) => (
                None,
                format!("{reason}\nBackup unavailable: {backup_reason}"),
            ),
            ReadDocument::Missing => (None, format!("{reason}\nNo backup is available.")),
        };
        Ok(LoadOutcome::RecoveryRequired { backup, reason })
    }
    fn save(&mut self, campaign: &Campaign) -> Result<(), SaveError> {
        self.write_atomic(campaign, false)
    }
    fn recover(&mut self, campaign: &Campaign) -> Result<(), SaveError> {
        self.write_atomic(campaign, true)
    }

    fn is_test_campaign(&self) -> bool {
        self.test_campaign
    }
}

fn decode_campaign(bytes: &[u8]) -> Result<Campaign, String> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|error| format!("Invalid JSON: {error}"))?;
    let version = value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| "Missing or invalid save version".to_owned())?;
    let campaign = match version {
        1 => {
            let document: SaveDocumentV1 = serde_json::from_value(value)
                .map_err(|error| format!("Invalid version 1 save schema: {error}"))?;
            if document.version != 1 {
                return Err("Version 1 save has a mismatched document version".into());
            }
            document.campaign.into()
        }
        version if version == u64::from(SAVE_VERSION) => {
            let document: SaveDocument = serde_json::from_value(value)
                .map_err(|error| format!("Invalid save schema: {error}"))?;
            document.campaign
        }
        _ => {
            return Err(format!(
                "Unsupported save version {version}; this build reads versions 1 and {SAVE_VERSION}"
            ));
        }
    };
    campaign
        .validate()
        .map_err(|error| format!("Invalid campaign: {error}"))?;
    Ok(campaign)
}

impl Drop for FileCampaignStore {
    fn drop(&mut self) {
        // Closing also releases the lock; explicitly unlocking documents ownership.
        let _ = self.lock.unlock();
    }
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .map_err(|error| io_error(path, error))?;
    file.write_all(bytes)
        .and_then(|()| file.flush())
        .and_then(|()| file.sync_all())
        .map_err(|error| io_error(path, error))
}

fn io_error(path: &Path, error: std::io::Error) -> SaveError {
    SaveError {
        message: format!("{}: {error}", path.display()),
    }
}
