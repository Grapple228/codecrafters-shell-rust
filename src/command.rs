use std::{
    path::PathBuf,
    str::{Split, SplitWhitespace},
};

use crate::{ArgParser, utils};

pub type Args<'a> = Option<ArgParser<'a>>;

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
    Echo(Args<'a>),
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

        let (cmd, args) = if let Some((cmd, args)) = trimmed.split_once(' ') {
            (cmd, Some(ArgParser::new(args)))
        } else {
            (trimmed, None)
        };

        match cmd {
            "exit" => Some(Self::Exit),
            "pwd" => Some(Self::Pwd),
            "echo" => Some(Self::Echo(args)),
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
