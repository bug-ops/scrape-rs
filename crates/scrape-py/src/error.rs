//! Error conversion utilities for Python bindings.
//!
//! Maps scrape_core errors to Python exceptions.

use pyo3::{PyErr, exceptions::PyValueError};
use scrape_core::{ParseError, QueryError};

/// Convert query errors to Python exceptions.
pub trait IntoPyErr {
    /// Convert self into a Python exception.
    fn into_py_err(self) -> PyErr;
}

impl IntoPyErr for QueryError {
    fn into_py_err(self) -> PyErr {
        match self {
            Self::InvalidSelector { message, .. } => {
                PyValueError::new_err(format!("Invalid CSS selector: {message}"))
            }
            other => PyValueError::new_err(other.to_string()),
        }
    }
}

impl IntoPyErr for ParseError {
    fn into_py_err(self) -> PyErr {
        PyValueError::new_err(self.to_string())
    }
}
