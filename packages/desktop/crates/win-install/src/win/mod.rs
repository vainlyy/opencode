//! NoLimitsAI Windows registration. Only this channel's own setup can claim an install.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rune_update::handoff::windows::PublishFailure;
pub use rune_update::tx::InstallLock;
use rune_update::tx::windows as tx_win;
use rune_update::win_install as ru;

use crate::product::BETA_ID;
use crate::{DEV_ID, DLL, EXE, LOCAL_ID, Product, STABLE_ID};

mod location;

pub use location::InstallLocation;
pub use ru::folders::{documents, downloads, local_app_data, protected_folders, roaming_app_data};
use ru::scheme::same_path;
pub use ru::{
    Identity, LEGACY_READY_GRACE, RECEIPT, ReadyOwner, ReadySweepContext, StageReceipt,
    clear_stage_receipt, close_running, file_sha256, is_superseded_version, parse_ready_owner,
    process_gone, raw_command_line, read_stage_receipt, remove_dir, running_under,
    should_retire_legacy_staged, should_retire_ready, stage_receipt_path, strip_prefix_ci,
    write_stage_receipt,
};
pub use tx_win::is_dir_hold_error;

fn default_receipt_spec() -> ru::ProductSpec {
    Product::from_build(
        option_env!("OPENCODE_RUNE_WINDOW_TITLE"),
        option_env!("OPENCODE_RUNE_BUNDLE_ID"),
        option_env!("OPENCODE_RUNE_BUILD_CHANNEL"),
        option_env!("OPENCODE_RUNE_URL_SCHEME"),
        "",
    )
    .to_spec()
}

pub fn bundle_version(dir: &Path) -> Option<String> {
    ru::bundle_version(dir, EXE, Some(DLL))
}

/// Acquires the exclusive sibling install lock (`.{root_name}.install.lock`) shared with
/// `rune-update` so standalone setup swaps cannot race with an in-app update supervisor.
pub fn acquire_install_lock(root: &Path, blocking: bool) -> Result<InstallLock, String> {
    InstallLock::acquire(root, blocking).map_err(|e| e.to_string())
}

/// Replaces the contents of `root` in place from `staged` (evacuating the prior bundle to `old`)
/// when an external directory handle prevents renaming `root` itself.
///
/// Retries brief sharing/lock holds while `root` remains intact or cleanly rolled back, and runs
/// Win32 holder diagnostics once on final failure. Returns `Err((diagnostic, restored))` where
/// `restored` is `false` only when rollback could not restore `root` (meaning `old` must be kept).
pub fn replace_root_dir(
    root: &Path,
    staged: &Path,
    old: &Path,
    exe_name: &str,
    companion_dll: Option<&str>,
) -> Result<(), (String, bool)> {
    const RETRY_TRIES: usize = 20;
    let mut attempt = 0;
    loop {
        match tx_win::publish_inplace(root, staged, old, Some(exe_name), companion_dll) {
            Ok(()) => return Ok(()),
            Err((err, status)) => {
                let restored = !matches!(status, PublishFailure::Unrestored);
                attempt += 1;
                if restored && attempt < RETRY_TRIES && tx_win::is_dir_hold_error(&err.io) {
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                }
                let diag = tx_win::format_publish_error(
                    err.phase,
                    &err.path,
                    root,
                    exe_name,
                    companion_dll,
                    &err.io,
                );
                return Err((diag, restored));
            }
        }
    }
}

pub fn write_receipt(root: &Path) -> Result<(), String> {
    ru::write_receipt(&default_receipt_spec(), root)
}

pub fn has_receipt(root: &Path) -> bool {
    ru::has_receipt(&default_receipt_spec(), root)
}

pub fn installed_by_setup(root: &Path) -> bool {
    ru::installed_by_setup(&default_receipt_spec(), root)
}

pub fn default_root(p: &Product) -> Option<PathBuf> {
    ru::default_root(&p.to_spec())
}

pub fn other_installs(p: &Product) -> Vec<String> {
    [STABLE_ID, DEV_ID, BETA_ID, LOCAL_ID]
        .into_iter()
        .filter(|&id| id != p.id() && ru::registry::entry_root(id).is_some())
        .map(str::to_owned)
        .collect()
}

pub fn installed_root(p: &Product) -> Option<PathBuf> {
    ru::registry::entry_root(p.id())
}

fn channel_root(p: &Product, root: &Path) -> bool {
    default_root(p).as_deref().is_some_and(|dir| same_path(dir, root))
}

/// The executable name is shared with upstream. It is never evidence of ownership.
pub fn registered_product_for_root(p: &Product, root: &Path) -> Option<Product> {
    (channel_root(p, root)
        && installed_root(p).as_deref().is_some_and(|dir| same_path(dir, root)))
        .then(|| p.clone())
}

pub fn register(p: &Product, root: &Path, desktop_shortcut: bool) -> Result<Vec<String>, String> {
    if !channel_root(p, root) {
        return Err("The NoLimitsAI installation destination changed.".into());
    }
    ru::register(&p.to_spec(), root, desktop_shortcut)?;
    Ok(Vec::new())
}

pub fn refresh(p: &Product, root: &Path) -> Result<Vec<String>, String> {
    if registered_product_for_root(p, root).is_some() {
        ru::refresh(&p.to_spec(), root)?;
    }
    Ok(Vec::new())
}

pub fn settle_identity(p: &Product, root: &Path) -> Identity {
    ru::settle_identity(&p.to_spec(), root)
}

pub fn repair_scheme(p: &Product, root: &Path) -> Option<String> {
    registered_product_for_root(p, root)?;
    ru::repair_scheme(&p.to_spec(), root)
}

pub fn unregister(p: &Product, root: &Path) -> Vec<String> {
    if registered_product_for_root(p, root).is_none() {
        return Vec::new();
    }
    let done = ru::unregister(&p.to_spec(), root);
    ru::folders::associations_changed();
    done
}
