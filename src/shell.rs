use crate::{
    Error, Result,
    arg_parser::Arg,
    command::{Command, Fd},
    utils,
};
use std::{
    env,
    io::{BufRead, BufReader, BufWriter, StderrLock, StdinLock, StdoutLock, Write},
    path::PathBuf,
    process,
    str::FromStr,
};

pub struct Shell<'a> {
    stdin: BufReader<StdinLock<'static>>,
    stdout: BufWriter<StdoutLock<'static>>,
    stderr: BufWriter<StderrLock<'static>>,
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
            writeln!(self.stderr, "{input}: not found")?;
            self.stderr.flush()?;
            return Ok(false);
        };

        let (mut stdout_writer, mut stderr_writer): (Box<dyn Write>, Box<dyn Write>) = match &cmd {
            Command::Pwd(Some(redirect))
            | Command::Echo(_, Some(redirect))
            | Command::Type(_, Some(redirect))
            | Command::Cd(_, Some(redirect)) => match redirect.fd {
                Fd::Stdout => (
                    Box::new(std::fs::File::create(&redirect.file)?),
                    Box::new(&mut self.stderr),
                ),
                Fd::Stderr => (
                    Box::new(&mut self.stdout),
                    Box::new(std::fs::File::create(&redirect.file)?),
                ),
            },
            _ => (Box::new(&mut self.stdout), Box::new(&mut self.stderr)),
        };

        match cmd {
            Command::Pwd(_) => {
                writeln!(stdout_writer, "{}", self.cur_dir.display())?;
                stdout_writer.flush()?;
            }

            Command::Path(path_cmd, mut args, redirect) => {
                use std::process::Command as ProcessCommand;

                // todo: replace for release
                // let mut cmd = process::Command::new(&path_cmd.path);
                let mut cmd = process::Command::new(&path_cmd.name);

                if let Some(ref mut parser) = args {
                    for arg in parser {
                        match arg.to_cow() {
                            std::borrow::Cow::Borrowed(s) => cmd.arg(s),
                            std::borrow::Cow::Owned(ref s) => cmd.arg(s),
                        };
                    }
                }

                match redirect {
                    Some(ref redir) => match redir.fd {
                        Fd::Stdout => {
                            let file = std::fs::File::create(&redir.file)?;
                            cmd.stdout(file);
                            cmd.stderr(std::process::Stdio::inherit());
                        }
                        Fd::Stderr => {
                            let file = std::fs::File::create(&redir.file)?;
                            cmd.stderr(file);
                            cmd.stdout(std::process::Stdio::inherit());
                        }
                    },
                    None => {
                        cmd.stdout(std::process::Stdio::inherit());
                        cmd.stderr(std::process::Stdio::inherit());
                    }
                }

                cmd.stdin(std::process::Stdio::inherit());

                match cmd.status() {
                    Ok(_) => {}
                    Err(e) => {
                        writeln!(stderr_writer, "{}: {}", path_cmd.name, e)?;
                        stderr_writer.flush()?;
                    }
                }
            }

            Command::Exit => {
                return Ok(true);
            }

            Command::Echo(args, _) => {
                let mut first = true;

                if let Some(mut args) = args {
                    while let Some(arg) = args.next() {
                        if !first {
                            write!(stdout_writer, " ")?;
                        }
                        for ch in arg.as_str() {
                            write!(stdout_writer, "{}", ch)?;
                        }
                        first = false;
                    }
                }

                writeln!(stdout_writer)?;
                stdout_writer.flush()?;
            }

            Command::Cd(args, _) => {
                let mut path = if let Some(mut args) = args {
                    args.next().unwrap_or(Arg::new("./"))
                } else {
                    Arg::new("./")
                };

                // home directory
                let cd_path = if path.equals("~") || path.starts_with("~/") {
                    let Some(home) = utils::fs::get_home_dir() else {
                        writeln!(stderr_writer, "cd: HOME not set")?;
                        stderr_writer.flush()?;
                        return Ok(false);
                    };

                    if path.equals("~") {
                        home
                    } else {
                        home.join(&path.to_cow()[2..])
                    }
                } else {
                    PathBuf::from(path.to_cow().as_ref())
                };

                let cur_dir = if cd_path.is_absolute() {
                    cd_path
                } else {
                    utils::fs::resolve_relative_path(self.cur_dir.clone(), cd_path)
                };

                if !cur_dir.exists() {
                    writeln!(
                        stderr_writer,
                        "cd: {}: No such file or directory",
                        path.as_raw()
                    )?;
                    stderr_writer.flush()?;
                    return Ok(false);
                }

                if !cur_dir.is_dir() {
                    writeln!(stderr_writer, "cd: {}: Not a directory", path.as_raw())?;
                    stderr_writer.flush()?;
                    return Ok(false);
                }

                self.cur_dir = cur_dir;
            }

            Command::Type(args, _) => {
                if let Some(mut args) = args {
                    let cmd_name = args.next().unwrap_or(Arg::new(""));

                    if cmd_name.is_empty() {
                        writeln!(stderr_writer, "expected a command after 'type' keyword")?;
                        stderr_writer.flush()?;
                    } else {
                        let cmd_str = cmd_name.to_cow();

                        if let Some(cmd) = Command::parse(&cmd_str, &self.path) {
                            match cmd {
                                Command::Path(path_cmd, _, _) => {
                                    writeln!(
                                        stdout_writer,
                                        "{} is {}",
                                        cmd_str,
                                        path_cmd.path.display()
                                    )?;
                                }
                                _ => {
                                    writeln!(stdout_writer, "{} is a shell builtin", cmd_str)?;
                                }
                            }
                        } else {
                            writeln!(stderr_writer, "{}: not found", cmd_str)?;
                            stderr_writer.flush()?;
                        }
                    }

                    stdout_writer.flush()?;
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
        stderr: BufWriter<StderrLock<'static>>,
    ) -> Self {
        Self {
            stdout,
            stdin,
            stderr,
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
