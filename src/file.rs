//! File reading, normalization, and hashing.

use std::path::Path;

use crate::error::{Result, SameError};
use crate::types::FileDescription;

/// Number of leading bytes scanned for null bytes when detecting binaries (8KB).
const BINARY_CHECK_SIZE: usize = 8192;

/// Hash a normalized line using xxh3 (non-cryptographic, very fast).
/// Returns a 64-bit hash.
pub fn hash_line(line: &str) -> u64 {
    xxhash_rust::xxh3::xxh3_64(line.as_bytes())
}

/// Read a file, skipping if it's binary or empty.
///
/// Returns None for binary files or empty files.
/// Reads the file only once, checking for binary content in-memory.
pub fn read_file_if_text(path: &Path) -> Result<Option<FileDescription>> {
    let content = std::fs::read(path).map_err(|e| SameError::FileRead {
        path: path.to_path_buf(),
        source: e,
    })?;

    // Check for binary content (null bytes in first 8KB)
    let check_len = content.len().min(BINARY_CHECK_SIZE);
    if content[..check_len].contains(&0) {
        return Ok(None);
    }

    let text = String::from_utf8_lossy(&content);
    let hashes: Vec<u64> = text.lines().map(|line| hash_line(line.trim())).collect();

    if hashes.is_empty() {
        return Ok(None);
    }

    Ok(Some(FileDescription {
        filename: path.to_path_buf(),
        hashes,
    }))
}

/// Re-read a file and return its lines with original indentation preserved.
///
/// Used at output time for `--verbose` and `--regex` paths, which only
/// need line content for the small subset of files that contain matches.
/// Non-UTF-8 bytes are handled with lossy conversion (same as read_file_if_text).
pub fn read_lines(path: &Path) -> Result<Vec<String>> {
    let content = std::fs::read(path).map_err(|e| SameError::FileRead {
        path: path.to_path_buf(),
        source: e,
    })?;

    let text = String::from_utf8_lossy(&content);
    Ok(text.lines().map(|line| line.to_string()).collect())
}
