use core::hint::unreachable_unchecked;

use crate::{ToSmallStringError, repr::{ByteMarker, Sso}};

/**/

/// Defines how to _efficiently_ create a [`Repr`] from `self`
pub(crate) trait IntoSso<M: ByteMarker>  {
    fn into_sso(self) -> Result<Sso<M>, ToSmallStringError>;
}

impl<M: ByteMarker> IntoSso<M> for f32 {
    #[inline]
    fn into_sso(self) -> Result<Sso<M>, ToSmallStringError> {
        let mut buf = ryu::Buffer::new();
        let s = buf.format(self);
        Ok(Sso::new(s.as_bytes())?)
    }
}

impl<M: ByteMarker> IntoSso<M> for f64 {
    #[inline]
    fn into_sso(self) -> Result<Sso<M>, ToSmallStringError> {
        let mut buf = ryu::Buffer::new();
        let s = buf.format(self);
        Ok(Sso::new(s.as_bytes())?)
    }
}

impl<M: ByteMarker> IntoSso<M> for bool {
    #[inline]
    fn into_sso(self) -> Result<Sso<M>, ToSmallStringError> {
        Ok(
            Sso::new(if self {
                M::TRUE_STR
            } else {
                M::FALSE_STR
            })?
        )
    }
}

impl<M: ByteMarker> IntoSso<M> for char {
    #[inline]
    fn into_sso(self) -> Result<Sso<M>, ToSmallStringError> {
        let mut buf = [0_u8; 4];
        let s = self.encode_utf8(&mut buf);

        // This match is just a hint for the compiler.
        match s.len() {
            1..=4 => (),
            // SAFETY: a UTF-8 character is 1 to 4 bytes.
            _ => unsafe { unreachable_unchecked() },
        }

        Ok(Sso::new(s.as_bytes())?)
    }
}