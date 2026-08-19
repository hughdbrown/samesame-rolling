//! Tests for file reading, normalization, and hashing.

use samesame::error::{Result, SameError};
use samesame::file::{hash_line, read_file_if_text, read_lines};
use std::io::Write;
use std::path::Path;
use tempfile::NamedTempFile;

/// Reads a file that is expected to be non-empty text.
fn read_text(path: &Path) -> Result<samesame::types::FileDescription> {
    Ok(read_file_if_text(path)?.expect("expected a non-empty text file"))
}

#[test]
fn test_hash_line_consistency() {
    let line = "fn main() {";
    let hash1 = hash_line(line);
    let hash2 = hash_line(line);
    assert_eq!(hash1, hash2);
}

#[test]
fn test_hash_line_different() {
    let hash1 = hash_line("fn main() {");
    let hash2 = hash_line("fn main() {}");
    assert_ne!(hash1, hash2);
}

#[test]
fn test_hash_line_empty() {
    // Pinned to xxh3-64's value for empty input. Blank lines are hashed like
    // any other line, so this value participates in matching; a change here
    // means the line hash function was swapped.
    assert_eq!(hash_line(""), 0x2D06_8005_38D3_94C2);
    assert_ne!(hash_line(""), hash_line(" "));
}

#[test]
fn test_hash_line_whitespace_matters() {
    let hash1 = hash_line("hello");
    let hash2 = hash_line(" hello");
    let hash3 = hash_line("hello ");
    // Lines are trimmed before hashing when a file is read,
    // but hash_line itself doesn't normalize
    assert_ne!(hash1, hash2);
    assert_ne!(hash1, hash3);
}

#[test]
fn test_read_trims_lines_for_hashing() -> Result<()> {
    let mut temp = NamedTempFile::new().unwrap();
    writeln!(temp, "  line one  ").unwrap();
    writeln!(temp, "line two").unwrap();
    writeln!(temp, "   line three   ").unwrap();

    let desc = read_text(temp.path())?;

    assert_eq!(desc.hashes.len(), 3);

    // Hashes are computed from trimmed lines.
    assert_eq!(desc.hashes[0], hash_line("line one"));

    // Original line content is recoverable via read_lines (preserves indentation).
    let lines = read_lines(temp.path())?;
    assert_eq!(lines, vec!["  line one  ", "line two", "   line three   "]);

    Ok(())
}

#[test]
fn test_read_single_line_without_trailing_newline() -> Result<()> {
    let mut temp = NamedTempFile::new().unwrap();
    write!(temp, "single line no newline").unwrap();

    let desc = read_text(temp.path())?;
    assert_eq!(desc.hashes.len(), 1);
    assert_eq!(read_lines(temp.path())?, vec!["single line no newline"]);

    Ok(())
}

#[test]
fn test_read_preserves_filename() -> Result<()> {
    let mut temp = NamedTempFile::new().unwrap();
    writeln!(temp, "content").unwrap();

    let desc = read_text(temp.path())?;
    assert_eq!(desc.filename, temp.path());

    Ok(())
}

#[test]
fn test_read_hashes_match_for_same_content() -> Result<()> {
    let mut temp1 = NamedTempFile::new().unwrap();
    let mut temp2 = NamedTempFile::new().unwrap();

    writeln!(temp1, "same content").unwrap();
    writeln!(temp2, "same content").unwrap();

    assert_eq!(
        read_text(temp1.path())?.hashes,
        read_text(temp2.path())?.hashes
    );

    Ok(())
}

#[test]
fn test_read_file_if_text_normal() -> Result<()> {
    let mut temp = NamedTempFile::new().unwrap();
    writeln!(temp, "some text").unwrap();

    let result = read_file_if_text(temp.path())?;
    assert!(result.is_some());
    assert_eq!(result.unwrap().hashes.len(), 1);

    Ok(())
}

#[test]
fn test_read_file_if_text_binary_returns_none() -> Result<()> {
    let mut temp = NamedTempFile::new().unwrap();
    temp.write_all(&[0x00, 0x01, 0x02]).unwrap();

    assert!(read_file_if_text(temp.path())?.is_none());

    Ok(())
}

#[test]
fn test_read_file_if_text_null_in_middle_returns_none() -> Result<()> {
    let mut temp = NamedTempFile::new().unwrap();
    temp.write_all(b"text\x00more text").unwrap();

    assert!(read_file_if_text(temp.path())?.is_none());

    Ok(())
}

#[test]
fn test_read_file_if_text_null_past_check_window_is_text() -> Result<()> {
    // Only the first 8KB is scanned, so a null byte after that is not detected.
    let mut temp = NamedTempFile::new().unwrap();
    temp.write_all(&b"a\n".repeat(8192)).unwrap();
    temp.write_all(b"\x00\n").unwrap();

    assert!(read_file_if_text(temp.path())?.is_some());

    Ok(())
}

#[test]
fn test_read_file_if_text_empty_returns_none() -> Result<()> {
    let temp = NamedTempFile::new().unwrap();
    // Empty file

    assert!(read_file_if_text(temp.path())?.is_none());

    Ok(())
}

#[test]
fn test_read_file_if_text_nonexistent_reports_path() {
    let missing = Path::new("/nonexistent/path/file.rs");
    let result = read_file_if_text(missing);

    match result {
        Err(SameError::FileRead { path, .. }) => assert_eq!(path, missing),
        other => panic!("expected FileRead error, got {other:?}"),
    }
}

#[test]
fn test_read_lines_nonexistent_reports_path() {
    let missing = Path::new("/nonexistent/path/file.rs");

    match read_lines(missing) {
        Err(SameError::FileRead { path, .. }) => assert_eq!(path, missing),
        other => panic!("expected FileRead error, got {other:?}"),
    }
}

#[test]
fn test_read_with_tabs() -> Result<()> {
    let mut temp = NamedTempFile::new().unwrap();
    writeln!(temp, "\t\tindented with tabs\t\t").unwrap();

    let desc = read_text(temp.path())?;
    // Hash is computed from the trimmed line.
    assert_eq!(desc.hashes[0], hash_line("indented with tabs"));
    // Lines fetched via read_lines preserve original tabs.
    assert_eq!(read_lines(temp.path())?[0], "\t\tindented with tabs\t\t");

    Ok(())
}

#[test]
fn test_read_blank_lines() -> Result<()> {
    let mut temp = NamedTempFile::new().unwrap();
    writeln!(temp, "line 1").unwrap();
    writeln!(temp).unwrap();
    writeln!(temp, "line 3").unwrap();

    let desc = read_text(temp.path())?;
    assert_eq!(desc.hashes.len(), 3);
    assert_eq!(read_lines(temp.path())?, vec!["line 1", "", "line 3"]);

    Ok(())
}

#[test]
fn test_read_unicode() -> Result<()> {
    let mut temp = NamedTempFile::new().unwrap();
    writeln!(temp, "Hello 世界 🌍").unwrap();

    let desc = read_text(temp.path())?;
    assert_eq!(desc.hashes.len(), 1);
    assert_eq!(read_lines(temp.path())?[0], "Hello 世界 🌍");

    Ok(())
}
