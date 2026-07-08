#[cfg(target_os = "windows")]
use std::env;
use std::path::PathBuf;

use crate::command::PathCommand;

pub fn is_executable(path: &PathBuf) -> bool {
    if let Ok(metadata) = path.metadata() {
        let permissions = metadata.permissions();
        // В Unix-системах проверяем бит выполнения
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            permissions.mode() & 0o111 != 0 // Любой бит выполнения (user/group/other)
        }
        // В Windows просто проверяем, что файл существует
        #[cfg(windows)]
        {
            metadata.is_file()
        }
    } else {
        false
    }
}

pub fn get_home_dir() -> Option<PathBuf> {
    // Windows
    #[cfg(target_os = "windows")]
    if let Ok(path) = env::var("USERPROFILE") {
        return Some(PathBuf::from(path));
    }

    // Unix/Linux/Mac
    #[cfg(not(target_os = "windows"))]
    if let Ok(path) = env::var("HOME") {
        return Some(PathBuf::from(path));
    }

    None
}

pub fn resolve_relative_path(base: PathBuf, relative: PathBuf) -> PathBuf {
    let mut result = base;

    for component in relative.components() {
        match component {
            std::path::Component::ParentDir => {
                result.pop(); // поднимаемся на уровень выше
            }
            std::path::Component::CurDir => {
                // игнорируем .
            }
            std::path::Component::Normal(name) => {
                result.push(name);
            }
            _ => {}
        }
    }

    result
}
