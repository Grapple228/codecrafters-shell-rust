use crate::{Error, Result, command::Command, utils};
use std::{
    env,
    io::{BufRead, BufReader, BufWriter, StdinLock, StdoutLock, Write},
    path::PathBuf,
    process,
    str::FromStr,
};

pub struct Shell<'a> {
    stdin: BufReader<StdinLock<'static>>,
    stdout: BufWriter<StdoutLock<'static>>,
    path: Vec<&'a str>,

    cur_dir: PathBuf,
}

impl<'a> Shell<'a> {
    pub fn handle_input(&mut self, input: &str) -> Result<bool> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Ok(false);
        }

        let Some(cmd) = Command::parse(input, &self.path) else {
            writeln!(self.stdout, "{input}: not found");
            self.stdout.flush()?;
            return Ok(false);
        };

        match cmd {
            Command::Pwd => {
                writeln!(self.stdout, "{}", self.cur_dir.display())?;
                self.stdout.flush()?;
            }

            Command::Path(path_cmd, args) => {
                use std::process::Command as ProcessCommand;

                // todo: replace for release
                // let mut cmd = process::Command::new(&path_cmd.path);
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

            Command::Cd(args) => {
                let mut path = if let Some(mut args) = args {
                    args.next().unwrap_or("./")
                } else {
                    "./"
                };

                // home directory
                let cd_path = if path == "~" || path.starts_with("~/") {
                    let Some(home) = utils::fs::get_home_dir() else {
                        writeln!(self.stdout, "cd: HOME not set")?;
                        return Ok(false);
                    };

                    if path == "~" {
                        home
                    } else {
                        home.join(&path[2..]) // пропускаем "~/"
                    }
                } else {
                    PathBuf::from(path)
                };

                let cur_dir = if cd_path.is_absolute() {
                    cd_path
                } else {
                    utils::fs::resolve_relative_path(self.cur_dir.clone(), cd_path)
                };

                if !cur_dir.exists() {
                    writeln!(self.stdout, "cd: {}: No such file or directory", path);
                    return Ok(false);
                }

                if !cur_dir.is_dir() {
                    writeln!(self.stdout, "cd: {}: Not a directory", path)?;
                    return Ok(false);
                }

                self.cur_dir = cur_dir;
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
        cur_dir: PathBuf,
        path: Vec<&'a str>,
        stdin: BufReader<StdinLock<'static>>,
        stdout: BufWriter<StdoutLock<'static>>,
    ) -> Self {
        Self {
            stdin,
            stdout,
            path,
            cur_dir,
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
