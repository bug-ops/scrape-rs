//! Error conversion utilities for Python bindings.
//!
//! Maps scrape_core errors to Python exceptions.

use pyo3::{
    PyErr,
    exceptions::{PyRuntimeError, PyValueError},
};
use scrape_core::{ParseError, QueryError};

/// Convert query errors to Python exceptions.
pub trait IntoPyErr {
    /// Convert self into a Python exception.
    fn into_py_err(self) -> PyErr;
}

impl IntoPyErr for QueryError {
    fn into_py_err(self) -> PyErr {
        PyValueError::new_err(self.to_string())
    }
}

impl IntoPyErr for ParseError {
    fn into_py_err(self) -> PyErr {
        PyValueError::new_err(self.to_string())
    }
}

/// Streaming errors keep their causes in the message, because the core message alone does not
/// say which selector or name was rejected.
impl IntoPyErr for scrape_core::Error {
    fn into_py_err(self) -> PyErr {
        let message =
            std::iter::successors(Some(&self as &dyn std::error::Error), |error| error.source())
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(": ");
        match self {
            Self::Streaming(_) => PyValueError::new_err(message),
            _ => PyRuntimeError::new_err(message),
        }
    }
}
