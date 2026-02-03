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
    for entry in stack {
        writeln!(log, "  {}", entry)?;
        if let Some(line) = get_source_line(&entry.filename, entry.lineno) {
            writeln!(log, "    {}", line.trim())?;
        }
    }
    Ok(())
}
