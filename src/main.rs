use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::io::{StdinLock, StdoutLock, stdin, stdout};
use std::str::Split;
mod error;

pub use error::{Error, Result};

fn main() -> Result<()> {
    let stdin = BufReader::new(stdin().lock());
    let stdout = BufWriter::new(stdout().lock());

    let mut shell = Shell::new(stdin, stdout);
    let mut line_buffer = String::with_capacity(256);

    loop {
        shell.write_prompt("$ ")?;

        if let Some(input) = shell.read_line(&mut line_buffer)? {
            let (cmd, args) = if let Some((cmd, args)) = input.split_once(' ') {
                let args = args.split(' ');

                (cmd, Some(args))
            } else {
                (input, None)
            };

            if shell.handle_command(cmd, args)? {
                break;
            }
        } else {
            break; // EOF
        }
    }

    Ok(())
}

pub struct Shell {
    stdin: BufReader<StdinLock<'static>>,
    stdout: BufWriter<StdoutLock<'static>>,
}

impl Shell {
    pub fn handle_command(&mut self, cmd: &str, args: Option<Split<char>>) -> Result<bool> {
        match cmd {
            "exit" => {
                return Ok(true);
            }

            "echo" => {
                if let Some(args) = args {
                    let mut result = String::new();

                    for arg in args {
                        result.push_str(arg);
                        result.push(' ');
                    }
                    // pop last whitespace
                    result.pop();

                    writeln!(self.stdout, "{result}");
                }
            }

            _ => {
                writeln!(self.stdout, "{cmd}: command not found");
            }
        }

        Ok(false)
    }

    pub fn new(
        stdin: BufReader<StdinLock<'static>>,
        stdout: BufWriter<StdoutLock<'static>>,
    ) -> Self {
        Self { stdin, stdout }
    }

    pub fn write_prompt(&mut self, prompt: &str) -> Result<()> {
        self.stdout.write_all(prompt.as_bytes())?;
        self.stdout.flush()?;
        Ok(())
    }

    pub fn read_line<'a>(&mut self, buffer: &'a mut String) -> Result<Option<&'a str>> {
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
