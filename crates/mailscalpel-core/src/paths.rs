// SPDX-License-Identifier: MPL-2.0
//! Pure path selection; resolving a path never creates a directory.

use crate::error::CoreError;
use std::{
    env,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Platform {
    Linux,
    Windows,
    MacOS,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionMode {
    Standard,
    Portable,
    Private,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SessionSettings {
    pub private: bool,
    pub portable: bool,
    pub data_dir: Option<PathBuf>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PathContext {
    pub platform: Platform,
    pub executable: PathBuf,
    pub home: Option<PathBuf>,
    pub xdg_data_home: Option<PathBuf>,
    pub windows_local_app_data: Option<PathBuf>,
    pub portable_marker_present: bool,
}

impl PathContext {
    /// The only filesystem read is checking for `portable.flag`; no data is written.
    pub fn from_process() -> Result<Self, CoreError> {
        let platform = match env::consts::OS {
            "linux" => Platform::Linux,
            "windows" => Platform::Windows,
            "macos" => Platform::MacOS,
            _ => Platform::Other,
        };
        let executable =
            env::current_exe().map_err(|_| CoreError::InvalidPath("cannot locate executable"))?;
        let base = portable_base(platform, &executable)?;
        let portable_marker_present = base.join("portable.flag").is_file();
        Ok(Self {
            platform,
            executable,
            home: env::var_os(if platform == Platform::Windows {
                "USERPROFILE"
            } else {
                "HOME"
            })
            .map(PathBuf::from),
            xdg_data_home: env::var_os("XDG_DATA_HOME").map(PathBuf::from),
            windows_local_app_data: env::var_os("LOCALAPPDATA").map(PathBuf::from),
            portable_marker_present,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedPaths {
    mode: SessionMode,
    /// `None` means no app-managed persistent location exists for this session.
    data_root: Option<PathBuf>,
}

impl ResolvedPaths {
    pub const fn mode(&self) -> SessionMode {
        self.mode
    }
    pub fn data_root(&self) -> Option<&Path> {
        self.data_root.as_deref()
    }
}

pub fn resolve_paths(
    context: &PathContext,
    settings: &SessionSettings,
) -> Result<ResolvedPaths, CoreError> {
    if settings.private {
        return Ok(ResolvedPaths {
            mode: SessionMode::Private,
            data_root: None,
        });
    }
    if settings.portable && settings.data_dir.is_some() {
        return Err(CoreError::InvalidPath(
            "--portable conflicts with --data-dir",
        ));
    }
    if let Some(data_dir) = &settings.data_dir {
        if !data_dir.is_absolute() {
            return Err(CoreError::InvalidPath("--data-dir must be absolute"));
        }
        return Ok(ResolvedPaths {
            mode: SessionMode::Standard,
            data_root: Some(data_dir.clone()),
        });
    }
    if settings.portable || context.portable_marker_present {
        return Ok(ResolvedPaths {
            mode: SessionMode::Portable,
            data_root: Some(
                portable_base(context.platform, &context.executable)?.join("mailscalpel-data"),
            ),
        });
    }
    let root = match context.platform {
        Platform::Linux => context
            .xdg_data_home
            .as_ref()
            .filter(|path| path.is_absolute())
            .map(|path| path.join("mailscalpel"))
            .or_else(|| {
                context
                    .home
                    .as_ref()
                    .filter(|path| path.is_absolute())
                    .map(|home| home.join(".local").join("share").join("mailscalpel"))
            }),
        Platform::Windows => context
            .windows_local_app_data
            .as_ref()
            .filter(|path| path.is_absolute())
            .map(|path| path.join("MailScalpel"))
            .or_else(|| {
                context
                    .home
                    .as_ref()
                    .filter(|path| path.is_absolute())
                    .map(|home| home.join("AppData").join("Local").join("MailScalpel"))
            }),
        Platform::MacOS => context
            .home
            .as_ref()
            .filter(|path| path.is_absolute())
            .map(|home| {
                home.join("Library")
                    .join("Application Support")
                    .join("MailScalpel")
            }),
        Platform::Other => None,
    }
    .ok_or(CoreError::InvalidPath(
        "no platform application data directory",
    ))?;
    Ok(ResolvedPaths {
        mode: SessionMode::Standard,
        data_root: Some(root),
    })
}

fn portable_base(platform: Platform, executable: &Path) -> Result<&Path, CoreError> {
    if platform == Platform::MacOS {
        for ancestor in executable.ancestors() {
            if ancestor
                .extension()
                .is_some_and(|extension| extension == "app")
            {
                return ancestor
                    .parent()
                    .ok_or(CoreError::InvalidPath("bundle has no parent"));
            }
        }
    }
    executable
        .parent()
        .ok_or(CoreError::InvalidPath("executable has no parent"))
}
