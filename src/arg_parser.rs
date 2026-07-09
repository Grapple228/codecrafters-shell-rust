use std::{
    borrow::Cow,
    ops::{Index, IndexMut, Range},
    slice::SliceIndex,
};

pub struct ArgParser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> ArgParser<'a> {
    pub fn new(input: &'a str) -> Self {
        ArgParser { input, pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.input.as_bytes().get(self.pos).copied()
    }

    fn advance(&mut self) {
        if self.pos < self.input.len() {
            self.pos += 1;
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\t' {
                self.advance();
            } else {
                break;
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Arg<'a> {
    raw: &'a str,
}

impl<'a> Arg<'a> {
    pub fn new(arg: &'a str) -> Arg<'a> {
        Self { raw: arg }
    }

    pub fn is_empty(&self) -> bool {
        self.as_str().next().is_none()
    }

    fn needs_processing(&self) -> bool {
        let bytes = self.raw.as_bytes();
        for &b in bytes {
            if b == b'\'' || b == b'"' || b == b'\\' {
                return true;
            }
        }
        false
    }

    // Возвращает Cow<str> - заимствованную если возможно, иначе владеющую
    pub fn to_cow(&self) -> Cow<'a, str> {
        if !self.needs_processing() {
            Cow::Borrowed(self.raw)
        } else {
            Cow::Owned(self.as_str().collect())
        }
    }

    // Возвращает сырой слайс как есть
    pub fn as_raw(&self) -> &'a str {
        self.raw
    }

    // Для сравнения в тестах - обрабатывает кавычки и экранирование
    pub fn as_str(&self) -> ProcessedArg<'a> {
        ProcessedArg {
            raw: self.raw,
            pos: 0,
            in_single: false,
            in_double: false,
            escape: false,
        }
    }

    // Проверяет, равен ли аргумент строке после обработки кавычек
    pub fn equals(&self, expected: &str) -> bool {
        let processed: String = self.as_str().collect();
        processed == expected
    }

    pub fn starts_with(&self, expected: &str) -> bool {
        for (left, right) in self.as_str().zip(expected.chars()) {
            if left != right {
                return false;
            }
        }

        true
    }
}

#[derive(Debug, Clone)]
pub struct ProcessedArg<'a> {
    raw: &'a str,
    pos: usize,
    in_single: bool,
    in_double: bool,
    escape: bool,
}

impl<'a> Iterator for ProcessedArg<'a> {
    type Item = char;

    fn next(&mut self) -> Option<Self::Item> {
        while self.pos < self.raw.len() {
            let b = self.raw.as_bytes()[self.pos];

            if self.escape {
                self.escape = false;
                self.pos += 1;

                if self.in_double {
                    // В двойных кавычках экранируем только спецсимволы
                    match b {
                        b'"' | b'\\' | b'$' | b'`' | b'\n' => return Some(b as char),
                        _ => {
                            // Возвращаем оба символа: \ и следующий
                            self.pos -= 1; // Откатываемся, чтобы вернуть \
                            return Some('\\');
                        }
                    }
                } else {
                    // Вне кавычек или в одинарных - возвращаем символ как есть
                    return Some(b as char);
                }
            }

            match b {
                b'\\' if !self.in_single => {
                    self.escape = true;
                    self.pos += 1;
                    continue;
                }
                b'\'' if !self.in_double => {
                    self.in_single = !self.in_single;
                    self.pos += 1;
                    continue;
                }
                b'"' if !self.in_single => {
                    self.in_double = !self.in_double;
                    self.pos += 1;
                    continue;
                }
                _ => {
                    self.pos += 1;
                    return Some(b as char);
                }
            }
        }
        None
    }
}

impl<'a> From<ProcessedArg<'a>> for String {
    fn from(arg: ProcessedArg<'a>) -> String {
        arg.collect()
    }
}

impl<'a> Iterator for ArgParser<'a> {
    type Item = Arg<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        self.skip_whitespace();

        if self.pos >= self.input.len() {
            return None;
        }

        let start = self.pos;
        let bytes = self.input.as_bytes();
        let mut in_single = false;
        let mut in_double = false;
        let mut escape = false;

        while self.pos < bytes.len() {
            let b = bytes[self.pos];

            if escape {
                escape = false;
                self.advance();
                continue;
            }

            if b == b'\\' && !in_single {
                escape = true;
                self.advance();
                continue;
            }

            if b == b'\'' && !in_double {
                in_single = !in_single;
                self.advance();
                continue;
            }

            if b == b'"' && !in_single {
                in_double = !in_double;
                self.advance();
                continue;
            }

            if (b == b' ' || b == b'\t') && !in_single && !in_double {
                break;
            }

            self.advance();
        }

        Some(Arg {
            raw: &self.input[start..self.pos],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_quotes() {
        let input = "echo 'hello    world'";
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("echo"));
        assert!(args[1].equals("hello    world"));
    }

    #[test]
    fn test_double_quotes() {
        let input = r#"echo "hello    world""#;
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("echo"));
        assert!(args[1].equals("hello    world"));
    }

    #[test]
    fn test_mixed_quotes() {
        let input = r#"echo 'single' "double""#;
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("echo"));
        assert!(args[1].equals("single"));
        assert!(args[2].equals("double"));
    }

    #[test]
    fn test_escape_in_double_quotes() {
        let input = r#"echo "Hello \"World\"!""#;
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("echo"));
        assert!(args[1].equals(r#"Hello "World"!"#));
    }

    #[test]
    fn test_escape_in_single_quotes() {
        let input = r#"echo 'Hello \"World\"!'"#;
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("echo"));
        assert!(args[1].equals(r#"Hello \"World\"!"#));
    }

    #[test]
    fn test_adjacent_quotes() {
        let input = r#"echo 'hello''world' "test""ing""#;
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("echo"));
        assert!(args[1].equals("helloworld"));
        assert!(args[2].equals("testing"));
    }

    #[test]
    fn test_nested_quotes() {
        let input = r#"echo 'double "quotes" inside' "single 'quotes' inside""#;
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("echo"));
        assert!(args[1].equals(r#"double "quotes" inside"#));
        assert!(args[2].equals(r#"single 'quotes' inside"#));
    }

    #[test]
    fn test_cat_with_spaces() {
        let input = r#"cat '/tmp/file name' "/tmp/file with spaces""#;
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("cat"));
        assert!(args[1].equals("/tmp/file name"));
        assert!(args[2].equals("/tmp/file with spaces"));
    }

    #[test]
    fn test_empty_quotes() {
        let input = r#"echo hello''world"#;
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("echo"));
        assert!(args[1].equals("helloworld"));
    }

    #[test]
    fn test_complex() {
        let input = r#"echo 'a''b' "c""d" 'e' "f""#;
        let args: Vec<_> = ArgParser::new(input).collect();
        assert!(args[0].equals("echo"));
        assert!(args[1].equals("ab"));
        assert!(args[2].equals("cd"));
        assert!(args[3].equals("e"));
        assert!(args[4].equals("f"));
    }
}
