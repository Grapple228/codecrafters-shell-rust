use std::{
    path::PathBuf,
    str::{Split, SplitWhitespace},
};

use crate::utils;

pub type Args<'a> = Option<SplitWhitespace<'a>>;

pub struct PathCommand {
    pub name: String,
    pub path: PathBuf,
}

impl PathCommand {
    pub fn find_in_path(command: &str, path_dirs: &[&str]) -> Option<PathCommand> {
        // 1. Определяем возможные расширения (для Windows)
        let extensions: Vec<&str> = if cfg!(target_os = "windows") {
            vec!["", ".exe", ".bat", ".cmd", ".com"]
        } else {
            vec![""]
        };

        // 2. Для каждой директории в PATH
        for dir in path_dirs {
            // 3. Проверяем с каждым расширением
            for ext in &extensions {
                let mut full_path = PathBuf::from(dir);
                full_path.push(format!("{}{}", command, ext)); // Собираем полный путь

                // 4. Проверяем существует ли файл и исполняемый ли он
                if full_path.is_file() && utils::fs::is_executable(&full_path) {
                    return Some(PathCommand {
                        name: command.to_string(), // Используем оригинальное имя
                        path: full_path,
                    });
                }
            }
        }
        None
    }
}

pub enum Command<'a> {
    Cd(Args<'a>),
    Exit,
    Pwd,
    Echo(Option<Split<'a, char>>),
    Type(Args<'a>),

    Path(PathCommand, Args<'a>),
}

impl<'a> Command<'a> {
    pub fn name(&self) -> &str {
        match self {
            Command::Pwd => "pwd",
            Command::Exit => "exit",
            Command::Cd(_) => "cd",
            Command::Echo(_) => "echo",
            Command::Type(_) => "type",
            Command::Path(path, _) => &path.name,
        }
    }

    pub fn parse(input: &'a str, path_dirs: &[&str]) -> Option<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return None;
        }

        // echo
        if let Some(rest) = trimmed.strip_prefix("echo ") {
            return Some(Self::Echo(Some(rest.trim().split(' '))));
        } else if trimmed == "echo" {
            return Some(Self::Echo(None));
        }

        // other
        let (cmd, args) = match trimmed.find(char::is_whitespace) {
            Some(pos) => {
                let (cmd, rest) = trimmed.split_at(pos);
                (cmd, Some(rest.split_whitespace()))
            }
            None => (trimmed, None),
        };

        match cmd {
            "exit" => Some(Self::Exit),
            "pwd" => Some(Self::Pwd),
            "type" => Some(Self::Type(args)),
            "cd" => Some(Self::Cd(args)),
            other => {
                let Some(path_command) = PathCommand::find_in_path(other, path_dirs) else {
                    return None;
                };

                Some(Self::Path(path_command, args))
            }
        }
    }
}
