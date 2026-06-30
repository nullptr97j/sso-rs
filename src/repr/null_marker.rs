use crate::repr::{MAX_SIZE, Storage, marker::ByteMarker};

#[derive(Clone, Copy, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct NullMarker(u8);

const LENGTH_MASK: u8 = 0b11111;
impl ByteMarker for NullMarker {
    const EMPTY_STR: &[u8] = c"".to_bytes_with_nul();
    const TRUE_STR: &[u8] = c"true".to_bytes_with_nul();
    const FALSE_STR: &[u8] = c"false".to_bytes_with_nul();

    const HEAP_BUF_MASK: u8 = 0x20;
    const STATIC_BUF_MASK: u8 = 0x60;
    const LEN_MASK: u8 = 0;
    const LEN_OFFSET: u8 = 1;

    #[inline(always)]
    fn inline_len(self) -> usize {
        let len = (self.0 & LENGTH_MASK) as u8;
        if let Some(len) = len.checked_sub(1) {
            len as usize
        }
        else {
            MAX_SIZE
        }
    }

    #[inline(always)]
    fn storage(self) -> Storage {
        match self.0 {
            Self::HEAP_BUF_MASK => Storage::Heap,
            Self::STATIC_BUF_MASK => Storage::Static,

            _ => Storage::Inline
        }
    }
}