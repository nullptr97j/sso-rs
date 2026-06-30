use core::marker::PhantomData;

use crate::repr::{MAX_SIZE, marker::ByteMarker};

pub(super) const DISCRIMINANT_SIZE: usize = MAX_SIZE - core::mem::size_of::<&'static [u8]>();

/// A buffer stored on the stack whose size is equal to the stack size of `String`
/// The last byte is set to 0.
#[derive(Copy, Clone)]
#[repr(C)]
pub(crate) struct StaticBuf<Marker: ByteMarker> {
    ptr: core::ptr::NonNull<u8>,
    len: usize,
    #[allow(unused)]
    discriminant: [u8; DISCRIMINANT_SIZE],
    phantom: PhantomData<Marker>
}

impl<Marker: ByteMarker> StaticBuf<Marker> {
    #[inline]
    pub(crate) const fn new(text: &'static [u8]) -> Self {
        let mut discriminant = [0; DISCRIMINANT_SIZE];
        discriminant[DISCRIMINANT_SIZE - 1] = Marker::STATIC_BUF_MASK;

        Self {
            // SAFETY: `&'static str` must have a non-null, properly aligned
            // address
            ptr: unsafe { core::ptr::NonNull::new_unchecked(text.as_ptr() as *mut _) },
            len: text.len(),
            discriminant,
            phantom: PhantomData
        }
    }

    pub(super) fn get_bytes(&self) -> &'static [u8] {
        // SAFETY: `StaticStr` invariants requires it to be a valid str
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    /// # Safety
    /// * `len` bytes in the buffer must be valid UTF-8 and
    /// * `len` must be <= `self.get_text().len()`
    pub(super) unsafe fn set_len(&mut self, len: usize) {
        *self = Self::new(&self.get_bytes()[..len]);
    }
}