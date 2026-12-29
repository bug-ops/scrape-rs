//! Error conversion utilities for Node.js bindings.
//!
//! Maps scrape_core errors to napi errors.

use napi::{
    Env, Error, Status,
    bindgen_prelude::{JavaScriptClassExt, Result, This},
};
use scrape_core::{ParseError, QueryError};

/// Convert query errors to napi errors.
pub trait IntoNapiError {
    /// Convert self into a napi error.
    fn into_napi_error(self) -> Error;
}

impl IntoNapiError for QueryError {
    fn into_napi_error(self) -> Error {
        Error::new(Status::InvalidArg, self.to_string())
    }
}

/// Convert parse errors to napi errors.
impl IntoNapiError for ParseError {
    fn into_napi_error(self) -> Error {
        Error::new(Status::InvalidArg, self.to_string())
    }
}

/// Streaming errors keep their causes in the message, because the core message alone does not
/// say which selector or name was rejected.
impl IntoNapiError for scrape_core::Error {
    fn into_napi_error(self) -> Error {
        let status = match self {
            Self::Streaming(_) => Status::InvalidArg,
            _ => Status::GenericFailure,
        };
        let causes =
            std::iter::successors(Some(&self as &dyn std::error::Error), |error| error.source());
        Error::new(status, causes.map(ToString::to_string).collect::<Vec<_>>().join(": "))
    }
}

/// Convert I/O errors to napi errors.
impl IntoNapiError for std::io::Error {
    fn into_napi_error(self) -> Error {
        Error::new(Status::GenericFailure, format!("I/O error: {self}"))
    }
}

/// Refuses a call of a class constructor without `new`, which would otherwise return `this`.
pub fn require_new<T: JavaScriptClassExt>(env: Env, this: &This<'_>, class: &str) -> Result<()> {
    if T::instance_of(&env, &this.object)? {
        return Ok(());
    }
    let message = format!("Class constructor {class} cannot be invoked without 'new'");
    env.throw_type_error(&message, None)?;
    Err(Error::from_status(Status::PendingException))
}
