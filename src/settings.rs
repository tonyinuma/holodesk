//! Only the installed edition saves appearance and the activation shortcut.
//! Unknown, modified, oversized, or linked files are never replaced.
use crate::{tray::Shortcut, Appearance};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

const HEADER: &str = "# HoloDesk preferences v1\n";
const REPARSE: u32 = 0x400;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub shortcut: Shortcut,
    pub appearance: Appearance,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            shortcut: Shortcut::Space,
            appearance: Appearance::default(),
        }
    }
}

pub struct Store {
    pub data: Preferences,
    dir: PathBuf,
    original: Option<String>,
    last: Preferences,
}

fn read(path: &Path, directory: bool) -> io::Result<Option<String>> {
    let meta = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    if meta.file_attributes() & REPARSE != 0 || meta.is_dir() != directory {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if directory {
        return Ok(None);
    }
    if !meta.is_file() || meta.len() > 4096 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    fs::read_to_string(path).map(Some)
}

impl Store {
    pub fn open() -> Option<Self> {
        let base = PathBuf::from(std::env::var_os("APPDATA")?);
        if !base.is_absolute() || !base.is_dir() {
            return None;
        }
        Self::load(base.join("HoloDesk"))
    }

    fn load(dir: PathBuf) -> Option<Self> {
        read(&dir, true).ok()?;
        let original = read(&dir.join("config.toml"), false).ok()?;
        let data = match &original {
            None => Preferences::default(),
            Some(text) => toml::from_str::<Preferences>(text.strip_prefix(HEADER)?).ok()?,
        };
        if !(15..=100).contains(&data.appearance.opacity) || data.appearance.sharpness > 100 {
            return None;
        }
        Some(Self {
            dir,
            original,
            last: data,
            data,
        })
    }

    pub fn save(&mut self) {
        if self.data == self.last {
            return;
        }
        // A read-only profile should not block parking or normal exit.
        if self.write().is_ok() {
            self.last = self.data;
        }
    }

    fn write(&mut self) -> io::Result<()> {
        if !self.dir.exists() {
            fs::create_dir(&self.dir)?;
        }
        read(&self.dir, true)?;
        let destination = self.dir.join("config.toml");
        if read(&destination, false)? != self.original {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let text = format!(
            "{HEADER}{}",
            toml::to_string(&self.data).map_err(io::Error::other)?
        );
        let temp = self.dir.join(format!("config-{}.tmp", std::process::id()));
        let mut file = File::create_new(&temp)?;
        let result = file
            .write_all(text.as_bytes())
            .and_then(|_| file.sync_all());
        drop(file);
        if let Err(e) = result.and_then(|_| fs::rename(&temp, destination)) {
            let _ = fs::remove_file(temp);
            return Err(e);
        }
        self.original = Some(text);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_preserve_corrupt_or_external_edits() {
        let root = std::env::temp_dir().join(format!("holodesk-settings-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let dir = root.join("HoloDesk");
        let path = dir.join("config.toml");
        let mut s = Store::load(dir.clone()).unwrap();
        s.save();
        assert!(!dir.exists());
        s.data.shortcut = Shortcut::F10;
        s.save();
        s.data.appearance.opacity = 65;
        s.save();
        assert_eq!(Store::load(dir.clone()).unwrap().data, s.data);
        let invalid = fs::read_to_string(&path)
            .unwrap()
            .replace("opacity = 65", "opacity = 2");
        for text in [
            invalid.as_str(),
            "foreign",
            "# HoloDesk preferences v1\nbroken",
        ] {
            fs::write(&path, text).unwrap();
            assert!(Store::load(dir.clone()).is_none());
            s.data.shortcut = Shortcut::Off;
            s.save();
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
