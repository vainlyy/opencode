//! Windows setup only publishes into the per-user directory for this NoLimitsAI channel.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rune_update::win_install as ru;
use ru::scheme::same_path;

use super::{channel_root, default_root, registered_product_for_root};
use crate::{EXE, Product};

#[derive(Clone)]
pub struct InstallLocation {
    root: PathBuf,
}

impl InstallLocation {
    /// A queued Electron update or preload is never a request to install this fork.
    pub fn resolve(p: &Product, dir: Option<&Path>, updated: bool) -> Result<Option<Self>, String> {
        if updated {
            return Ok(None);
        }
        let root = default_root(p).ok_or("no per-user programs folder")?;
        if dir.is_some_and(|requested| !same_path(requested, &root)) {
            return Err(format!("{} installs only in {}.", p.name(), root.display()));
        }
        let location = Self { root };
        location.revalidate(p)?;
        Ok(Some(location))
    }

    /// Run again under the setup lock, before closing processes or preparing a replacement.
    pub fn revalidate(&self, p: &Product) -> Result<(), String> {
        let root = ru::checked_path_for(&p.to_spec(), &self.root)?;
        if !same_path(&root, &self.root) || !channel_root(p, &root) {
            return Err("The NoLimitsAI installation destination changed.".into());
        }
        if root.try_exists().map_err(|e| format!("{}: {e}", root.display()))?
            && std::fs::read_dir(&root)
                .map_err(|e| format!("{}: {e}", root.display()))?
                .next()
                .is_some()
            && (!root.join(EXE).is_file() || registered_product_for_root(p, &root).is_none())
        {
            return Err(format!("{} is not an empty folder or a registered {} install.", root.display(), p.name()));
        }
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Make receipt creation part of setup's swap and rollback transaction.
    pub fn atomic_receipt(&self) -> bool {
        true
    }

    pub fn running(&self) -> bool {
        !ru::process::running_for_install(&self.root, None).is_empty()
    }

    pub fn close_running(&self, grace: Duration, send_wm_close: bool) -> bool {
        ru::process::close_for_install(&self.root, None, grace, send_wm_close)
    }

    pub fn finish(
        &self,
        p: &Product,
        _desktop_written: bool,
        _log: &dyn Fn(&str),
    ) -> Result<(), String> {
        registered_product_for_root(p, &self.root)
            .map(|_| ())
            .ok_or_else(|| format!("Could not confirm the {} registration.", p.name()))
    }
}
