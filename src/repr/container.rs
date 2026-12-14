use alloc::ffi::CString;
use alloc::vec::Vec;
use alloc::string::String;

pub trait ByteContainer {
    fn as_bytes(&self) -> &[u8];

    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn capacity(&self) -> usize;

    fn into_bytes(self) -> Vec<u8>;
}

impl ByteContainer for CString {
    #[inline]
    fn as_bytes(&self) -> &[u8] {
        self.as_bytes_with_nul()
    }

    #[inline]
    fn capacity(&self) -> usize {
        self.as_bytes_with_nul().len()
    }

    #[inline]
    fn into_bytes(self) -> Vec<u8> {
        // Return bytes WITH the NUL terminator to match the capacity
        self.into_bytes_with_nul()
    }

    #[inline]
    fn len(&self) -> usize {
        self.capacity()
    }
}

impl ByteContainer for String {
    #[inline]
    fn as_bytes(&self) -> &[u8] {
        self.as_bytes()
    }

    #[inline]
    fn len(&self) -> usize {
        self.len()
    }

    #[inline]
    fn capacity(&self) -> usize {
        self.capacity()
    }

    #[inline]
    fn into_bytes(self) -> Vec<u8> {
        self.into_bytes()
    }
}

impl ByteContainer for Vec<u8> {
    #[inline]
    fn as_bytes(&self) -> &[u8] {
        self
    }

    #[inline]
    fn len(&self) -> usize {
        self.len()
    }

    #[inline]
    fn capacity(&self) -> usize {
        self.capacity()
    }

    #[inline]
    fn into_bytes(self) -> Vec<u8> {
        self
    }
}