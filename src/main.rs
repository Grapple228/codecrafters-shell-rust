use std::{
    env,
    io::{BufReader, BufWriter, stderr, stdin, stdout},
};

use codecrafters_shell::{Error, Result, Shell, consts::PATH_SEPARATOR};

fn main() -> Result<()> {
    let path = std::env::var("PATH").unwrap_or_default();
    let path: Vec<&str> = path
        .split(PATH_SEPARATOR)
        .filter(|s| !s.is_empty())
        .collect();
    let stdin = BufReader::new(stdin().lock());
    let stdout = BufWriter::new(stdout().lock());
    let stderr = BufWriter::new(stderr().lock());

    let cur_dir = env::current_dir()?;

    let mut shell = Shell::new(cur_dir, path, stdin, stdout, stderr);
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
