// Copyright (c) Meta Platforms, Inc. and affiliates.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::sync::{LazyLock, Mutex};

// Cache of source file contents for displaying source lines in race reports.
static LINE_CACHE: LazyLock<Mutex<HashMap<String, Vec<String>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// Get a source line from a file, using the cache. Returns None if the file
// cannot be read or the line number is out of bounds. The file is assumed
// to be in UTF-8, source encoding cookie parsing is left out on purpose
// (for now).
pub fn get_source_line(filename: &str, lineno: i32) -> Option<String> {
    if lineno <= 0 {
        return None;
    }
    let mut cache = LINE_CACHE.lock().unwrap();
    if !cache.contains_key(filename) {
        let file = File::open(filename).ok()?;
        let reader = BufReader::new(file);
        let lines: Vec<String> = reader.lines().map(|l| l.unwrap_or_default()).collect();
        cache.insert(filename.to_string(), lines);
    }

    let lines = cache.get(filename)?;
    let idx = (lineno - 1) as usize;
    lines.get(idx).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_file() -> String {
        crate::test_fixture("linecache_test.txt")
    }

    #[test]
    fn test_nonexistent_file() {
        assert!(get_source_line("/nonexistent/file.py", 1).is_none());
    }

    #[test]
    fn test_invalid_line_numbers() {
        assert!(get_source_line(&test_file(), 0).is_none());
        assert!(get_source_line(&test_file(), -1).is_none());
        assert!(get_source_line(&test_file(), -100).is_none());
    }

    #[test]
    fn test_read_lines() {
        assert_eq!(
            get_source_line(&test_file(), 1),
            Some("line one".to_string())
        );
        assert_eq!(
            get_source_line(&test_file(), 2),
            Some("line two".to_string())
        );
        assert_eq!(
            get_source_line(&test_file(), 3),
            Some("line three".to_string())
        );
    }

    #[test]
    fn test_out_of_bounds_line() {
        assert!(get_source_line(&test_file(), 100).is_none());
    }
}
