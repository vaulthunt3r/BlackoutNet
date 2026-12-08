//! Explicit markers keep old portable builds compatible and installed data out of the app folder.
use std::path::{Path, PathBuf};

#[derive(serde::Serialize, Debug)]
pub struct Layout {
    pub mode: &'static str,
    pub data_directory: PathBuf,
    pub webview_directory: PathBuf,
}

fn resolve(base: &Path, profile: Option<&Path>, installed: bool, portable: bool) -> Layout {
    let installed = installed && !portable && profile.is_some();
    let data_directory = if installed {
        profile.unwrap().join("BlackoutNet").join("data")
    } else {
        base.join("data")
    };
    Layout {
        mode: if installed { "installed" } else { "portable" },
        webview_directory: data_directory.join("webview"),
        data_directory,
    }
}

pub fn current() -> Layout {
    let base = std::env::current_exe().ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let profile = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(PathBuf::from);
    resolve(&base, profile.as_deref(), base.join("installed.mode").is_file(), base.join("portable.mode").is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_and_explicit_portable_keep_data_beside_executable() {
        for (installed, portable) in [(false, false), (false, true), (true, true)] {
            let layout = resolve(Path::new("app"), Some(Path::new("profile")), installed, portable);
            assert_eq!(layout.mode, "portable");
            assert_eq!(layout.data_directory, Path::new("app/data"));
            assert_eq!(layout.webview_directory, Path::new("app/data/webview"));
        }
    }
    #[test]
    fn installed_updates_share_profile_data_across_versions() {
        for folder in ["version-one", "version-two"] {
            let layout = resolve(Path::new(folder), Some(Path::new("profile")), true, false);
            assert_eq!(layout.mode, "installed");
            assert_eq!(layout.data_directory, Path::new("profile/BlackoutNet/data"));
        }
    }
    #[test]
    fn missing_profile_falls_back_without_panicking() {
        assert_eq!(resolve(Path::new("app"), None, true, false).data_directory, Path::new("app/data"));
    }
}
