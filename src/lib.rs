#![cfg_attr(docsrs, feature(doc_cfg))]
#![no_std]
// We don't use a blanket allow; unsafe operations are marked explicitly in each unsafe fn

#[cfg(feature = "std")]
#[macro_use]
extern crate std;

extern crate alloc;

use core::fmt;

mod repr;
mod utf8_str;
mod cstr;
mod macros;
mod traits;
#[cfg(feature = "std")]
mod path_buf;
#[cfg(feature = "std")]
pub use path_buf::SmallPathBuf as PathBuf;

pub use traits::*;

pub use repr::ByteContainer;
pub use cstr::CString;
pub use utf8_str::SmallString;

/// A possible error value if allocating or resizing a [`CompactString`] failed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReserveError(());

impl fmt::Display for ReserveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Cannot allocate memory to hold string")
    }
}

impl core::error::Error for ReserveError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NullByteError(());

impl fmt::Display for NullByteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Byte array cannot contain a null byte in the middle of it")
    }
}
impl core::error::Error for NullByteError {}

#[derive(Debug, Clone, Copy)]

pub enum CStringError {
    Reserve(ReserveError),
    NullByteError(NullByteError)
}

impl From<ReserveError> for CStringError {
    fn from(value: ReserveError) -> Self {
        Self::Reserve(value)
    }
}

impl From<NullByteError> for CStringError {
    fn from(value: NullByteError) -> Self {
        Self::NullByteError(value)
    }
}

impl fmt::Display for CStringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reserve(err) => err.fmt(f),
            Self::NullByteError(err) => err.fmt(f),
        }
    }
}

impl core::error::Error for CStringError {}

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ToSmallStringError {
    /// Cannot allocate memory to hold CompactString
    Reserve(ReserveError),
    /// [`Display::fmt()`][core::fmt::Display::fmt] returned an error
    Fmt(fmt::Error),
}

impl fmt::Display for ToSmallStringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ToSmallStringError::Reserve(err) => err.fmt(f),
            ToSmallStringError::Fmt(err) => err.fmt(f),
        }
    }
}

impl From<ReserveError> for ToSmallStringError {
    #[inline]
    fn from(value: ReserveError) -> Self {
        Self::Reserve(value)
    }
}

impl From<fmt::Error> for ToSmallStringError {
    #[inline]
    fn from(value: fmt::Error) -> Self {
        Self::Fmt(value)
    }
}

impl core::error::Error for ToSmallStringError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            ToSmallStringError::Reserve(err) => Some(err),
            ToSmallStringError::Fmt(err) => Some(err),
        }
    }
}