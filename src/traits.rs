use alloc::string::String;
use castaway::{LifetimeFree, match_type};
use core::fmt::{self, Write};
use core::num;

use super::repr::*;
use crate::{SmallString, ToSmallStringError};

/// A trait for converting a value to a `CompactString`.
///
/// This trait is automatically implemented for any type which implements the
/// [`fmt::Display`] trait. As such, [`ToCompactString`] shouldn't be implemented directly:
/// [`fmt::Display`] should be implemented instead, and you get the [`ToCompactString`]
/// implementation for free.
pub trait ToSmallString {
    #[inline]
    #[track_caller]
    fn to_small_string(&self) -> SmallString {
        self.try_to_small_string().unwrap()
    }

    /// Fallible version of [`ToCompactString::to_compact_string()`]
    ///
    /// This method won't panic if the system is out-of-memory, but return a
    /// [`ReserveError`][crate::ReserveError].
    /// Otherwise it behaves the same as [`ToCompactString::to_compact_string()`].
    fn try_to_small_string(&self) -> Result<SmallString, ToSmallStringError>;
}

/// # Safety
///
/// * [`CompactString`] does not contain any lifetime
/// * [`CompactString`] is 'static
/// * [`CompactString`] is a container to `u8`, which is `LifetimeFree`.
unsafe impl LifetimeFree for SmallString {}
unsafe impl<M: ByteMarker> LifetimeFree for Repr<M> {}

/// # Panics
///
/// In this implementation, the `to_compact_string` method panics if the `Display` implementation
/// returns an error. This indicates an incorrect `Display` implementation since
/// `std::fmt::Write for CompactString` never returns an error itself.
///
/// # Note
///
/// We use the [`castaway`] crate to provide zero-cost specialization for several types, those are:
/// * `u8`, `u16`, `u32`, `u64`, `u128`, `usize`
/// * `i8`, `i16`, `i32`, `i64`, `i128`, `isize`
/// * `NonZeroU*`, `NonZeroI*`
/// * `bool`
/// * `char`
/// * `String`, `CompactString`
/// * `f32`, `f64`
///     * For floats we use [`ryu`] crate which sometimes provides different formatting than [`std`]
impl<T: fmt::Display> ToSmallString for T {
    #[inline]
    fn try_to_small_string(&self) -> Result<SmallString, ToSmallStringError> {
        let sso = match_type!(self, {
            &u8 as s => s.into_sso()?,
            &i8 as s => s.into_sso()?,
            &u16 as s => s.into_sso()?,
            &i16 as s => s.into_sso()?,
            &u32 as s => s.into_sso()?,
            &i32 as s => s.into_sso()?,
            &u64 as s => s.into_sso()?,
            &i64 as s => s.into_sso()?,
            &usize as s => s.into_sso()?,
            &isize as s => s.into_sso()?,
            &f32 as s => s.into_sso()?,
            &f64 as s => s.into_sso()?,
            &bool as s => s.into_sso()?,
            &char as s => s.into_sso()?,
            &String as s => Sso::new(s.as_bytes())?,
            &SmallString as s => Sso::new(s.as_bytes())?,
            &num::NonZeroU8 as s => s.into_sso()?,
            &num::NonZeroI8 as s => s.into_sso()?,
            &num::NonZeroU16 as s => s.into_sso()?,
            &num::NonZeroI16 as s => s.into_sso()?,
            &num::NonZeroU32 as s => s.into_sso()?,
            &num::NonZeroI32 as s => s.into_sso()?,
            &num::NonZeroU64 as s => s.into_sso()?,
            &num::NonZeroI64 as s => s.into_sso()?,
            &num::NonZeroUsize as s => s.into_sso()?,
            &num::NonZeroIsize as s => s.into_sso()?,
            s => {
                let mut c = SmallString::EMPTY;
                write!(c, "{}", s)?;
                return Ok(c);
            }
        });

        Ok(SmallString(sso))
    }
}

pub trait SmallStringExt {
    fn concat_small(self) -> SmallString;

    fn join_small<S: AsRef<str>>(self, separator: S) -> SmallString;
}

impl<I, C> SmallStringExt for C
where
    I: AsRef<str>,
    C: IntoIterator<Item = I>,
{
    fn concat_small(self) -> SmallString {
        self.into_iter()
            .fold(SmallString::EMPTY, |mut s, item| {
                s.push_str(item.as_ref());
                s
            })
    }

    fn join_small<S: AsRef<str>>(self, separator: S) -> SmallString {
        let mut compact_string = SmallString::EMPTY;

        let mut iter = self.into_iter().peekable();
        let sep = separator.as_ref();

        while let Some(item) = iter.next() {
            compact_string.push_str(item.as_ref());
            if iter.peek().is_some() {
                compact_string.push_str(sep);
            }
        }

        compact_string
    }
}