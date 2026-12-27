//! NoLimitsAI's per-channel Windows install identity and mapping to
//! `rune_update::win_install::ProductSpec`.

#![forbid(unsafe_code)]

#[cfg(feature = "runtime")]
use rune_update::win_install::ProductSpec;

/// The app's executable in the install root.
pub const EXE: &str = "opencode-desktop.exe";
/// The app's packaged library beside [`EXE`] (`apps/desktop-thin` + `apps/desktop-library`).
pub const DLL: &str = "opencode-desktop.dll";
/// Display publisher name shown in Apps & features and PE `CompanyName`.
pub const PUBLISHER: &str = "NoLimitsAI";
pub const HOMEPAGE: &str = "https://nolimitsai.net";
/// The stable deep-link scheme. Other channels own separate handlers.
pub const OPENCODE_SCHEME: &str = "nolimitsai";
pub const STABLE_ID: &str = "net.nolimitsai.desktop";
pub const DEV_ID: &str = "net.nolimitsai.desktop.dev";
pub(crate) const BETA_ID: &str = "net.nolimitsai.desktop.beta";
pub const LOCAL_ID: &str = "net.nolimitsai.desktop.local";

/// The release channel `channel` names when it is an app of its own beside dev's: `stable` or
/// `beta` (`electron-builder.config.ts`).
pub fn side_by_side(channel: Option<&str>) -> Option<&'static str> {
    match channel {
        Some("stable") => Some("stable"),
        Some("beta") => Some("beta"),
        _ => None,
    }
}

/// The name a build of `channel` shows when its title isn't set.
pub fn default_name(channel: Option<&str>) -> &'static str {
    match side_by_side(channel) {
        Some("stable") => "NoLimitsAI",
        Some(_) => "NoLimitsAI Beta",
        None => "NoLimitsAI Dev",
    }
}

fn default_scheme(channel: Option<&str>) -> &'static str {
    match channel {
        Some("stable") => OPENCODE_SCHEME,
        Some("dev") => "nolimitsai-dev",
        Some("beta") => "nolimitsai-beta",
        _ => "nolimitsai-local",
    }
}

/// One build's identity: its name, its AppUserModelID and its own URL scheme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Product {
    name: String,
    id: String,
    scheme: String,
    version: String,
}

impl Product {
    /// The profile, install folder, registry identity and instance lock must agree even
    /// when a packaging environment still contains the upstream bundle ID.
    pub fn channel_id(channel: Option<&str>) -> &'static str {
        match channel {
            Some("stable") => STABLE_ID,
            Some("beta") => BETA_ID,
            Some("dev") => DEV_ID,
            _ => LOCAL_ID,
        }
    }

    /// Keep the setup and desktop calling convention, but never take OS registrations
    /// (including shortcut names) from inherited OpenCode packaging overrides.
    pub fn from_build(
        _title: Option<&str>,
        _bundle_id: Option<&str>,
        channel: Option<&str>,
        _scheme: Option<&str>,
        version: &str,
    ) -> Product {
        Product {
            name: default_name(channel).to_owned(),
            id: Self::channel_id(channel).to_owned(),
            scheme: default_scheme(channel).to_owned(),
            version: version.to_owned(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn linux_id(&self) -> &str {
        &self.id
    }

    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    pub fn family(&self) -> &str {
        STABLE_ID
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Product {
        // A scratch --app-id is a tag, never an arbitrary registry key or another app's ID.
        let tag = id.into();
        if !tag.is_empty() && tag.len() <= 80
            && tag.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        {
            self.id = format!("{}.harness.{tag}", self.id);
        }
        self
    }

    #[cfg(feature = "runtime")]
    pub fn toast_activator(&self) -> String {
        self.to_spec().toast_activator()
    }

    pub fn folder(&self) -> String {
        self.id.clone()
    }

    /// Converts this channel identity into a generic `rune_update::win_install::ProductSpec`.
    #[cfg(feature = "runtime")]
    pub fn to_spec(&self) -> ProductSpec {
        let build_channel = option_env!("OPENCODE_RUNE_BUILD_CHANNEL")
            .filter(|s| !s.is_empty())
            .unwrap_or("local");
        let feed_channel = if build_channel == "stable" {
            "stable"
        } else {
            "dev"
        };
        #[cfg(windows)]
        let protected_data_dirs = {
            // Upstream profile names are deny-list entries only, never migration sources.
            let profiles = [
                STABLE_ID, DEV_ID, BETA_ID, LOCAL_ID,
                "ai.opencode.desktop", "ai.opencode.desktop.dev", "ai.opencode.desktop.beta",
                "rune-opencode", "rune-opencode.stable", "rune-opencode.beta", "rune-opencode.debug",
            ];
            let roaming = rune_update::win_install::folders::roaming_app_data();
            let env_roaming = std::env::var_os("APPDATA")
                .map(std::path::PathBuf::from)
                .filter(|p| p.is_absolute());
            roaming.into_iter().chain(env_roaming)
                .flat_map(|dir| profiles.into_iter().map(move |name| dir.join(name)))
                .collect::<Vec<_>>()
        };
        #[cfg(not(windows))]
        let protected_data_dirs = Vec::new();
        let mut spec = ProductSpec::new(&self.name, &self.id, EXE, &self.version)
            .with_folder(&self.id)
            .with_family(STABLE_ID, Vec::<String>::new())
            .with_scheme(&self.scheme)
            .with_companion_dll(DLL)
            .with_app_artifact("nolimitsai", "desktop")
            .with_channels(build_channel, feed_channel)
            .with_publisher(PUBLISHER)
            .with_homepage(HOMEPAGE)
            .with_accepted_artifacts(vec!["desktop".to_owned()])
            .with_protected_data_dirs(protected_data_dirs);
        if self.id == LOCAL_ID {
            spec = spec.with_shortcut_basename(format!("{} (Local)", self.name));
        }
        spec
    }
}
