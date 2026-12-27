//! What Vaultline remembers about the player. One readable JSON file on their PC.
use crate::util::{file_lock, now, write_atomic, Res};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct Tag {
    pub tag: String,
    #[serde(default)]
    pub note: String,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct BuildItem {
    pub id: String,
    pub name: String,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Build {
    pub name: String,
    pub class: String,
    pub activity: String,
    pub items: Vec<BuildItem>,
    pub notes: String,
    pub at: i64,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Farm {
    pub weapon: String,
    pub perks: Vec<String>,
    pub note: String,
    pub at: i64,
    /// Copies that already fit when it was added. Only a new one counts as a drop.
    pub had: Vec<String>,
    /// The player has been told about this copy.
    pub told: String,
}
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Note {
    pub text: String,
    pub at: i64,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Memory {
    pub playstyle: Vec<Note>,
    pub builds: Vec<Build>,
    pub farm: Vec<Farm>,
    pub tags: BTreeMap<String, Tag>,
    /// Suggestions kept or rejected, newest last.
    pub feedback: Vec<Note>,
}

const MAX_FEEDBACK: usize = 150;

impl Memory {
    pub fn tag(&self, id: &str) -> Option<&str> {
        self.tags.get(id).map(|t| t.tag.as_str())
    }
    pub fn log(&mut self, text: String) {
        self.feedback.push(Note { text, at: now() });
        let extra = self.feedback.len().saturating_sub(MAX_FEEDBACK);
        self.feedback.drain(..extra);
    }
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: &Path) -> Self {
        Store { dir: dir.into() }
    }
    fn path(&self) -> PathBuf {
        self.dir.join("memory.json")
    }
    pub fn read(&self) -> Res<Memory> {
        match std::fs::read(self.path()) {
            Ok(b) => serde_json::from_slice(&b)
                .map_err(|e| format!("Your saved builds and notes file is damaged ({e}). It was left untouched: {}", self.path().display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Memory::default()),
            Err(e) => Err(format!("Couldn't read your saved builds and notes: {e}")),
        }
    }
    /// Read, change and save under a lock, so two chats can't overwrite each other.
    pub fn edit<T>(&self, f: impl FnOnce(&mut Memory) -> Res<T>) -> Res<T> {
        let _l = file_lock(&self.dir, "memory.lock")?;
        let mut m = self.read()?;
        let out = f(&mut m)?;
        write_atomic(&self.path(), &serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_persist_and_damage_is_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("vl-mem-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = Store::new(&dir);
        assert_eq!(s.read().unwrap(), Memory::default());
        s.edit(|m| {
            for n in 0..200 {
                m.log(format!("{n}"));
            }
            Ok(())
        })
        .unwrap();
        let m = s.read().unwrap();
        assert_eq!((m.feedback.len(), m.feedback.last().unwrap().text.as_str()), (MAX_FEEDBACK, "199"));
        assert!(s.edit(|_| Err::<(), _>("no".into())).is_err());
        std::fs::write(dir.join("memory.json"), b"{oops").unwrap();
        assert!(s.edit(|_| Ok(())).unwrap_err().contains("damaged"));
        assert_eq!(std::fs::read(dir.join("memory.json")).unwrap(), b"{oops");
        let _ = std::fs::remove_dir_all(dir);
    }
}
