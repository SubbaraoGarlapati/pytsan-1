// Copyright (c) Meta Platforms, Inc. and affiliates.

use std::fmt;
use std::io;
use std::sync::OnceLock;

use crate::linecache::get_source_line;

static STRIP_PREFIXES: OnceLock<Vec<String>> = OnceLock::new();

pub fn init_strip_prefixes(value: &str) {
    let _ = STRIP_PREFIXES.set(parse_strip_prefixes(value));
}

fn parse_strip_prefixes(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|s| if s.ends_with('/') { s } else { s + "/" })
        .collect()
}

fn strip_prefixes(filename: &str) -> &str {
    if let Some(prefixes) = STRIP_PREFIXES.get() {
        return strip_prefixes_from_list(filename, prefixes);
    }
    filename
}

fn strip_prefixes_from_list<'a>(filename: &'a str, prefixes: &[String]) -> &'a str {
    for prefix in prefixes {
        if let Some(stripped) = filename.strip_prefix(prefix.as_str()) {
            return stripped;
        }
    }
    filename
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct CallStackEntry {
    pub filename: String,
    pub codename: String,
    pub lineno: i32,
}

impl fmt::Display for CallStackEntry {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "File '{}', line {}, in {}",
            strip_prefixes(&self.filename),
            self.lineno,
            self.codename
        )
    }
}

// Print a Python stack trace to the given writer, similar to how Python
// would print it, but without colour and line markers (for now).
pub fn print_stack(stack: &[CallStackEntry], log: &mut impl io::Write) -> io::Result<()> {
    if stack.is_empty() {
        writeln!(log, "  <no traceback was collected>")?;
        return Ok(());
    }
    for entry in stack {
        writeln!(log, "  {}", entry)?;
        if let Some(line) = get_source_line(&entry.filename, entry.lineno) {
            writeln!(log, "    {}", line.trim())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_print_empty_stack() {
        let stack: Vec<CallStackEntry> = vec![];
        let mut buffer: Vec<u8> = Vec::new();
        print_stack(&stack, &mut buffer).unwrap();
        assert_eq!(
            String::from_utf8(buffer).unwrap(),
            "  <no traceback was collected>\n"
        );
    }

    #[test]
    fn test_print_stack_with_entries() {
        let stack = vec![
            CallStackEntry {
                filename: "test.py".to_string(),
                codename: "foo".to_string(),
                lineno: 1,
            },
            CallStackEntry {
                filename: "test.py".to_string(),
                codename: "bar".to_string(),
                lineno: 10,
            },
        ];
        let mut buffer: Vec<u8> = Vec::new();
        print_stack(&stack, &mut buffer).unwrap();
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("File 'test.py', line 1, in foo"));
        assert!(output.contains("File 'test.py', line 10, in bar"));
    }

    #[test]
    fn test_print_stack_with_source_line() {
        let filename = crate::test_fixture("linecache_test.txt");
        let stack = vec![CallStackEntry {
            filename: filename.clone(),
            codename: "test_func".to_string(),
            lineno: 1,
        }];
        let mut buffer: Vec<u8> = Vec::new();
        print_stack(&stack, &mut buffer).unwrap();
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains(&format!("File '{filename}', line 1, in test_func")));
        assert!(output.contains("line one"));
    }

    #[test]
    fn test_strip_prefix_no_match() {
        let prefixes = vec!["/other/path/".to_string()];
        assert_eq!(
            strip_prefixes_from_list("/home/user/test.py", &prefixes),
            "/home/user/test.py"
        );
    }

    #[test]
    fn test_strip_prefix_empty_list() {
        assert_eq!(
            strip_prefixes_from_list("/home/user/test.py", &[]),
            "/home/user/test.py"
        );
    }

    #[test]
    fn test_strip_prefix_with_match() {
        let prefixes = vec!["/home/user/project/".to_string()];
        assert_eq!(
            strip_prefixes_from_list("/home/user/project/src/main.py", &prefixes),
            "src/main.py"
        );
    }

    #[test]
    fn test_strip_prefix_requires_dir_boundary() {
        // A prefix like "/prefix/foo/" should not match "/prefix/foobar/src/main.py".
        let prefixes = vec!["/prefix/foo/".to_string()];
        assert_eq!(
            strip_prefixes_from_list("/prefix/foobar/src/main.py", &prefixes),
            "/prefix/foobar/src/main.py"
        );
    }

    #[test]
    fn test_strip_prefix_first_match_wins() {
        let prefixes = vec!["/home/user/".to_string(), "/home/user/project/".to_string()];
        assert_eq!(
            strip_prefixes_from_list("/home/user/project/src/main.py", &prefixes),
            "project/src/main.py"
        );
    }

    #[test]
    fn test_parse_strip_prefixes_single() {
        assert_eq!(parse_strip_prefixes("/home/user/"), vec!["/home/user/"]);
    }

    #[test]
    fn test_parse_strip_prefixes_adds_trailing_slash() {
        assert_eq!(parse_strip_prefixes("/home/user"), vec!["/home/user/"]);
    }

    #[test]
    fn test_parse_strip_prefixes_multiple() {
        assert_eq!(
            parse_strip_prefixes("/home/user/,/usr/lib/python3.14/"),
            vec!["/home/user/", "/usr/lib/python3.14/"]
        );
    }

    #[test]
    fn test_parse_strip_prefixes_trims_whitespace() {
        assert_eq!(
            parse_strip_prefixes(" /home/user/ , /usr/lib/ "),
            vec!["/home/user/", "/usr/lib/"]
        );
    }

    #[test]
    fn test_parse_strip_prefixes_skips_empty() {
        assert_eq!(
            parse_strip_prefixes("/home/user/,,/usr/lib/"),
            vec!["/home/user/", "/usr/lib/"]
        );
    }

    #[test]
    fn test_parse_strip_prefixes_empty_string() {
        let result: Vec<String> = parse_strip_prefixes("");
        assert!(result.is_empty());
    }
}
