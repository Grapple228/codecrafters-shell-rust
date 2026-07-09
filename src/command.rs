use std::{
    borrow::Cow,
    path::PathBuf,
    str::{Split, SplitWhitespace},
};

use crate::{ArgParser, utils};

pub type Args<'a> = Option<ArgParser<'a>>;

#[repr(u8)]
pub enum Fd {
    Stdout = 1,
    Stderr = 2,
}

pub struct Redirect {
    pub fd: Fd,
    pub file: String,
    // true if >>, false if >
    pub append: bool,
}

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
    Cd(Args<'a>, Option<Redirect>),
    Exit,
    Pwd(Option<Redirect>),
    Echo(Args<'a>, Option<Redirect>),
    Type(Args<'a>, Option<Redirect>),

    Path(PathCommand, Args<'a>, Option<Redirect>),
}

impl<'a> Command<'a> {
    pub fn name(&self) -> &str {
        match self {
            Command::Pwd(_) => "pwd",
            Command::Exit => "exit",
            Command::Cd(_, _) => "cd",
            Command::Echo(_, _) => "echo",
            Command::Type(_, _) => "type",
            Command::Path(path, _, _) => &path.name,
        }
    }

    pub fn parse(input: &'a str, path_dirs: &[&str]) -> Option<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return None;
        }

        let (cmd_part, redirect) = Self::parse_redirect(trimmed);

        let mut args = ArgParser::new(cmd_part);

        let first_arg = args.next()?;
        let cmd_str = first_arg.to_cow();

        match cmd_str.as_ref() {
            "exit" => Some(Self::Exit),
            "pwd" => Some(Self::Pwd(redirect)),
            "echo" => Some(Self::Echo(Some(args), redirect)),
            "type" => Some(Self::Type(Some(args), redirect)),
            "cd" => Some(Self::Cd(Some(args), redirect)),
            other => {
                let Some(path_command) = PathCommand::find_in_path(other, path_dirs) else {
                    return None;
                };

                Some(Self::Path(path_command, Some(args), redirect))
            }
        }
    }

    fn parse_redirect(input: &str) -> (&str, Option<Redirect>) {
        let bytes = input.as_bytes();
        let mut in_single = false;
        let mut in_double = false;
        let mut escape = false;

        // Ищем "1>", "2>" или ">" вне кавычек
        for i in 0..bytes.len() {
            let b = bytes[i];

            if escape {
                escape = false;
                continue;
            }

            match b {
                b'\\' => escape = true,
                b'\'' if !in_double => in_single = !in_single,
                b'"' if !in_single => in_double = !in_double,
                b'>' if !in_single && !in_double => {
                    // Нашли >

                    // Определяем fd и где заканчивается команда
                    let (cmd_end, fd) = if i >= 1 && bytes[i - 1] == b'1' {
                        // "1>" - stdout
                        (i - 1, Fd::Stdout)
                    } else if i >= 1 && bytes[i - 1] == b'2' {
                        // "2>" - stderr
                        (i - 1, Fd::Stderr)
                    } else {
                        // ">" - по умолчанию stdout
                        (i, Fd::Stdout)
                    };

                    let cmd_part = input[..cmd_end].trim_end();

                    // Проверяем на >>
                    let append = i + 1 < bytes.len() && bytes[i + 1] == b'>';
                    let file_start = if append { i + 2 } else { i + 1 };

                    let file_part = input[file_start..].trim();
                    let file = Self::parse_file_arg(file_part);

                    return (cmd_part, Some(Redirect { fd, file, append }));
                }
                _ => {}
            }
        }

        (input, None)
    }

    fn parse_file_arg(input: &str) -> String {
        // Убираем кавычки у имени файла
        let mut parser = ArgParser::new(input);
        if let Some(arg) = parser.next() {
            arg.to_cow().to_string()
        } else {
            input.to_string()
        }
    }
}
