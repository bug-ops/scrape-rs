//! Parallel batch file processing.

use std::{collections::HashMap, fs, path::PathBuf};

use anyhow::Result;
use rayon::{ThreadPoolBuildError, ThreadPoolBuilder, prelude::*};

use crate::extract::{Capture, Extraction, extract, extract_named};

/// Result of processing a single file.
pub struct FileResult<T> {
    /// The filename that was processed.
    pub filename: String,
    /// What was extracted, or why the file could not be processed.
    pub result: Result<T>,
}

/// One result per input file, or why the thread pool could not be built.
pub type FileResults<T> = Result<Vec<FileResult<T>>, ThreadPoolBuildError>;

/// Process multiple files in parallel with a single selector.
///
/// # Errors
///
/// Returns an error if a pool of `threads` threads cannot be built.
pub fn process_files(
    files: &[PathBuf],
    selector: &str,
    attribute: Option<&str>,
    first_only: bool,
    capture: Capture,
    threads: Option<usize>,
) -> FileResults<Vec<Extraction>> {
    process(files, threads, |html| extract(html, selector, attribute, first_only, capture))
}

/// Process multiple files in parallel with named selectors.
///
/// # Errors
///
/// Returns an error if a pool of `threads` threads cannot be built.
pub fn process_files_named(
    files: &[PathBuf],
    selectors: &[(String, String)],
    attribute: Option<&str>,
    first_only: bool,
    capture: Capture,
    threads: Option<usize>,
) -> FileResults<HashMap<String, Vec<Extraction>>> {
    process(files, threads, |html| extract_named(html, selectors, attribute, first_only, capture))
}

/// Runs `job` over the content of every file, on a pool scoped to this call if `threads` is set.
fn process<T: Send>(
    files: &[PathBuf],
    threads: Option<usize>,
    job: impl Fn(&str) -> Result<T> + Sync,
) -> FileResults<T> {
    let _span = tracing::debug_span!("process_files", files = files.len(), ?threads).entered();
    let run = || {
        files
            .par_iter()
            .map(|path| {
                let filename = path.display().to_string();
                let result = fs::read_to_string(path)
                    .map_err(anyhow::Error::from)
                    .and_then(|html| job(&html));
                FileResult { filename, result }
            })
            .collect()
    };

    Ok(match threads {
        Some(n) => ThreadPoolBuilder::new().num_threads(n).build()?.install(run),
        None => run(),
    })
}

#[cfg(test)]
mod tests {
    use std::{fs::File, io::Write};

    use tempfile::TempDir;

    use super::*;

    #[test]
    fn test_process_files() {
        let dir = TempDir::new().unwrap();
        let path_a = dir.path().join("a.html");
        let path_b = dir.path().join("b.html");

        let mut f1 = File::create(&path_a).unwrap();
        writeln!(f1, "<h1>File A</h1>").unwrap();

        let mut f2 = File::create(&path_b).unwrap();
        writeln!(f2, "<h1>File B</h1>").unwrap();

        let files = vec![path_a, path_b];
        let results = process_files(&files, "h1", None, false, Capture::Text, None).unwrap();

        assert_eq!(results.len(), 2);

        for result in results {
            let extractions = result.result.unwrap();
            assert_eq!(extractions.len(), 1);
            assert!(
                extractions[0].text == "File A" || extractions[0].text == "File B",
                "Unexpected text: {}",
                extractions[0].text
            );
        }
    }

    #[test]
    fn test_process_files_with_error() {
        let files = vec![PathBuf::from("/nonexistent/file.html")];
        let results = process_files(&files, "h1", None, false, Capture::Text, None).unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].result.is_err());
    }

    #[test]
    fn test_process_files_named() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.html");

        let mut f = File::create(&file).unwrap();
        writeln!(f, "<h1>Title</h1><a href=\"/\">Link</a>").unwrap();

        let files = vec![file];
        let selectors = vec![("title".into(), "h1".into()), ("link".into(), "a".into())];
        let results =
            process_files_named(&files, &selectors, None, false, Capture::Text, None).unwrap();

        assert_eq!(results.len(), 1);

        let extractions = results[0].result.as_ref().unwrap();
        assert_eq!(extractions["title"][0].text, "Title");
        assert_eq!(extractions["link"][0].text, "Link");
    }

    #[test]
    fn test_process_files_with_threads() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.html");

        let mut f = File::create(&file).unwrap();
        writeln!(f, "<h1>Test</h1>").unwrap();

        let files = vec![file];
        let results = process_files(&files, "h1", None, false, Capture::Text, Some(2)).unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].result.is_ok());
    }
}
