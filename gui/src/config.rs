use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
};

use anyhow::Context;
use openscq30_i18n_macros::Translate;
use serde::{Deserialize, Serialize};
use strum::VariantArray;
use tokio::sync::oneshot;

pub struct Config {
    path: PathBuf,
    inner: ConfigInner,
    write_lock: Arc<Mutex<()>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigInner {
    pub preferred_language: Option<String>,
    pub theme: AppTheme,
    pub window_width: Option<u32>,
    pub window_height: Option<u32>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize, Translate, VariantArray,
)]
#[serde(rename_all = "kebab-case")]
pub enum AppTheme {
    #[translate("system-theme")]
    System,
    #[translate("light-theme")]
    Light,
    #[translate("dark-theme")]
    Dark,
    #[default]
    #[translate("soundcore-dark-theme")]
    SoundcoreDark,
    #[translate("amoled-black-theme")]
    AmoledBlack,
}

impl Config {
    pub fn new(path: PathBuf) -> anyhow::Result<Self> {
        let config_toml = match fs::read_to_string(&path) {
            Ok(content) => content,
            Err(err) => match err.kind() {
                std::io::ErrorKind::NotFound => String::new(),
                _ => return Err(anyhow::Error::from(err).context("loading config file")),
            },
        };
        let config_inner: ConfigInner = toml::from_str(&config_toml)?;
        Ok(Self {
            path,
            inner: config_inner,
            write_lock: Arc::new(Mutex::new(())),
        })
    }

    pub fn get(&self) -> &ConfigInner {
        &self.inner
    }

    #[must_use]
    pub fn modify(
        &mut self,
        modify: impl Fn(&mut ConfigInner),
    ) -> oneshot::Receiver<anyhow::Result<()>> {
        (modify)(&mut self.inner);
        self.save()
    }

    pub fn modify_sync(&mut self, modify: impl Fn(&mut ConfigInner)) -> anyhow::Result<()> {
        (modify)(&mut self.inner);
        let output = toml::to_string_pretty(&self.inner).context("serializing config file")?;
        let _lock = self.write_lock.lock().unwrap();
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(&self.path, output).context("writing to config file")
    }

    #[must_use]
    fn save(&self) -> oneshot::Receiver<anyhow::Result<()>> {
        let (sender, receiver) = oneshot::channel();
        let output = match toml::to_string_pretty(&self.inner) {
            Ok(output) => output,
            Err(err) => {
                sender
                    .send(Err(err).context("serializing config file"))
                    .expect("we own the receiver at this point, so the receiver is not closed");
                return receiver;
            }
        };

        let path = self.path.clone();
        let write_lock = self.write_lock.clone();
        thread::spawn(move || {
            // TODO ensure writes occur in the correct order
            let _lock = write_lock.lock().unwrap();
            tracing::debug!("saving config file: {output:?}");
            // TODO atomic write
            let result = fs::write(path, output);
            _ = sender.send(result.context("writing to config file"));
        });
        receiver
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_size_persists_with_modify_sync() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("openscq30-gui-config.toml");

        let mut cfg = Config::new(path.clone()).unwrap();
        assert_eq!(cfg.get().window_width, None);
        assert_eq!(cfg.get().window_height, None);

        cfg.modify_sync(|inner| {
            inner.window_width = Some(1280);
            inner.window_height = Some(820);
        })
        .unwrap();

        let reloaded = Config::new(path).unwrap();
        assert_eq!(reloaded.get().window_width, Some(1280));
        assert_eq!(reloaded.get().window_height, Some(820));
    }
}
