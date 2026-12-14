use core::fmt;

use crate::repr::marker::ByteMarker;

// how many bytes a `usize` occupies
const USIZE_SIZE: usize = core::mem::size_of::<usize>();

// Maximum capacity we can store inline: 56 bits on 64-bit, full usize on 32-bit
const MAX_CAPACITY: usize = if USIZE_SIZE == 8 {
    (1usize << 56) - 1
} else {
    usize::MAX
};

pub const VALID_MASK: usize = if USIZE_SIZE == 8 {
    // 64-bit: steal high byte, we have padding
    let mut bytes = [255; USIZE_SIZE];
    bytes[USIZE_SIZE - 1] = 0;
    usize::from_ne_bytes(bytes)
} else {
    // 32-bit: use all bits, capacity is precious
    usize::MAX
};

#[cfg(target_pointer_width = "32")]
#[derive(Copy, Clone, PartialEq, Eq)]
#[repr(transparent)]
pub(crate) struct HeapMarker(u8);

#[cfg(target_pointer_width = "64")]
#[derive(Copy, Clone, PartialEq, Eq)]
#[repr(transparent)]
pub(crate) struct HeapMarker;

#[derive(Copy, Clone, PartialEq, Eq)]
#[repr(transparent)]
pub(crate) struct Capacity(usize);

impl fmt::Debug for Capacity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Capacity(0x{:x})", usize::from_le(self.0))
    }
}

impl Capacity {
    #[inline]
    pub(crate) const fn new<Marker: ByteMarker>(capacity: usize) -> (Self, HeapMarker) {
        // Check 56-bit limit on 64-bit
        if capacity > MAX_CAPACITY {
            // This will panic in const context, but that's fine - capacity too large is a bug
            panic!("capacity exceeds maximum representable value");
        }

        #[cfg(target_pointer_width = "32")] {
            (Capacity(capacity.to_le()), HeapMarker(Marker::HEAP_BUF_MASK))
        }

        #[cfg(target_pointer_width = "64")] {
            (Capacity(capacity.to_le() | Marker::HEAP_MARKER), HeapMarker)
        }
    }

    #[inline(always)]
    pub(crate) unsafe fn as_usize(self) -> usize {
        usize::from_le(self.0 & VALID_MASK)
    }
}