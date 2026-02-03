use std::fmt;
use std::io;

use crate::linecache::get_source_line;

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
            self.filename, self.lineno, self.codename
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
        let stack = vec![CallStackEntry {
            filename: "src/testdata/linecache_test.txt".to_string(),
            codename: "test_func".to_string(),
            lineno: 1,
        }];
        let mut buffer: Vec<u8> = Vec::new();
        print_stack(&stack, &mut buffer).unwrap();
        let output = String::from_utf8(buffer).unwrap();
        assert!(output.contains("File 'src/testdata/linecache_test.txt', line 1, in test_func"));
        assert!(output.contains("line one"));
    }
}
