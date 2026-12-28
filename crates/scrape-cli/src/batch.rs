//! Parallel batch file processing.

use std::{fs, path::PathBuf};

use anyhow::Result;
use rayon::{ThreadPoolBuildError, ThreadPoolBuilder, prelude::*};

use crate::extract::{Extractor, Matches};

/// Result of processing a single file.
pub struct FileResult {
    /// The filename that was processed.
    pub filename: String,
    /// What was extracted, or why the file could not be processed.
    pub result: Result<Matches>,
}

/// Extracts from every file, on a pool scoped to this call if `threads` is set.
///
/// The results keep the order of `files`.
///
/// # Errors
///
/// Returns an error if a pool of `threads` threads cannot be built.
pub fn process_files(
    files: &[PathBuf],
    extractor: &Extractor<'_>,
    threads: Option<usize>,
) -> Result<Vec<FileResult>, ThreadPoolBuildError> {
    let _span = tracing::debug_span!("process_files", files = files.len(), ?threads).entered();
    let run = || {
        files
            .par_iter()
            .map(|path| {
                let filename = path.display().to_string();
                let result = fs::read_to_string(path)
                    .map_err(anyhow::Error::from)
                    .and_then(|html| Ok(extractor.extract(&html)?));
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
    use crate::{
        args::NamedSelector,
        extract::{Capture, Extraction, Query},
    };

    fn extractor(query: Query) -> Extractor<'static> {
        Extractor { query, attribute: None, first_only: false, capture: Capture::Text }
    }

    fn h1() -> Extractor<'static> {
        extractor(Query::single("h1").unwrap())
    }

    fn single(result: &Result<Matches>) -> &[Extraction] {
        match result {
            Ok(Matches::Single(extractions)) => extractions,
            other => panic!("expected single matches, got {other:?}"),
        }
    }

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
        let results = process_files(&files, &h1(), None).unwrap();

        assert_eq!(results.len(), 2);

        for result in results {
            let extractions = single(&result.result);
            assert_eq!(extractions.len(), 1);
            assert!(
                matches!(extractions[0].text.as_deref(), Some("File A" | "File B")),
                "Unexpected text: {:?}",
                extractions[0].text
            );
        }
    }

    #[test]
    fn test_process_files_with_error() {
        let files = vec![PathBuf::from("/nonexistent/file.html")];
        let results = process_files(&files, &h1(), None).unwrap();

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
        let selectors = [("title", "h1"), ("link", "a")]
            .map(|(name, selector)| NamedSelector { name: name.into(), selector: selector.into() });
        let named = extractor(Query::named(&selectors).unwrap());
        let results = process_files(&files, &named, None).unwrap();

        assert_eq!(results.len(), 1);

        let Ok(Matches::Named(extractions)) = &results[0].result else {
            panic!("expected named matches")
        };
        assert_eq!(extractions[0].1[0].text.as_deref(), Some("Title"));
        assert_eq!(extractions[1].1[0].text.as_deref(), Some("Link"));
    }

    #[test]
    fn test_process_files_with_threads() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("test.html");

        let mut f = File::create(&file).unwrap();
        writeln!(f, "<h1>Test</h1>").unwrap();

        let files = vec![file];
        let results = process_files(&files, &h1(), Some(2)).unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].result.is_ok());
    }
}
