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
