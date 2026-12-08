// Copyright (c) Meta Platforms, Inc. and affiliates.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::sync::OnceLock;

use glob_match::glob_match;

use crate::stack::CallStackEntry;

// A suppression pattern: both filename and function must match.
struct Suppression {
    filename_pattern: String,
    function_pattern: String,
}

static SUPPRESSIONS: OnceLock<Vec<Suppression>> = OnceLock::new();

// Match a function name pattern. The pattern is anchored at both ends,
// meaning it must match the entire function name (unless wildcards are used).
fn match_function(pattern: &str, codename: &str) -> bool {
    glob_match(pattern, codename)
}

// Match a filename pattern. The pattern is anchored at directory separators,
// meaning it can match a partial path suffix.
// Examples:
//   - "test.py" matches "/path/to/test.py" but not "/path/to/mytest.py"
//   - "tests/test.py" matches "/path/to/tests/test.py"
fn match_filename(pattern: &str, filename: &str) -> bool {
    // Try matching the entire filename
    if glob_match(pattern, filename) {
        return true;
    }
    // Try matching after each directory separator
    for (i, c) in filename.char_indices() {
        if c == '/' {
            let suffix = &filename[i + 1..];
            if glob_match(pattern, suffix) {
                return true;
            }
        }
    }
    false
}

// Load suppressions from a file. Each non-empty line that doesn't start with
// '#' is treated as a suppression pattern.
//
// Format:
// ```text
// # This is a comment
// race_top:filename_pattern:function_pattern
// ```
//
// Both patterns must match for the suppression to apply.
// Patterns support '*' as a wildcard matching any sequence of characters.
// Filename patterns are anchored at directory separators (can match partial paths).
// Function patterns are anchored at both ends (must match the entire name).
// Returns an error when something fails to parse or if suppressions were already loaded.
pub fn load_suppressions(path: &str) -> std::io::Result<usize> {
    if SUPPRESSIONS.get().is_some() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "suppressions already loaded",
        ));
    }

    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut suppressions = Vec::new();

    for (lineno, line) in reader.lines().enumerate() {
        let line = line?;
        let line = line.trim();

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if let Some(rest) = line.strip_prefix("race_top:") {
            if let Some(colon_pos) = rest.rfind(':') {
                let filename_pattern = &rest[..colon_pos];
                let function_pattern = &rest[colon_pos + 1..];
                if !filename_pattern.is_empty() && !function_pattern.is_empty() {
                    suppressions.push(Suppression {
                        filename_pattern: filename_pattern.to_string(),
                        function_pattern: function_pattern.to_string(),
                    });
                    continue;
                }
            }
        }
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "{}:{}: invalid suppression format (expected race_top:filename:function): {}",
                path,
                lineno + 1,
                line
            ),
        ));
    }

    let count = suppressions.len();
    // Check that we didn't race with another call. TODO: this could use
    // get_or_try_init once that's in a released Rust version.
    SUPPRESSIONS.set(suppressions).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "suppressions already loaded",
        )
    })?;
    Ok(count)
}

// Helper function that checks if a stack should be suppressed given a list of suppressions.
fn check_stack_suppressed(suppressions: &[Suppression], stack: &[CallStackEntry]) -> bool {
    if suppressions.is_empty() {
        return false;
    }

    let Some(top) = stack.first() else {
        return false;
    };

    for suppression in suppressions.iter() {
        if match_filename(&suppression.filename_pattern, &top.filename)
            && match_function(&suppression.function_pattern, &top.codename)
        {
            return true;
        }
    }
    false
}

// Check if a stack trace should be suppressed. Returns true if the topmost
// frame matches any suppression pattern.
pub fn is_stack_suppressed(stack: &[CallStackEntry]) -> bool {
    match SUPPRESSIONS.get() {
        Some(suppressions) => check_stack_suppressed(suppressions, stack),
        None => false,
    }
}

// Check if a race should be suppressed based on current and previous stacks.
pub fn is_race_suppressed(cur_stack: &[CallStackEntry], prev_stack: &[CallStackEntry]) -> bool {
    match SUPPRESSIONS.get() {
        Some(suppressions) => {
            check_stack_suppressed(suppressions, cur_stack)
                || check_stack_suppressed(suppressions, prev_stack)
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cse(filename: &str, codename: &str) -> CallStackEntry {
        CallStackEntry {
            filename: filename.to_string(),
            codename: codename.to_string(),
            lineno: 1,
        }
    }

    fn suppression(filename: &str, function: &str) -> Suppression {
        Suppression {
            filename_pattern: filename.to_string(),
            function_pattern: function.to_string(),
        }
    }

    // Tests for match_function
    #[test]
    fn test_function_exact() {
        assert!(match_function("do_something", "do_something"));
        assert!(!match_function("do_something", "do_something_else"));
        assert!(!match_function("do_something", "please_do_something"));
    }

    #[test]
    fn test_function_wildcard() {
        assert!(match_function("do_*", "do_something"));
        assert!(match_function("do_*", "do_anything"));
        assert!(!match_function("do_*", "dont_do"));

        assert!(match_function("*_helper", "internal_helper"));
        assert!(match_function("*_helper", "_helper"));
        assert!(!match_function("*_helper", "helper_function"));
    }

    // Tests for match_filename
    #[test]
    fn test_filename_exact() {
        assert!(match_filename("test.py", "test.py"));
        assert!(match_filename("test.py", "/path/to/test.py"));
        assert!(!match_filename("test.py", "/path/to/mytest.py"));
        assert!(!match_filename("test.py", "test.py.c"));
    }

    #[test]
    fn test_filename_partial_path() {
        assert!(match_filename("tests/test.py", "/path/to/tests/test.py"));
        assert!(match_filename("to/tests/test.py", "/path/to/tests/test.py"));
        assert!(!match_filename("other/test.py", "/path/to/tests/test.py"));
    }

    #[test]
    fn test_filename_wildcard() {
        assert!(match_filename("test_*.py", "/path/to/test_foo.py"));
        assert!(match_filename("*.py", "/path/to/anything.py"));
        assert!(!match_filename("test_*.py", "/path/to/test.py"));
        assert!(!match_filename("test_*.py", "/path/to/test_foo.py.c"));
    }

    // Tests for check_stack_suppressed
    #[test]
    fn test_no_suppressions() {
        let suppressions: Vec<Suppression> = vec![];
        let stack = vec![cse("test.py", "do_something")];
        assert!(!check_stack_suppressed(&suppressions, &stack));
    }

    #[test]
    fn test_both_patterns_must_match() {
        let suppressions = vec![suppression("test.py", "do_something")];

        // Both match
        let stack = vec![cse("/path/to/test.py", "do_something")];
        assert!(check_stack_suppressed(&suppressions, &stack));

        // Only filename matches
        let stack2 = vec![cse("/path/to/test.py", "other_function")];
        assert!(!check_stack_suppressed(&suppressions, &stack2));

        // Only function matches
        let stack3 = vec![cse("/path/to/other.py", "do_something")];
        assert!(!check_stack_suppressed(&suppressions, &stack3));

        // Neither matches
        let stack4 = vec![cse("/path/to/other.py", "other_function")];
        assert!(!check_stack_suppressed(&suppressions, &stack4));
    }

    #[test]
    fn test_wildcard_patterns() {
        let suppressions = vec![suppression("*", "_*")];

        // Matches any file with private function
        let stack = vec![cse("/any/path.py", "_private")];
        assert!(check_stack_suppressed(&suppressions, &stack));

        // Public function doesn't match
        let stack2 = vec![cse("/any/path.py", "public")];
        assert!(!check_stack_suppressed(&suppressions, &stack2));
    }

    #[test]
    fn test_any_function_in_file() {
        let suppressions = vec![suppression("test.py", "*")];

        let stack = vec![cse("/path/to/test.py", "any_function")];
        assert!(check_stack_suppressed(&suppressions, &stack));

        let stack2 = vec![cse("/path/to/other.py", "any_function")];
        assert!(!check_stack_suppressed(&suppressions, &stack2));
    }

    #[test]
    fn test_only_matches_topmost_frame() {
        let suppressions = vec![suppression("*", "inner")];

        // "inner" is topmost, should match
        let stack = vec![cse("test.py", "inner"), cse("test.py", "outer")];
        assert!(check_stack_suppressed(&suppressions, &stack));

        // "inner" is not topmost, should not match
        let stack2 = vec![cse("test.py", "outer"), cse("test.py", "inner")];
        assert!(!check_stack_suppressed(&suppressions, &stack2));
    }

    #[test]
    fn test_load_and_check_suppressions() {
        // Load suppressions (this will only succeed once).
        let fixture = crate::test_fixture("suppressions_test.txt");
        let result = load_suppressions(&fixture);
        assert_eq!(result.unwrap(), 2);

        // Second load should fail with AlreadyExists
        let result2 = load_suppressions(&fixture);
        assert!(result2.is_err());
        assert_eq!(
            result2.unwrap_err().kind(),
            std::io::ErrorKind::AlreadyExists
        );

        let suppressed_stack = vec![cse("/path/to/test.py", "suppressed_func")];
        assert!(is_stack_suppressed(&suppressed_stack));
        let not_suppressed_stack = vec![cse("/path/to/test.py", "other_func")];
        assert!(!is_stack_suppressed(&not_suppressed_stack));
        let wildcard_suppressed = vec![cse("/any/path/other.py", "any_function")];
        assert!(is_stack_suppressed(&wildcard_suppressed));

        let stack1 = vec![cse("/path/to/test.py", "suppressed_func")];
        let stack2 = vec![cse("/path/to/unrelated.py", "unrelated_func")];
        assert!(is_race_suppressed(&stack1, &stack2));
        assert!(is_race_suppressed(&stack2, &stack1));
        assert!(!is_race_suppressed(&stack2, &stack2));
    }
}
