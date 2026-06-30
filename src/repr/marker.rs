use crate::repr::Storage;

const USIZE_SIZE: usize = core::mem::size_of::<usize>();

pub trait ByteMarker : Clone + Copy {
    const TRUE_STR: &[u8];
    const FALSE_STR: &[u8];

    const EMPTY_STR: &[u8];

    const LEN_MASK: u8;
    const STATIC_BUF_MASK: u8;
    const HEAP_BUF_MASK: u8;
    const LEN_OFFSET: u8;

    const HEAP_MARKER: usize = {
        let mut bytes = [0; USIZE_SIZE];
        bytes[USIZE_SIZE - 1] = Self::HEAP_BUF_MASK as u8;
        usize::from_ne_bytes(bytes)
    };

    fn inline_len(self) -> usize;
    fn storage(self) -> Storage;
}