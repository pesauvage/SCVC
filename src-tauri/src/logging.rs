//! Log file `logs/tinydial.log` in the data folder, rotated by size (SPEC §8).
//!
//! Never log a token, nor any value that could contain one.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use time::OffsetDateTime;
use tracing::warn;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::FormatTime;
use tracing_subscriber::prelude::*;

pub const LOG_DIR: &str = "logs";
pub const LOG_FILE: &str = "tinydial.log";
/// 512 KB per file, 3 files: `tinydial.log`, `tinydial.log.1`, `tinydial.log.2`.
const MAX_BYTES: u64 = 512 * 1024;
const MAX_FILES: usize = 3;

pub fn log_path(data_dir: &Path) -> PathBuf {
    data_dir.join(LOG_DIR).join(LOG_FILE)
}

/// The log of SCVC, the app's name before task F0.
const OLD_LOG_FILE: &str = "scvc.log";

/// In a data folder taken over from SCVC: `scvc.log`, `scvc.log.1`… become
/// `tinydial.log`, `tinydial.log.1`…, so that the rotation keeps them. Best
/// effort, an existing file is never replaced.
pub fn take_over_old_logs(log_dir: &Path) {
    for n in 0..MAX_FILES {
        let suffix = if n == 0 { String::new() } else { format!(".{n}") };
        let new = log_dir.join(format!("{LOG_FILE}{suffix}"));
        if !new.exists() {
            let _ = fs::rename(log_dir.join(format!("{OLD_LOG_FILE}{suffix}")), new);
        }
    }
}

/// Installs the global subscriber: the log file, plus stderr in debug builds.
/// The level is `info`, or what `RUST_LOG` says (`info`, `tinydial=debug,warn`…).
/// If the log file cannot be opened, logs go to stderr only and the error is
/// returned for the caller to report.
pub fn init(data_dir: &Path) -> io::Result<()> {
    let (filter, bad_filter) = filter_from_env();
    let file = fs::create_dir_all(data_dir.join(LOG_DIR))
        .and_then(|()| RotatingFile::open(log_path(data_dir), MAX_BYTES, MAX_FILES));
    let (file_layer, file_error) = match file {
        Ok(file) => (
            Some(
                tracing_subscriber::fmt::layer()
                    .with_writer(Mutex::new(file))
                    .with_ansi(false)
                    .with_timer(LocalTime),
            ),
            None,
        ),
        Err(e) => (None, Some(e)),
    };
    let stderr_layer = (cfg!(debug_assertions) || file_layer.is_none()).then(|| {
        tracing_subscriber::fmt::layer()
            .with_writer(io::stderr)
            .with_timer(LocalTime)
    });
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(file_layer)
        .with(stderr_layer)
        .try_init();

    if let Some(message) = bad_filter {
        warn!("{message}");
    }
    file_error.map_or(Ok(()), Err)
}

/// `info` by default; `RUST_LOG` overrides it when it parses.
fn filter_from_env() -> (Targets, Option<String>) {
    let default = Targets::new().with_default(LevelFilter::INFO);
    match std::env::var("RUST_LOG") {
        Ok(spec) if !spec.trim().is_empty() => match spec.parse::<Targets>() {
            Ok(targets) => (targets, None),
            Err(e) => (default, Some(format!("ignoring RUST_LOG={spec:?}: {e}"))),
        },
        _ => (default, None),
    }
}

/// Local time, falling back to UTC if the offset is unknown (the timestamp
/// always shows its offset).
pub fn local_now() -> OffsetDateTime {
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
}

/// RFC 3339 local timestamp with milliseconds: `2026-11-28T12:03:45.123+01:00`.
struct LocalTime;

impl FormatTime for LocalTime {
    fn format_time(&self, w: &mut Writer<'_>) -> std::fmt::Result {
        let now = local_now();
        let (offset_hours, offset_minutes, _) = now.offset().as_hms();
        let sign = if now.offset().is_negative() { '-' } else { '+' };
        write!(
            w,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}{sign}{:02}:{:02}",
            now.year(),
            u8::from(now.month()),
            now.day(),
            now.hour(),
            now.minute(),
            now.second(),
            now.millisecond(),
            offset_hours.unsigned_abs(),
            offset_minutes.unsigned_abs(),
        )
    }
}

/// Append-only file rotated by size: when a write would push it past
/// `max_bytes`, `path` becomes `path.1`, `path.1` becomes `path.2`, and so on
/// up to `max_files` files; the oldest is dropped. The fmt layer writes each
/// event in a single call, so a line is never split across files.
pub struct RotatingFile {
    path: PathBuf,
    max_bytes: u64,
    max_files: usize,
    file: Option<File>,
    len: u64,
}

impl RotatingFile {
    pub fn open(path: PathBuf, max_bytes: u64, max_files: usize) -> io::Result<Self> {
        debug_assert!(max_files >= 2);
        let file = open_append(&path)?;
        let len = file.metadata()?.len();
        Ok(Self {
            path,
            max_bytes,
            max_files,
            file: Some(file),
            len,
        })
    }

    fn numbered(&self, n: usize) -> PathBuf {
        if n == 0 {
            return self.path.clone();
        }
        let mut name = self.path.clone().into_os_string();
        name.push(format!(".{n}"));
        name.into()
    }

    fn rotate(&mut self) -> io::Result<()> {
        // Close first: Windows cannot rename an open file.
        self.file = None;
        let shifted = (1..self.max_files).rev().try_for_each(|n| {
            match fs::rename(self.numbered(n - 1), self.numbered(n)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        });
        // Reopen even if a rename failed, appending to whatever is left.
        let file = open_append(&self.path)?;
        self.len = file.metadata()?.len();
        self.file = Some(file);
        shifted
    }
}

impl Write for RotatingFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.len > 0 && self.len + buf.len() as u64 > self.max_bytes {
            // On failure, keep the line in the current file rather than lose it;
            // the next write tries again.
            let _ = self.rotate();
        }
        let file = match &mut self.file {
            Some(file) => file,
            empty => empty.insert(open_append(&self.path)?),
        };
        let written = file.write(buf)?;
        self.len += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), Write::flush)
    }
}

fn open_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn line(n: usize) -> String {
        format!("line {n:04} ..........\n") // 21 bytes
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    fn file_names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn old_logs_take_the_new_name_without_replacing_any() {
        let dir = TempDir::new();
        for (name, text) in [("scvc.log", "a"), ("scvc.log.1", "b"), ("scvc.log.2", "c"), ("tinydial.log.1", "new")] {
            fs::write(dir.path().join(name), text).unwrap();
        }
        take_over_old_logs(dir.path());
        assert_eq!(file_names(dir.path()), ["scvc.log.1", "tinydial.log", "tinydial.log.1", "tinydial.log.2"]);
        assert_eq!(read(&dir.path().join("tinydial.log")), "a");
        assert_eq!(read(&dir.path().join("tinydial.log.1")), "new", "never replaced");
        assert_eq!(read(&dir.path().join("tinydial.log.2")), "c");
    }

    #[test]
    fn rotation_keeps_three_files_and_drops_the_oldest() {
        let dir = TempDir::new();
        let path = dir.path().join(LOG_FILE);
        let mut log = RotatingFile::open(path.clone(), 100, 3).unwrap();
        for n in 0..40 {
            log.write_all(line(n).as_bytes()).unwrap();
        }
        drop(log);

        assert_eq!(file_names(dir.path()), ["tinydial.log", "tinydial.log.1", "tinydial.log.2"]);
        let (current, first, second) = (
            read(&path),
            read(&dir.path().join("tinydial.log.1")),
            read(&dir.path().join("tinydial.log.2")),
        );
        for text in [&current, &first, &second] {
            assert!(!text.is_empty() && text.len() <= 100, "{text:?}");
            assert!(text.lines().all(|l| l.len() == 20), "split line in {text:?}");
        }
        // 4 lines (84 bytes) per file: lines 28–39 survive, 0–27 are dropped.
        assert!(second.starts_with("line 0028") && first.starts_with("line 0032"));
        assert!(current.starts_with("line 0036") && current.ends_with(&line(39)));
        assert!(!format!("{current}{first}{second}").contains("line 0000"));
    }

    #[test]
    fn reopening_appends_and_counts_the_existing_size() {
        let dir = TempDir::new();
        let path = dir.path().join(LOG_FILE);
        for n in 0..4 {
            let mut log = RotatingFile::open(path.clone(), 100, 3).unwrap();
            log.write_all(line(n).as_bytes()).unwrap();
        }
        assert_eq!(read(&path).lines().count(), 4);

        let mut log = RotatingFile::open(path.clone(), 100, 3).unwrap();
        log.write_all(line(4).as_bytes()).unwrap();
        assert_eq!(read(&path), line(4));
        assert_eq!(read(&dir.path().join("tinydial.log.1")).lines().count(), 4);
    }

    #[test]
    fn a_line_longer_than_the_limit_is_written_whole() {
        let dir = TempDir::new();
        let path = dir.path().join(LOG_FILE);
        let long = "x".repeat(150);
        let mut log = RotatingFile::open(path.clone(), 100, 3).unwrap();
        log.write_all(long.as_bytes()).unwrap();
        log.write_all(line(0).as_bytes()).unwrap();

        assert_eq!(read(&dir.path().join("tinydial.log.1")), long);
        assert_eq!(read(&path), line(0));
    }

    #[test]
    fn log_path_is_under_logs() {
        let path = log_path(Path::new("data"));
        assert_eq!(path, Path::new("data").join("logs").join("tinydial.log"));
    }
}
