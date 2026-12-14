use core::marker::PhantomData;

use crate::repr::MAX_SIZE;
use crate::repr::marker::ByteMarker;

#[cfg(target_pointer_width = "64")]
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub(crate) struct InlineBuf<Marker: ByteMarker>(
    pub(crate) [u8; MAX_SIZE],
    pub(crate) PhantomData<Marker>
);

#[cfg(target_pointer_width = "32")]
#[repr(C, align(4))]
#[derive(Clone, Copy)]
pub(crate) struct InlineBuf<Marker: ByteMarker>(
    pub(crate) [u8; MAX_SIZE],
    pub(crate) PhantomData<Marker>
);

impl<Marker: ByteMarker> InlineBuf<Marker> {
    /// SAFETY:
    /// * The caller must guarantee that the length of `text` is less than [`MAX_SIZE`]
    #[inline]
    pub(crate) unsafe fn new(text: &[u8]) -> Self {
        debug_assert!(text.len() <= MAX_SIZE);

        let len = text.len();
        let mut buffer = Self([0u8; MAX_SIZE], PhantomData);

        // set the length in the last byte
        let len = len as u8;
        buffer.0[MAX_SIZE - 1] = (len + Marker::LEN_OFFSET) | Marker::LEN_MASK;

        // copy the string into our buffer
        // SAFETY:
        // * src (`text`) is valid for `len` bytes because `len` comes from `text`
        // * dst (`buffer`) is valid for `len` bytes because we assert src is less than MAX_SIZE
        // * src and dst don't overlap because we created dst
        //
        unsafe {
            core::ptr::copy_nonoverlapping(text.as_ptr(), buffer.0.as_mut_ptr(), len.into());
        }

        buffer
    }

    #[inline]
    pub(crate) const fn new_const(text: &[u8]) -> Self {
        if text.len() > MAX_SIZE {
            panic!("Provided string has a length greater than our MAX_SIZE");
        }

        let len = text.len();
        let mut buffer = [0u8; MAX_SIZE];

        // set the length (apply LEN_OFFSET like new() and set_len() do)
        buffer[MAX_SIZE - 1] = (len as u8 + Marker::LEN_OFFSET) | Marker::LEN_MASK;

        // Note: for loops aren't allowed in `const fn`, hence the while.
        // Note: Iterating forward results in badly optimized code, because the compiler tries to
        //       unroll the loop.
        let mut i = len;
        while i > 0 {
            buffer[i - 1] = text[i - 1];
            i -= 1;
        }

        InlineBuf(buffer, PhantomData)
    }

    /// Returns an empty [`InlineBuffer`]
    #[inline(always)]
    pub(crate) const fn empty() -> Self {
        Self::new_const(Marker::EMPTY_STR)
    }
    
    #[inline]
    pub(crate) unsafe fn set_len(&mut self, len: usize) {
        debug_assert!(len <= MAX_SIZE);

        // If `length` == MAX_SIZE, then we infer the length to be the capacity of the buffer. We
        // can infer this because the way we encode length doesn't overlap with any valid UTF-8
        // bytes
        if len < MAX_SIZE {
            let len = len as u8;
            self.0[MAX_SIZE - 1] = (len + Marker::LEN_OFFSET) | Marker::LEN_MASK;
        }
    }
}