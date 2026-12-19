use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub version: u8,
    pub device: String,
    pub slow: f64,
    pub fast: f64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            device: String::new(),
            slow: 3.,
            fast: 4.2,
        }
    }
}
pub struct Store {
    file: PathBuf,
    legacy: PathBuf,
}
impl Store {
    pub fn new(home: &Path) -> Self {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"))
            .join("tr3admill");
        let legacy = if cfg!(target_os = "macos") {
            home.join("Library/Preferences/com.tr3admill.tr3admill.plist")
        } else {
            config.join("tr3admill.conf")
        };
        Self {
            file: config.join("settings.toml"),
            legacy,
        }
    }
    pub fn load(&self) -> Result<Settings> {
        let import = !self.file.try_exists()?;
        let mut s = if !import {
            toml::from_str::<Settings>(&fs::read_to_string(&self.file)?)?
        } else if !self.legacy.try_exists()? {
            return Ok(Settings::default());
        } else if self.legacy.extension().is_some_and(|x| x == "plist") {
            let dict: plist::Dictionary = plist::from_file(&self.legacy)?;
            let mut s = Settings::default();
            for (key, value) in dict {
                match value {
                    plist::Value::Real(v) => s.set(&key, &v.to_string()),
                    plist::Value::Integer(v) => s.set(&key, &v.to_string()),
                    plist::Value::String(v) => s.set(&key, &v),
                    _ => {}
                }
            }
            s
        } else {
            let mut s = Settings::default();
            let mut general = false;
            for line in fs::read_to_string(&self.legacy)?.lines() {
                let line = line.trim();
                if line.starts_with('[') {
                    general = line == "[General]"
                } else if general && let Some((key, value)) = line.split_once('=') {
                    let value = value.trim();
                    let value = value
                        .strip_prefix('"')
                        .and_then(|v| v.strip_suffix('"'))
                        .unwrap_or(value);
                    let value = if value.starts_with("@@") {
                        &value[1..]
                    } else {
                        value
                    };
                    s.set(
                        key.trim(),
                        &value
                            .replace(r#"\\"#, "\0")
                            .replace(r#"\""#, "\"")
                            .replace('\0', "\\"),
                    )
                }
            }
            s
        };
        ensure!(s.version == 1, "Unknown settings version");
        for (n, default) in [(&mut s.slow, 3.), (&mut s.fast, 4.2)] {
            *n = if n.is_finite() {
                n.clamp(1., 6.)
            } else {
                default
            }
        }
        if s.fast < s.slow {
            std::mem::swap(&mut s.fast, &mut s.slow)
        }
        if import {
            self.save(&s)?
        }
        Ok(s)
    }
    pub fn save(&self, s: &Settings) -> Result<()> {
        ensure!(
            (1.0..=6.0).contains(&s.slow) && (s.slow..=6.).contains(&s.fast),
            "Invalid speed"
        );
        ensure!(
            !s.device.chars().any(char::is_control),
            "Invalid device name"
        );
        let dir = self.file.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(toml::to_string(s)?.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.file)?;
        Ok(())
    }
}
impl Settings {
    fn set(&mut self, key: &str, v: &str) {
        match key {
            "device" => self.device = v.into(),
            "slow" => self.slow = v.parse().unwrap_or(3.),
            "fast" => self.fast = v.parse().unwrap_or(4.2),
            _ => {}
        }
    }
}
#[test]
fn import_once() -> Result<()> {
    let d = tempfile::tempdir()?;
    let mut store = Store {
        legacy: d.path().join("old.conf"),
        file: d.path().join("new.toml"),
    };
    fs::write(&store.legacy, "[General]\ndevice=FS-Ł\nslow=9\nfast=-2")?;
    let s = store.load()?;
    assert_eq!((&*s.device, s.slow, s.fast), ("FS-Ł", 1., 6.));
    fs::write(&store.legacy, "")?;
    assert_eq!(store.load()?, s);
    store.legacy = d.path().join("old.plist");
    store.file = d.path().join("mac.toml");
    plist::to_file_binary(
        &store.legacy,
        &Settings {
            device: "FS-test".into(),
            slow: 2.5,
            ..Default::default()
        },
    )?;
    let mac = store.load()?;
    assert_eq!(mac.device, "FS-test");
    assert_eq!(mac.slow, 2.5);
    Ok(())
}
