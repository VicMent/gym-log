//! Keeps the data on disk. Nothing counts as saved until it is there.
use crate::Data;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const BACKUPS: usize = 30;

/// Stays on this device.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Local {
    /// The server's address, and the key it gave when pairing.
    #[serde(default)]
    pub server: String,
    #[serde(default)]
    pub token: Option<String>,
    /// A note being typed, so closing the app doesn't lose it.
    #[serde(default)]
    pub draft: String,
    /// Food being typed, and its picture.
    #[serde(default)]
    pub food: String,
    #[serde(default)]
    pub photo: Option<String>,
    /// Server: the keys of paired devices.
    #[serde(default)]
    pub paired: Vec<String>,
}

pub struct Store {
    dir: PathBuf,
    data: Data,
    local: Local,
}

pub type Shared = Arc<Mutex<Store>>;

/// A missing file is a first run. A damaged one is an error, so it is never overwritten or synced as empty.
fn load<T: Default + DeserializeOwned>(path: &Path) -> io::Result<T> {
    match std::fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| io::Error::other(format!("{} is damaged: {e}", path.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

fn save(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&serde_json::to_vec(value)?)?;
    f.sync_all()?;
    std::fs::rename(tmp, path)
}

impl Store {
    pub fn open(dir: PathBuf) -> io::Result<Store> {
        std::fs::create_dir_all(&dir)?;
        Ok(Store { data: load(&dir.join("data.json"))?, local: load(&dir.join("local.json"))?, dir })
    }

    pub fn data(&self) -> &Data {
        &self.data
    }

    pub fn local(&self) -> &Local {
        &self.local
    }

    /// Changes the data, and keeps the change only if it could be saved.
    pub fn change<T>(&mut self, f: impl FnOnce(&mut Data) -> T) -> io::Result<T> {
        let mut new = self.data.clone();
        let out = f(&mut new);
        if new != self.data {
            save(&self.dir.join("data.json"), &new)?;
            self.data = new;
        }
        Ok(out)
    }

    pub fn change_local(&mut self, f: impl FnOnce(&mut Local)) -> io::Result<()> {
        let mut new = self.local.clone();
        f(&mut new);
        save(&self.dir.join("local.json"), &new)?;
        self.local = new;
        Ok(())
    }

    /// One copy a day, the newest 30 kept.
    pub fn back_up(&self, today: NaiveDate) -> io::Result<()> {
        let dir = self.dir.join("backups");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{today}.json"));
        if (self.data.sessions.is_empty() && self.data.foods.is_empty()) || path.exists() {
            return Ok(());
        }
        save(&path, &self.data)?;
        let mut all: Vec<PathBuf> = std::fs::read_dir(&dir)?.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.parse::<NaiveDate>().is_ok())).collect();
        all.sort();
        for old in &all[..all.len().saturating_sub(BACKUPS)] {
            std::fs::remove_file(old)?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("gym-core-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Session, note};
    use chrono::Days;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 27).unwrap()
    }

    #[test]
    fn survives_restart() {
        let dir = temp("restart");
        let mut s = Store::open(dir.clone()).unwrap();
        s.change(|d| { let n = Session::new(note::TODAY, day(), "t"); d.sessions.insert(n.id.clone(), n); d.ideas.insert(crate::Muscle::Abs, Default::default()); d.summaries.insert(day(), "Good".into()); }).unwrap();
        s.change_local(|l| l.token = Some("k".into())).unwrap();
        let again = Store::open(dir).unwrap();
        assert_eq!((again.data(), again.local()), (s.data(), s.local()));
    }

    #[test]
    fn damaged_file_is_kept() {
        let dir = temp("damaged");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("data.json"), "{oops").unwrap();
        assert!(Store::open(dir.clone()).is_err());
        assert_eq!(std::fs::read_to_string(dir.join("data.json")).unwrap(), "{oops");
    }

    #[test]
    fn a_change_that_cannot_be_saved_is_not_kept() {
        let dir = temp("unsaved");
        let mut s = Store::open(dir.clone()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(s.change(|d| d.settings.touch()).is_err());
        assert_eq!(s.data(), &Data::default());
    }

    #[test]
    fn keeps_30_backups_and_leaves_other_files() {
        let dir = temp("backups");
        let mut s = Store::open(dir.clone()).unwrap();
        s.back_up(day()).unwrap();
        assert_eq!(std::fs::read_dir(dir.join("backups")).unwrap().count(), 0, "nothing to keep yet");
        s.change(|d| { let n = Session::new("Bench\n3 sets", day(), "t"); d.sessions.insert(n.id.clone(), n); }).unwrap();
        std::fs::write(dir.join("backups/mine.json"), "{}").unwrap();
        for i in 0..35 {
            s.back_up(day() + Days::new(i)).unwrap();
        }
        assert_eq!(std::fs::read_dir(dir.join("backups")).unwrap().count(), 31);
        assert!(dir.join("backups/mine.json").exists() && !dir.join("backups/2026-12-27.json").exists());
    }
}
