use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::io::{StdinLock, StdoutLock, stdin, stdout};
use std::str::Split;
mod error;

pub use error::{Error, Result};

pub struct Shell {
    stdin: BufReader<StdinLock<'static>>,
    stdout: BufWriter<StdoutLock<'static>>,
}

pub type Args<'a> = Option<Split<'a, char>>;

pub enum Command<'a> {
    Exit,
    Echo(Args<'a>),
    Type(Args<'a>),
}

impl<'a> Command<'a> {
    pub const fn name(&self) -> &str {
        match self {
            Command::Exit => "exit",
            Command::Echo(_) => "echo",
            Command::Type(_) => "type",
        }
    }

    pub const fn requires_args(&self) -> bool {
        match self {
            Command::Echo(_) => true,
            Command::Type(_) => true,
            _ => false,
        }
    }

    pub const fn typ(&self) -> &str {
        match self {
            Command::Exit => "exit is a shell builtin",
            Command::Echo(_) => "echo is a shell builtin",
            Command::Type(_) => "type is a shell builtin",
        }
    }
}

impl<'a> Command<'a> {
    pub fn parse(input: &'a str) -> Option<Self> {
        let (cmd, args) = if let Some((cmd, args)) = input.split_once(' ') {
            let args = args.split(' ');

            (cmd, Some(args))
        } else {
            (input, None)
        };

        match cmd {
            "exit" => Some(Self::Exit),
            "echo" => Some(Self::Echo(args)),
            "type" => Some(Self::Type(args)),

            _ => None,
        }
    }
}

fn main() -> Result<()> {
    let stdin = BufReader::new(stdin().lock());
    let stdout = BufWriter::new(stdout().lock());

    let mut shell = Shell::new(stdin, stdout);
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

impl Shell {
    pub fn handle_input(&mut self, input: &str) -> Result<bool> {
        let Some(cmd) = Command::parse(input) else {
            writeln!(self.stdout, "{input}: not found");
            return Ok(false);
        };

        match cmd {
            Command::Exit => {
                return Ok(true);
            }

            Command::Echo(args) => {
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

            Command::Type(args) => {
                if let Some(mut args) = args {
                    // get command name after 'type'
                    let Some(cmd) = args.next() else {
                        writeln!(self.stdout, "expected a command after 'type' keyword");
                        return Ok(false);
                    };

                    // parse command name after 'type'
                    let Some(cmd) = Command::parse(cmd) else {
                        writeln!(self.stdout, "{cmd}: not found");
                        return Ok(false);
                    };

                    writeln!(self.stdout, "{}", cmd.typ());
                }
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
