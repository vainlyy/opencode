//! NoLimitsAI uses its channel ID under Application Support / AppData and for caches and logs.
//! `RUNE_DIRS_ROOT` relocates these same private namespaces, including the engine's.

use std::borrow::Cow;
use std::path::PathBuf;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::OnceLock;

#[cfg(not(target_arch = "wasm32"))]
use rune::dirs::AppDirs;

use crate::App;

/// The app's folders, for code that removes them (`install`).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn app() -> Option<&'static AppDirs> {
    static DIRS: OnceLock<Option<AppDirs>> = OnceLock::new();
    DIRS.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        let id = win_install::Product::channel_id(option_env!("OPENCODE_RUNE_BUILD_CHANNEL"));
        #[cfg(target_arch = "wasm32")]
        let id = "net.nolimitsai.desktop";
        AppDirs::new(id)
    })
    .as_ref()
}

/// Whether `RUNE_DIRS_ROOT` put every folder this app writes under one scratch root.
#[cfg(not(target_arch = "wasm32"))]
pub fn rooted() -> bool {
    app().is_some_and(AppDirs::is_rooted)
}
#[cfg(target_arch = "wasm32")]
#[inline]
pub fn rooted() -> bool { false }

/// The app's database (`opencode.sqlite`) and the files it imported from, retired beside it.
/// Keep even the plugin loader's legacy sibling lookup inside the channel directory.
pub fn data() -> Option<PathBuf> {
    Some(app()?.data().join("profile"))
}
#[cfg(target_arch = "wasm32")]
#[inline]
pub fn data() -> Option<PathBuf> { None }

/// User configuration: `plugins-override/` (the same folder as `data` on macOS and Windows).
#[cfg(not(target_arch = "wasm32"))]
pub fn config() -> Option<PathBuf> {
    Some(app()?.config().join("profile"))
}

/// Rebuildable caches; safe to delete.
#[cfg(not(target_arch = "wasm32"))]
pub fn cache() -> Option<PathBuf> {
    Some(app()?.cache().to_owned())
}
#[cfg(all(target_arch = "wasm32", feature = "office"))]
#[inline]
pub fn cache() -> Option<PathBuf> { None }

/// The log folder: the motion log (and any historical `perf/` logs), what Export logs packs.
#[cfg(not(target_arch = "wasm32"))]
pub fn logs() -> Option<PathBuf> {
    Some(app()?.logs().to_owned())
}

/// The motion log (`motion.jsonl`).
#[cfg(not(target_arch = "wasm32"))]
pub fn motion_log() -> Option<PathBuf> {
    Some(logs()?.join("motion.jsonl"))
}

/// Storage looks for update records here even when self-update is disabled.
pub fn updates() -> Option<PathBuf> {
    Some(cache()?.join("Updates"))
}
#[cfg(target_arch = "wasm32")]
#[inline]
pub fn updates() -> Option<PathBuf> { None }

/// No upstream sources for storage seeding, recent tabs, browser cookies or sidecar import.
pub fn official() -> Vec<PathBuf> {
    Vec::new()
}
#[cfg(target_arch = "wasm32")]
#[inline]
pub fn official() -> Vec<PathBuf> { Vec::new() }

/// Browser and office engines, profiles and sockets are private to this channel.
#[cfg(not(target_arch = "wasm32"))]
pub fn engine() -> Option<AppDirs> {
    let app = app()?;
    Some(app.sibling(&format!("{}.engine", app.id())))
}

/// The folder the Hex dictation app writes its endpoint file to.
#[cfg(not(target_arch = "wasm32"))]
pub fn hex_support() -> Option<PathBuf> {
    Some(app()?.sibling("hex").data().to_owned())
}

/// Where Export saves a session or debug logs.
/// On Windows, honors the user's Downloads known folder (including OneDrive or custom drive
/// redirection) unless `RUNE_DIRS_ROOT` roots all folders under a scratch directory.
#[cfg(not(target_arch = "wasm32"))]
pub fn downloads() -> Option<PathBuf> {
    let app = app()?;
    #[cfg(target_os = "windows")]
    if !app.is_rooted()
        && let Some(dir) = win_install::downloads()
    {
        return Some(dir);
    }
    Some(app.downloads()?.to_owned())
}
#[cfg(target_arch = "wasm32")]
#[inline]
pub fn downloads() -> Option<PathBuf> { None }

/// The user's home folder as text (`USERPROFILE` on Windows), or empty when there is none.
#[cfg(not(target_arch = "wasm32"))]
pub fn home() -> String {
    app().and_then(AppDirs::home).map(|h| h.to_string_lossy().into_owned()).unwrap_or_default()
}
#[cfg(target_arch = "wasm32")]
#[inline]
pub fn home() -> String { String::new() }

impl App {
    /// `dir` on `server` with that server's home folder shown as `~`: this machine's (the
    /// fixture's, in a fixture run) for the app's own server, another's as it reported it
    /// (`servers::health::home`), else the folder as it is (`previewPath`, `tab-nav.tsx:146-155`).
    pub(crate) fn tilde(&self, server: &opencode_kit::servers::ServerKey, dir: &str) -> String {
        self.home_folder_on(server).map_or_else(|| dir.to_owned(), |home| opencode_kit::path::tilde(dir, &home))
    }

    /// The home folder of the server the turn works against, once known and while Settings ›
    /// Experimental › Home folder is on.
    pub(crate) fn home_folder(&self) -> Option<Cow<'_, str>> {
        self.settings.home_folder().then(|| self.home_folder_on(crate::servers::runtime::active(self))).flatten()
    }

    fn home_folder_on(&self, server: &opencode_kit::servers::ServerKey) -> Option<Cow<'_, str>> {
        if crate::servers::runtime::is_local_sidecar(server) {
            return (!self.home.is_empty()).then(|| Cow::Borrowed(self.home.as_str()));
        }
        crate::servers::health::home(server).map(Cow::Owned)
    }
}
