//! Leon's log (SETTINGS-6): warnings and errors to stderr always; with the
//! debug mode on, Leon's own debug lines (how long its work takes) also go
//! to `logs/leon.log` in its data folder, switched as the setting changes.
//! Over `KEEP` bytes at the first line of a run, the file moves to
//! `leon.log.1` and a new one starts: two files at most.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tracing::Level;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::prelude::*;
use tracing_subscriber::{EnvFilter, Registry, reload};

/// Past this size a run starts a new file.
const KEEP: u64 = 10 * 1024 * 1024;

/// Switches the debug log on or off.
pub(crate) type Switch = reload::Handle<Targets, Registry>;

/// What the debug log lets through: Leon's crates at debug when on;
/// nothing when off.
fn targets(on: bool) -> Targets {
    if on {
        Targets::new().with_target("leon", Level::DEBUG)
    } else {
        Targets::new()
    }
}

/// Logs to stderr, and to `file` while the debug mode is on; off at
/// first. `None`: no data folder, stderr only.
pub(crate) fn init(file: Option<PathBuf>) -> Option<Switch> {
    let Some(path) = file else {
        tracing_subscriber::registry().with(stderr()).init();
        return None;
    };
    let (filter, switch) = reload::Layer::new(targets(false));
    let debug = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(LogFile::new(path))
        .with_filter(filter);
    tracing_subscriber::registry()
        .with(debug)
        .with(stderr())
        .init();
    Some(switch)
}

/// Info and up to stderr, or as `RUST_LOG` says.
fn stderr<S>() -> impl tracing_subscriber::Layer<S>
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
{
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_filter(filter)
}

/// Turns the debug log on or off.
pub(crate) fn set(switch: &Switch, on: bool) {
    if let Err(error) = switch.reload(targets(on)) {
        tracing::warn!(%error, "could not switch the debug log");
    }
}

/// Switches the debug log as the setting is, now and each time it changes.
pub(crate) fn follow(
    runtime: &tokio::runtime::Handle,
    core: &leon_core::CoreHandle,
    switch: Switch,
) {
    let mut snapshots = core.subscribe();
    runtime.spawn(async move {
        let mut on = None;
        loop {
            let debug = snapshots.borrow_and_update().settings.debug;
            if on != Some(debug) {
                set(&switch, debug);
                tracing::debug!("debug log on");
                on = Some(debug);
            }
            if snapshots.changed().await.is_err() {
                return;
            }
        }
    });
}

/// The log file, opened at its first line.
#[derive(Clone)]
struct LogFile {
    path: PathBuf,
    file: Arc<Mutex<Option<File>>>,
}

impl LogFile {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            file: Arc::new(Mutex::new(None)),
        }
    }

    /// Opens the file to append, moving a full one aside first.
    fn open(&self) -> std::io::Result<File> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if std::fs::metadata(&self.path).is_ok_and(|m| m.len() > KEEP) {
            std::fs::rename(&self.path, self.path.with_extension("log.1"))?;
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
    }
}

/// One line's writer.
struct Line(LogFile);

impl Write for Line {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let Ok(mut file) = self.0.file.lock() else {
            return Ok(bytes.len());
        };
        if file.is_none() {
            *file = Some(self.0.open()?);
        }
        match file.as_mut() {
            Some(file) => file.write(bytes),
            None => Ok(bytes.len()),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for LogFile {
    type Writer = Line;

    fn make_writer(&'a self) -> Self::Writer {
        Line(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::{KEEP, LogFile};
    use std::io::Write;
    use tracing_subscriber::fmt::MakeWriter;

    /// A line goes to the file; a full file moves aside at the next run's
    /// first line.
    #[test]
    fn the_log_file_keeps_two_files_at_most() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("logs").join("leon.log");
        LogFile::new(path.clone())
            .make_writer()
            .write_all(b"one\n")
            .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\n");
        std::fs::write(&path, vec![b'x'; usize::try_from(KEEP + 1).unwrap()]).unwrap();
        LogFile::new(path.clone())
            .make_writer()
            .write_all(b"two\n")
            .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two\n");
        assert!(path.with_extension("log.1").exists());
    }
}
