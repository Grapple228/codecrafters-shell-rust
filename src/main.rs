use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::io::{StdinLock, StdoutLock, stdin, stdout};
use std::path::{Path, PathBuf};
use std::str::{Split, SplitWhitespace};
use std::{os, process};
mod error;

pub use error::{Error, Result};

const PATH_SEPARATOR: char = if cfg!(target_os = "windows") {
    ';'
} else {
    ':'
};

pub struct Shell<'a> {
    stdin: BufReader<StdinLock<'static>>,
    stdout: BufWriter<StdoutLock<'static>>,
    path: Vec<&'a str>,
}

pub type Args<'a> = Option<SplitWhitespace<'a>>;

pub struct PathCommand {
    name: String,
    path: PathBuf,
}

pub enum Command<'a> {
    Exit,
    Echo(Option<Split<'a, char>>),
    Type(Args<'a>),

    Path(PathCommand, Args<'a>),
}

impl<'a> Command<'a> {
    pub fn name(&self) -> &str {
        match self {
            Command::Exit => "exit",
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
            "type" => Some(Self::Type(args)),
            other => {
                let Some(path_command) = find_in_path(other, path_dirs) else {
                    return None;
                };

                Some(Self::Path(path_command, args))
            }
        }
    }
}

fn is_executable(path: &PathBuf) -> bool {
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

fn find_in_path(command: &str, path_dirs: &[&str]) -> Option<PathCommand> {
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
            if full_path.is_file() && is_executable(&full_path) {
                return Some(PathCommand {
                    name: command.to_string(), // Используем оригинальное имя
                    path: full_path,
                });
            }
        }
    }
    None
}

fn main() -> Result<()> {
    let path = std::env::var("PATH").unwrap_or_default();
    let path: Vec<&str> = path
        .split(PATH_SEPARATOR)
        .filter(|s| !s.is_empty())
        .collect();
    let stdin = BufReader::new(stdin().lock());
    let stdout = BufWriter::new(stdout().lock());

    let mut shell = Shell::new(path, stdin, stdout);
    let mut line_buffer = String::with_capacity(256);

    loop {
        shell.write_prompt("$ ")?;

        if let Some(input) = shell.read_line(&mut line_buffer)? {
            if shell.handle_input(input)? {
                break;
            }
        } else {
            break; // EOF
        }
    }

    Ok(())
}

impl<'a> Shell<'a> {
    pub fn handle_input(&mut self, input: &str) -> Result<bool> {
        let Some(cmd) = Command::parse(input, &self.path) else {
            writeln!(self.stdout, "{input}: not found");
            self.stdout.flush()?;
            return Ok(false);
        };

        match cmd {
            Command::Path(path_cmd, args) => {
                use std::process::Command as ProcessCommand;

                let mut cmd = process::Command::new(&path_cmd.name);

                if let Some(args) = args {
                    cmd.args(args);
                }

                cmd.stdin(std::process::Stdio::inherit())
                    .stdout(std::process::Stdio::inherit())
                    .stderr(std::process::Stdio::inherit());

                match cmd.status() {
                    Ok(exit_status) => {
                        if !exit_status.success() {
                            let code = exit_status.code().unwrap_or(-1);
                            writeln!(self.stdout, "{}: exited with code {}", path_cmd.name, code)?;
                            self.stdout.flush()?;
                        }
                    }
                    Err(e) => {
                        writeln!(self.stdout, "{}: {}", path_cmd.name, e)?;
                        self.stdout.flush()?;
                    }
                }
            }

            Command::Exit => {
                return Ok(true);
            }

            Command::Echo(args) => {
                if let Some(args) = args {
                    let result: String = args.collect::<Vec<_>>().join(" ");
                    writeln!(self.stdout, "{}", result)?;
                } else {
                    writeln!(self.stdout)?;
                }
                self.stdout.flush()?;
            }

            Command::Type(args) => {
                if let Some(mut args) = args {
                    let cmd_name = args.next().unwrap_or("");

                    if cmd_name.is_empty() {
                        writeln!(self.stdout, "expected a command after 'type' keyword")?;
                    } else if let Some(cmd) = Command::parse(cmd_name, &self.path) {
                        match cmd {
                            Command::Path(path_cmd, _) => {
                                writeln!(
                                    self.stdout,
                                    "{} is {}",
                                    cmd_name,
                                    path_cmd.path.display()
                                )?;
                            }
                            _ => {
                                writeln!(self.stdout, "{} is a shell builtin", cmd_name)?;
                            }
                        }
                    } else {
                        writeln!(self.stdout, "{}: not found", cmd_name)?;
                    }
                    self.stdout.flush()?;
                }
            }
        }

        Ok(false)
    }

    pub fn new(
        path: Vec<&'a str>,
        stdin: BufReader<StdinLock<'static>>,
        stdout: BufWriter<StdoutLock<'static>>,
    ) -> Self {
        Self {
            stdin,
            stdout,
            path,
        }
    }

    pub fn write_prompt(&mut self, prompt: &str) -> Result<()> {
        self.stdout.write_all(prompt.as_bytes())?;
        self.stdout.flush()?;
        Ok(())
    }

    pub fn read_line<'b>(&mut self, buffer: &'b mut String) -> Result<Option<&'b str>> {
        buffer.clear();
        let bytes_read = self.stdin.read_line(buffer)?;

        if bytes_read == 0 {
            return Ok(None);
        }

        // Убираем завершающий перенос строки
        if buffer.ends_with('\n') {
            buffer.pop();
            if buffer.ends_with('\r') {
                buffer.pop();
            }
        }

        Ok(Some(buffer.as_str()))
    }
}
