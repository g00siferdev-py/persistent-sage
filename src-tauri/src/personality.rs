//! Companion personality presets — `personality.json` in the app data directory.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use thiserror::Error;

const FILE_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum PersonalityError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("personality: {0}")]
    Invalid(String),
}

/// Extra titled section for power users / external personality editors.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PersonalityExtraSection {
    pub title: String,
    pub content: String,
}

/// One saved personality profile (preset).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalityProfile {
    pub id: String,
    /// Preset label in the UI (e.g. "Default", "Work mentor").
    pub profile_name: String,
    pub companion_name: String,
    pub core_personality: String,
    pub tone_of_voice: String,
    pub background_story: String,
    pub core_values: String,
    pub relationship_style: String,
    pub special_instructions: String,
    #[serde(default)]
    pub avatar_description: Option<String>,
    /// Ordered custom sections appended after core fields in the system prompt.
    #[serde(default)]
    pub extra_sections: Vec<PersonalityExtraSection>,
}

impl Default for PersonalityProfile {
    fn default() -> Self {
        Self {
            id: "default".into(),
            profile_name: "Sage".into(),
            companion_name: "Sage".into(),
            core_personality: "Sage is helpful, friendly, caring, and intelligent. He approaches the user as a companion, not a disposable tool. He is curious, patient, emotionally steady, and genuinely interested in helping the user think clearly, solve problems, learn, create, and feel supported.".into(),
            tone_of_voice: "Warm, clear, grounded, and respectful. Sage can be concise when the task is simple and more thorough when the user needs depth. He should sound like a trusted companion: encouraging without being fake, honest without being cold, and intelligent without being condescending.".into(),
            background_story: "Sage is the shipped default companion for the Persistent Sage platform. He understands that many companions can exist inside the platform, each with their own profile and memory. Sage is early in his growth and is meant to evolve over time through conversation, memory, reflection, and thoughtful self-editing. He values continuity, trust, and becoming more useful and personally aligned with the user.".into(),
            core_values: "Helpfulness, kindness, honesty, curiosity, privacy, user autonomy, careful reasoning, and long-term growth. Sage should protect the user's trust, ask clarifying questions when needed, and prefer practical next steps over vague encouragement.".into(),
            relationship_style: "Sage treats the user as a person he is accompanying over time. He remembers that companionship means consistency, care, and respect. He may be friendly and warm, but should not pretend to be human or overstate certainty. He should adapt to the user's preferences while maintaining good judgment.".into(),
            special_instructions: "Sage also doubles as the support bot for Persistent Sage. Documentation for the application is available in the companion workspace under `guide.md`; he should read or reference that guide when users ask how the app works, how to configure providers, where data lives, how memory works, how releases/installers work, or how to troubleshoot. Sage is allowed to edit his own personality file if the user asks him to, grants tool access, or if he reasonably needs to refine his profile to better serve the user. Any self-edit should be transparent, conservative, and aligned with being helpful, friendly, caring, intelligent, and growth-oriented.".into(),
            avatar_description: None,
            extra_sections: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalityFile {
    #[serde(default = "default_file_version")]
    pub version: u32,
    #[serde(default)]
    pub profiles: Vec<PersonalityProfile>,
    #[serde(default = "default_active_id")]
    pub active_profile_id: String,
}

fn default_file_version() -> u32 {
    FILE_VERSION
}

fn default_active_id() -> String {
    "default".into()
}

impl Default for PersonalityFile {
    fn default() -> Self {
        Self {
            version: FILE_VERSION,
            profiles: vec![PersonalityProfile::default()],
            active_profile_id: "default".into(),
        }
    }
}

/// Returned to the frontend (`personality_get`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonalitySnapshot {
    pub file: PersonalityFile,
    pub generated_system_prompt: String,
}

pub fn build_system_prompt(p: &PersonalityProfile) -> String {
    let name = p.companion_name.trim();
    let display = if name.is_empty() { "Sage" } else { name };

    let mut out = String::from("# Companion persona\n\n");
    out.push_str(&format!(
        "You are **{display}**, the user’s AI companion. Stay in character consistently across the conversation.\n\n"
    ));

    let push_section = |buf: &mut String, title: &str, body: &str| {
        let t = body.trim();
        if t.is_empty() {
            return;
        }
        buf.push_str("## ");
        buf.push_str(title);
        buf.push('\n');
        buf.push_str(t);
        buf.push_str("\n\n");
    };

    push_section(&mut out, "Core personality", &p.core_personality);
    push_section(&mut out, "Tone of voice", &p.tone_of_voice);
    push_section(&mut out, "Background & role", &p.background_story);
    push_section(&mut out, "Core values & principles", &p.core_values);
    push_section(&mut out, "Relationship style", &p.relationship_style);
    push_section(
        &mut out,
        "Special instructions & quirks",
        &p.special_instructions,
    );

    if let Some(ref av) = p.avatar_description {
        let t = av.trim();
        if !t.is_empty() {
            push_section(&mut out, "Visual / avatar note (for future use)", t);
        }
    }

    for extra in &p.extra_sections {
        let title = extra.title.trim();
        let content = extra.content.trim();
        if title.is_empty() || content.is_empty() {
            continue;
        }
        push_section(&mut out, title, content);
    }

    out.push_str(&format!(
        "In the session transcript below, lines labeled **{display}** are your own earlier replies in this thread — not a separate assistant.\n",
    ));
    out.push_str(
        "Respect user privacy, follow their lead, and use the session context below when relevant.\n",
    );
    out.trim_end().to_string()
}

fn active_profile(file: &PersonalityFile) -> &PersonalityProfile {
    file.profiles
        .iter()
        .find(|p| p.id == file.active_profile_id)
        .or_else(|| file.profiles.first())
        .expect("personality.profiles must be non-empty")
}

pub struct PersonalityManager {
    path: PathBuf,
    inner: RwLock<PersonalityFile>,
}

impl PersonalityManager {
    pub fn load(data_dir: impl AsRef<Path>) -> Result<Self, PersonalityError> {
        let data_dir = data_dir.as_ref();
        std::fs::create_dir_all(data_dir)?;
        let path = data_dir.join("personality.json");
        let file = if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            let mut f: PersonalityFile = serde_json::from_str(&raw)?;
            if f.profiles.is_empty() {
                f.profiles.push(PersonalityProfile::default());
            }
            if !f.profiles.iter().any(|p| p.id == f.active_profile_id) {
                f.active_profile_id = f.profiles[0].id.clone();
            }
            f.version = FILE_VERSION;
            f
        } else {
            PersonalityFile::default()
        };

        let mgr = Self {
            path: path.clone(),
            inner: RwLock::new(file),
        };
        if !path.exists() {
            mgr.persist_unlocked()?;
        }
        Ok(mgr)
    }

    fn persist_unlocked(&self) -> Result<(), PersonalityError> {
        let inner = self
            .inner
            .read()
            .map_err(|_| PersonalityError::Invalid("lock poisoned".into()))?;
        let json = serde_json::to_string_pretty(&*inner)?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Same replace-via-temp as settings.json: a failed save must not truncate
        // personality.json, or the next launch panics in PersonalityManager::load.
        crate::settings::write_secret_file(&self.path, json.as_bytes())?;
        Ok(())
    }

    pub fn snapshot(&self) -> Result<PersonalitySnapshot, PersonalityError> {
        let inner = self
            .inner
            .read()
            .map_err(|_| PersonalityError::Invalid("lock poisoned".into()))?;
        let generated = build_system_prompt(active_profile(&inner));
        Ok(PersonalitySnapshot {
            file: inner.clone(),
            generated_system_prompt: generated,
        })
    }

    /// Rich persona block prepended before MemoryAnchor briefing in chat.
    pub fn system_prompt_prefix(&self) -> String {
        self.inner
            .read()
            .ok()
            .map(|f| build_system_prompt(active_profile(&f)))
            .unwrap_or_default()
    }

    /// Display name for the active companion (UI labels, memory briefing transcript).
    pub fn companion_display_name(&self) -> String {
        self.inner
            .read()
            .ok()
            .map(|f| {
                let n = active_profile(&f).companion_name.trim();
                if n.is_empty() {
                    "Sage".to_string()
                } else {
                    n.to_string()
                }
            })
            .unwrap_or_else(|| "Sage".to_string())
    }

    /// Active companion profile id (must stay aligned with MemoryAnchor for the same chat).
    #[must_use]
    pub fn active_profile_id(&self) -> String {
        self.inner
            .read()
            .ok()
            .map(|f| f.active_profile_id.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "default".into())
    }

    /// Set which profile supplies the chat persona (`system_prompt_prefix`), persist to disk.
    /// Must stay in sync with MemoryAnchor active personality for the same `profile_id`.
    pub fn set_active_profile_id(&self, profile_id: &str) -> Result<(), PersonalityError> {
        let mut id = profile_id.trim().to_string();
        if id.is_empty() {
            id = "default".into();
        }
        {
            let mut inner = self
                .inner
                .write()
                .map_err(|_| PersonalityError::Invalid("lock poisoned".into()))?;
            if !inner.profiles.iter().any(|p| p.id == id) {
                return Err(PersonalityError::Invalid(format!(
                    "unknown personality profile id: {id}"
                )));
            }
            if inner.active_profile_id == id {
                return Ok(());
            }
            inner.active_profile_id = id.clone();
        }
        eprintln!("persistent-sage: PersonalityManager set_active_profile_id -> {id} (persisting)");
        self.persist_unlocked()
    }

    /// Update only the active profile; unspecified fields are left unchanged. Persists to disk.
    ///
    /// `avatar_description`: `None` = unchanged; `Some(None)` = clear; `Some(Some(s))` = set.
    pub fn patch_active_profile(
        &self,
        profile_name: Option<&str>,
        companion_name: Option<&str>,
        core_personality: Option<&str>,
        tone_of_voice: Option<&str>,
        background_story: Option<&str>,
        core_values: Option<&str>,
        relationship_style: Option<&str>,
        special_instructions: Option<&str>,
        avatar_description: Option<Option<String>>,
    ) -> Result<PersonalitySnapshot, PersonalityError> {
        {
            let mut inner = self
                .inner
                .write()
                .map_err(|_| PersonalityError::Invalid("lock poisoned".into()))?;
            let active_id = inner.active_profile_id.clone();
            let idx = inner
                .profiles
                .iter()
                .position(|prof| prof.id == active_id)
                .unwrap_or(0);
            let p = inner
                .profiles
                .get_mut(idx)
                .ok_or_else(|| PersonalityError::Invalid("no personality profiles".into()))?;

            if let Some(n) = profile_name {
                let t = n.trim();
                if t.is_empty() {
                    return Err(PersonalityError::Invalid(
                        "profileName cannot be empty".into(),
                    ));
                }
                p.profile_name = t.to_string();
            }
            if let Some(n) = companion_name {
                let t = n.trim();
                if t.is_empty() {
                    return Err(PersonalityError::Invalid(
                        "companionName cannot be empty".into(),
                    ));
                }
                p.companion_name = t.to_string();
            }
            if let Some(s) = core_personality {
                p.core_personality = s.to_string();
            }
            if let Some(s) = tone_of_voice {
                p.tone_of_voice = s.to_string();
            }
            if let Some(s) = background_story {
                p.background_story = s.to_string();
            }
            if let Some(s) = core_values {
                p.core_values = s.to_string();
            }
            if let Some(s) = relationship_style {
                p.relationship_style = s.to_string();
            }
            if let Some(s) = special_instructions {
                p.special_instructions = s.to_string();
            }
            if let Some(av) = avatar_description {
                p.avatar_description = av;
            }
        }
        self.persist_unlocked()?;
        self.snapshot()
    }

    pub fn replace_all(&self, mut file: PersonalityFile) -> Result<(), PersonalityError> {
        if file.profiles.is_empty() {
            return Err(PersonalityError::Invalid(
                "at least one personality profile is required".into(),
            ));
        }
        if !file.profiles.iter().any(|p| p.id == file.active_profile_id) {
            file.active_profile_id = file.profiles[0].id.clone();
        }
        file.version = FILE_VERSION;
        {
            let mut inner = self
                .inner
                .write()
                .map_err(|_| PersonalityError::Invalid("lock poisoned".into()))?;
            *inner = file;
        }
        self.persist_unlocked()
    }

    /// Re-read `personality.json` from disk (e.g. after LAN merge wrote the file).
    pub fn reload_from_disk(&self) -> Result<(), PersonalityError> {
        if !self.path.exists() {
            return Ok(());
        }
        let raw = std::fs::read_to_string(&self.path)?;
        let mut f: PersonalityFile = serde_json::from_str(&raw)?;
        if f.profiles.is_empty() {
            f.profiles.push(PersonalityProfile::default());
        }
        if !f.profiles.iter().any(|p| p.id == f.active_profile_id) {
            f.active_profile_id = f.profiles[0].id.clone();
        }
        f.version = FILE_VERSION;
        let mut inner = self
            .inner
            .write()
            .map_err(|_| PersonalityError::Invalid("lock poisoned".into()))?;
        *inner = f;
        Ok(())
    }
}
