//! Parallel batch file processing.

use std::{
    collections::VecDeque,
    io,
    path::{Path, PathBuf},
    sync::mpsc,
};

use rayon::{ThreadPoolBuildError, ThreadPoolBuilder};

/// Result of processing a single file.
pub struct FileResult<T, E> {
    /// The filename that was processed.
    pub filename: String,
    /// What was taken from the file, or why it could not be processed.
    pub result: Result<T, E>,
}

/// Why the run as a whole stopped.
#[derive(Debug, thiserror::Error)]
pub enum BatchError {
    /// The thread pool cannot be built.
    #[error("cannot start the threads of --parallel: {0}")]
    Pool(ThreadPoolBuildError),
    /// A worker ended without handing over its result.
    #[error("a worker stopped without a result")]
    Worker,
    /// The results cannot be written.
    #[error(transparent)]
    Emit(#[from] io::Error),
}

/// Runs `process` over the files on a pool scoped to this call, of `threads` threads if set.
///
/// Each result goes to `emit` on the calling thread, in the order of `files`, as soon as it and
/// all before it are ready. No more than two files per thread are in work or waiting to be
/// emitted, so one slow file does not make the rest pile up.
///
/// # Errors
///
/// Returns an error if the pool cannot be built, or the first error of `emit`, after which no
/// further file is started.
pub fn process_files<T: Send, E: Send>(
    files: &[PathBuf],
    threads: Option<usize>,
    process: impl Fn(&Path) -> Result<T, E> + Sync,
    mut emit: impl FnMut(FileResult<T, E>) -> io::Result<()>,
) -> Result<(), BatchError> {
    let _span = tracing::debug_span!("process_files", files = files.len(), ?threads).entered();
    // Zero threads is rayon's default, one per core.
    let pool = ThreadPoolBuilder::new()
        .num_threads(threads.unwrap_or(0))
        .build()
        .map_err(BatchError::Pool)?;
    let window = 2 * pool.current_num_threads();
    let process = &process;

    pool.in_place_scope_fifo(|scope| {
        let mut unstarted = files.iter();
        let mut pending = VecDeque::new();
        loop {
            for path in unstarted.by_ref().take(window - pending.len()) {
                let (sender, receiver) = mpsc::sync_channel(1);
                scope.spawn_fifo(move |_| {
                    // Fails only when the run was abandoned and nobody waits for the result.
                    if sender.send(process(path)).is_err() {
                        tracing::debug!("discarding a result");
                    }
                });
                pending.push_back((path, receiver));
            }
            let Some((path, receiver)) = pending.pop_front() else { return Ok(()) };
            let result = receiver.recv().map_err(|_| BatchError::Worker)?;
            emit(FileResult { filename: path.display().to_string(), result })?;
        }
    })
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
        thread,
        time::Duration,
    };

    use tempfile::TempDir;

    use super::*;

    fn numbered(count: usize) -> Vec<PathBuf> {
        (0..count).map(|i| PathBuf::from(i.to_string())).collect()
    }

    #[test]
    fn test_results_are_emitted_in_the_order_of_the_files() {
        let mut emitted = Vec::new();

        process_files(
            &numbered(20),
            Some(4),
            |path| {
                let name = path.display().to_string();
                if name.ends_with('0') {
                    thread::sleep(Duration::from_millis(20));
                }
                Ok::<_, io::Error>(name)
            },
            |file| {
                assert_eq!(file.result.unwrap(), file.filename);
                emitted.push(file.filename);
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(emitted, (0..20).map(|i| i.to_string()).collect::<Vec<_>>());
    }

    #[test]
    fn test_a_slow_file_holds_back_at_most_the_window() {
        let started = AtomicUsize::new(0);
        let mut started_at_first_emit = None;

        process_files(
            &numbered(50),
            Some(2),
            |path| {
                started.fetch_add(1, Ordering::SeqCst);
                if path == Path::new("0") {
                    thread::sleep(Duration::from_millis(100));
                }
                Ok::<_, io::Error>(())
            },
            |_| {
                started_at_first_emit.get_or_insert_with(|| started.load(Ordering::SeqCst));
                Ok(())
            },
        )
        .unwrap();

        assert!(started_at_first_emit.unwrap() <= 4, "{started_at_first_emit:?}");
        assert_eq!(started.into_inner(), 50);
    }

    #[test]
    fn test_an_emit_error_stops_the_run() {
        let started = AtomicUsize::new(0);

        let error = process_files(
            &numbered(50),
            Some(2),
            |_| {
                started.fetch_add(1, Ordering::SeqCst);
                Ok::<_, io::Error>(())
            },
            |_| Err(io::ErrorKind::StorageFull.into()),
        )
        .unwrap_err();

        assert!(
            matches!(&error, BatchError::Emit(e) if e.kind() == io::ErrorKind::StorageFull),
            "{error:?}"
        );
        assert!(started.into_inner() <= 4);
    }

    #[test]
    fn test_a_failed_file_does_not_stop_the_others() {
        let dir = TempDir::new().unwrap();
        let readable = dir.path().join("a.html");
        fs::write(&readable, "x").unwrap();
        let files = vec![PathBuf::from("/nonexistent/file.html"), readable];
        let mut results = Vec::new();

        process_files(
            &files,
            None,
            |path| fs::read_to_string(path),
            |file| {
                results.push(file.result.ok());
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(results, [None, Some("x".into())]);
    }
}
