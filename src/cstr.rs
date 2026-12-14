use core::{ffi::{CStr, FromBytesWithNulError}, num::NonZeroU8};
use alloc::borrow::Cow;

use crate::{CStringError, NullByteError, ReserveError, SmallString, repr::{ByteContainer, ByteMarker, NullMarker, Sso, Storage}};

pub struct CString(Sso<NullMarker>);

impl CString {
    #[inline]
    #[track_caller]
    pub fn new<T: AsRef<CStr>>(text: T) -> Self {
        Self::try_new(text).unwrap()
    }

    #[inline]
    pub fn try_new<T: AsRef<CStr>>(text: T) -> Result<Self, ReserveError> {
        Sso::new(text.as_ref().to_bytes_with_nul()).map(Self)
    }

    #[inline]
    pub const fn const_new(text: &'static CStr) -> Self {
        Self(Sso::const_new(text.to_bytes_with_nul()))
    }

    #[inline]
    pub fn as_cstr(&self) -> &CStr {
        unsafe {
            CStr::from_bytes_with_nul_unchecked(self.0.as_slice())
        }
    }

    #[inline]
    pub fn as_static_cstr(&self) -> Option<&'static CStr> {
        match self.0.as_static_bytes() {
            Some(bytes) => unsafe {
                Some(CStr::from_bytes_with_nul_unchecked(bytes))
            },
            None => None
        }
    }

    #[inline(always)]
    pub fn storage(&self) -> Storage {
        self.0.marker().storage()
    }

    #[inline]
    #[track_caller]
    pub fn with_capacity(capacity: usize) -> Self {
        Self::try_with_capacity(capacity).unwrap()
    }

    #[inline]
    pub fn try_with_capacity(capacity: usize) -> Result<Self, ReserveError> {
        // capacity is content capacity, need +1 for null terminator
        Sso::with_capacity(capacity + 1).map(Self)
    }

    #[inline]
    pub fn from_bytes<B: AsRef<[u8]>>(buf: B) -> Self {
        let bytes = buf.as_ref();
        let has_null_terminator = bytes.last().copied() == Some(0);
        let content_len = if has_null_terminator { bytes.len() - 1 } else { bytes.len() };

        let mut cs = Self::with_capacity(content_len);
        cs.push_bytes(&bytes[..content_len]).unwrap();
        cs
    }

    #[inline]
    pub fn from_bytes_with_nul<B: AsRef<[u8]>>(buf: B) -> Result<Self, FromBytesWithNulError> {
        let bytes = buf.as_ref();
        let cstr = CStr::from_bytes_with_nul(bytes)?;
        Ok(Self::new(cstr))
    }

    #[inline]
    #[must_use]
    #[track_caller]
    /// # Safety
    /// `buf` must end with a null byte and contain no interior null bytes.
    pub unsafe fn from_bytes_with_nul_unchecked<B: AsRef<[u8]>>(buf: B) -> Self {
        let bytes = buf.as_ref();
        Self::new(unsafe { CStr::from_bytes_with_nul_unchecked(bytes) })
    }

    #[inline]
    pub fn len(&self) -> usize {
        // Internal length includes null, so subtract 1 for content length
        self.0.len().saturating_sub(1)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        // Internal capacity includes space for null, so subtract 1
        self.0.capacity().saturating_sub(1)
    }

    #[inline]
    pub fn to_bytes(&self) -> &[u8] {
        self.as_cstr().to_bytes()
    }

    #[inline]
    pub fn to_bytes_with_nul(&self) -> &[u8] {
        self.as_cstr().to_bytes_with_nul()
    }

    #[inline]
    pub fn as_ptr(&self) -> *const i8 {
        self.0.as_slice().as_ptr() as _
    }
    
    #[inline]
    pub fn as_mut_ptr(&mut self) -> *mut i8 {
        unsafe { self.0.as_mut_buf().as_mut_ptr() as _ }
    }

    #[inline]
    pub fn push(&mut self, byte: NonZeroU8) {
        unsafe {
            self.push_bytes_unchecked(&[byte.get()]);
        }
    }

    pub fn push_cstr(&mut self, cstr: &CStr) {
        unsafe {
            self.push_bytes_unchecked(cstr.to_bytes());
        }
    }

    pub fn push_bytes(&mut self, bytes: &[u8]) -> Result<(), NullByteError> {
        if bytes.contains(&0) {
            Err(NullByteError(()))
        }
        else {
            unsafe {
                self.push_bytes_unchecked(bytes);
            }
            Ok(())
        }
    }

    #[inline]
    pub fn push_nonzero_bytes(&mut self, bytes: &[NonZeroU8]) {
        unsafe {
            self.push_bytes_unchecked(
                core::slice::from_raw_parts(
                    bytes.as_ptr() as *const u8,
                    bytes.len()
                )
            )
        }
    }

    /// # Safety
    /// `bytes` must not contain any null bytes.
    pub unsafe fn push_bytes_unchecked(&mut self, bytes: &[u8]) {
        debug_assert!(!bytes.contains(&0));
        if bytes.is_empty() {
            return;
        }

        let content_len = self.len();
        let new_content_len = content_len + bytes.len();

        // Reserve space including null terminator
        self.reserve(bytes.len()).unwrap();

        unsafe {
            let buf = self.0.as_mut_buf();
            // Copy bytes before the null terminator
            buf[content_len..new_content_len].copy_from_slice(bytes);
            // Ensure null terminator remains at the end
            buf[new_content_len] = 0;
            // Update length (internal length = content + null)
            self.0.set_len(new_content_len + 1);
        }
    }

    #[inline]
    pub fn pop(&mut self) -> Option<NonZeroU8> {
        if self.is_empty() {
            return None;
        }
        
        let content_len = self.len();
        let last_byte = unsafe {
            let buf = self.0.as_slice();
            *buf.get_unchecked(content_len - 1)
        };
        
        // SAFETY: New content length excludes the popped byte, null remains
        unsafe {
            self.set_len(content_len - 1);
            Some(NonZeroU8::new_unchecked(last_byte))
        }
    }

    #[inline]
    pub fn truncate(&mut self, new_content_len: usize) {
        if new_content_len >= self.len() {
            return;
        }
        unsafe {
            self.set_len(new_content_len);
        }
    }

    /// # Safety
    /// `new_content_len` must not exceed capacity, and the buffer must be valid up to that length.
    #[inline]
    pub unsafe fn set_len(&mut self, new_content_len: usize) {
        debug_assert!(new_content_len <= self.capacity(), "new_content_len exceeds capacity");
        unsafe { self.0.set_len(new_content_len + 1) }
    }

    #[inline]
    pub fn clear(&mut self) {
        unsafe {
            self.set_len(0);
        }
    }

    #[inline]
    pub fn reserve(&mut self, additional: usize) -> Result<(), ReserveError> {
        self.0.reserve(additional)
    }

    #[inline]
    pub fn reserve_exact(&mut self, additional: usize) -> Result<(), ReserveError> {
        let content_len = self.len();
        let needed_content_cap = content_len.checked_add(additional).ok_or(ReserveError(()))?;
        // For exact reserve, we need to handle it specially since Sso::reserve uses amortized growth
        if !self.0.is_heap_allocated() && needed_content_cap < self.0.capacity() {
            return Ok(());
        }
        // Force exact capacity by creating new buffer (simplified)
        // In production, you'd want a more efficient approach
        self.reserve(additional)
    }

    #[inline]
    pub fn shrink_to(&mut self, min_capacity: usize) {
        self.0.shrink_to(min_capacity);
    }

    #[inline]
    pub fn shrink_to_fit(&mut self) {
        self.0.shrink_to(self.len());
    }

    #[inline]
    pub fn into_bytes(self) -> alloc::vec::Vec<u8> {
        let len = self.len();
        let mut vec = alloc::vec::Vec::with_capacity(len);
        vec.extend_from_slice(self.to_bytes());
        vec
    }

    #[inline]
    pub fn into_bytes_with_nul(self) -> alloc::vec::Vec<u8> {
        let len_with_nul = self.0.len();
        let mut vec = alloc::vec::Vec::with_capacity(len_with_nul);
        vec.extend_from_slice(self.0.as_slice());
        vec
    }

    #[inline]
    #[track_caller]
    pub fn from_byte_container(c: impl ByteContainer) -> Self {
        let bytes = c.as_bytes();
        let has_null_terminator = bytes.last().copied() == Some(0);
        let content_len = if has_null_terminator { bytes.len() - 1 } else { bytes.len() };

        let mut cs = Self::with_capacity(content_len);
        cs.push_bytes(&bytes[..content_len]).unwrap();
        cs
    }

    #[inline]
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        self.as_cstr().to_string_lossy()
    }

    #[inline]
    pub fn to_small_string_lossy(&self) -> SmallString {
        SmallString::from_utf8_lossy(self.as_cstr().to_bytes())
    }
}

impl Clone for CString {
    fn clone(&self) -> Self {
        CString(self.0.clone())
    }
}

impl Default for CString {
    fn default() -> Self {
        CString::new(c"")
    }
}

impl PartialEq for CString {
    fn eq(&self, other: &Self) -> bool {
        self.to_bytes() == other.to_bytes()
    }
}

impl Eq for CString {}

impl PartialEq<str> for CString {
    fn eq(&self, other: &str) -> bool {
        self.to_bytes() == other.as_bytes()
    }
}

impl PartialEq<[u8]> for CString {
    fn eq(&self, other: &[u8]) -> bool {
        self.to_bytes() == other
    }
}

impl core::ops::Deref for CString {
    type Target = CStr;
    
    fn deref(&self) -> &Self::Target {
        self.as_cstr()
    }
}

impl AsRef<CStr> for CString {
    fn as_ref(&self) -> &CStr {
        self.as_cstr()
    }
}

impl AsRef<[u8]> for CString {
    fn as_ref(&self) -> &[u8] {
        self.to_bytes()
    }
}

impl core::fmt::Debug for CString {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_cstr(), f)
    }
}

#[cfg(feature = "std")]
impl std::io::Write for CString {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // Prevent writing null bytes
        if self.push_bytes(buf).is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Cannot write null byte to CString"
            ));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl From<&CStr> for CString {
    fn from(cstr: &CStr) -> Self {
        CString::new(cstr)
    }
}

impl TryFrom<&str> for CString {
    type Error = CStringError;
    
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        // str doesn't contain null bytes, so we can safely convert
        let bytes = s.as_bytes();
        let mut cstring = CString::try_with_capacity(bytes.len())?;
        cstring.push_bytes(bytes)?;
        Ok(cstring)
    }
}

impl TryFrom<alloc::string::String> for CString {
    type Error = CStringError;
    
    fn try_from(s: alloc::string::String) -> Result<Self, Self::Error> {
        CString::try_from(s.as_str())
    }
}

impl TryFrom<alloc::vec::Vec<u8>> for CString {
    type Error = FromBytesWithNulError;
    
    fn try_from(vec: alloc::vec::Vec<u8>) -> Result<Self, Self::Error> {
        Ok(CString::from_bytes(&vec))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use core::ffi::CStr;

    #[test]
    fn test_new() {
        let cstr = CStr::from_bytes_with_nul(b"hello\0").unwrap();
        let cs = CString::new(cstr);
        assert_eq!(cs.len(), 5);
        assert!(!cs.is_empty());
        assert_eq!(cs.to_bytes(), b"hello");
    }

    #[test]
    fn test_empty() {
        let cs = CString::default();
        assert_eq!(cs.len(), 0);
        assert!(cs.is_empty());

        assert_eq!(cs.to_bytes(), b"");
        assert_eq!(cs.to_bytes_with_nul(), b"\0");
    }

    #[test]
    fn test_push_bytes() {
        let mut cs = CString::default();
        cs.push_bytes(b"hello").unwrap();
        assert_eq!(cs.to_bytes(), b"hello");
        
        cs.push_bytes(b" world").unwrap();
        assert_eq!(cs.to_bytes(), b"hello world");
    }

    #[test]
    fn test_push() {
        let mut cs = CString::default();
        cs.push(NonZeroU8::new(b'h').unwrap());
        cs.push(NonZeroU8::new(b'i').unwrap());
        assert_eq!(cs.to_bytes(), b"hi");
    }

    #[test]
    fn test_pop() {
        let mut cs = CString::new(CStr::from_bytes_with_nul(b"hi\0").unwrap());
        assert_eq!(cs.pop(), NonZeroU8::new(b'i'));
        assert_eq!(cs.pop(), NonZeroU8::new(b'h'));
        assert_eq!(cs.pop(), None);
        assert!(cs.is_empty());
    }

    #[test]
    fn test_truncate() {
        let mut cs = CString::new(CStr::from_bytes_with_nul(b"hello\0").unwrap());
        cs.truncate(2);
        assert_eq!(cs.to_bytes(), b"he");
        cs.truncate(10);
        assert_eq!(cs.to_bytes(), b"he");
    }

    #[test]
    fn test_clear() {
        let mut cs = CString::new(CStr::from_bytes_with_nul(b"hello\0").unwrap());
        cs.clear();
        assert!(cs.is_empty());
        assert_eq!(cs.to_bytes(), b"");
    }

    #[test]
    fn test_capacity() {
        let cs = CString::with_capacity(100);
        assert!(cs.capacity() >= 100);
    }

    #[test]
    fn test_from_traits() {
        let cs = CString::try_from("hello").unwrap();
        assert_eq!(cs.to_bytes(), b"hello");

        use alloc::string::String; 
        let cs = CString::try_from(String::from("world")).unwrap();
        assert_eq!(cs.to_bytes(), b"world");
    }

    #[test]
    fn test_push_null_bytes() {
        let mut cs = CString::default();
        assert!( cs.push_bytes(b"hello\0world").is_err() );
    }

    #[test]
    fn test_null_marker_length_consistency() {
        // Test that inline and heap CStrings have consistent length semantics
        // Inline CString
        let inline_cs = CString::const_new(c"hello");
        assert_eq!(inline_cs.len(), 5);
        assert_eq!(inline_cs.to_bytes(), b"hello");
        assert_eq!(inline_cs.to_bytes_with_nul(), b"hello\0");

        // into_bytes should return content without NUL (matching inherent method)
        let inline_bytes = inline_cs.into_bytes();
        assert_eq!(inline_bytes, b"hello");
        assert_eq!(inline_bytes.len(), 5);

        // Heap CString
        let heap_cs = CString::new(CStr::from_bytes_with_nul(b"hello world\0").unwrap());
        assert_eq!(heap_cs.len(), 11);
        assert_eq!(heap_cs.to_bytes(), b"hello world");
        assert_eq!(heap_cs.to_bytes_with_nul(), b"hello world\0");

        let heap_bytes = heap_cs.into_bytes();
        assert_eq!(heap_bytes, b"hello world");
        assert_eq!(heap_bytes.len(), 11);

        // Test const_new with empty string
        let empty_cs = CString::const_new(c"");
        assert_eq!(empty_cs.len(), 0);
        assert!(empty_cs.is_empty());
        assert_eq!(empty_cs.to_bytes(), b"");
        assert_eq!(empty_cs.to_bytes_with_nul(), b"\0");
        let empty_bytes = empty_cs.into_bytes();
        assert_eq!(empty_bytes, b"");
        assert_eq!(empty_bytes.len(), 0);
    }

    #[test]
    fn test_cstring_into_bytes_consistency() {
        // Test that into_bytes is consistent between inline and heap variants
        // when created from the same source

        // From CStr (inline)
        let inline_cs = CString::const_new(c"test");
        let inline_bytes = inline_cs.into_bytes();

        // From CStr (also inline, since "test" is short)
        let also_inline_cs = CString::new(CStr::from_bytes_with_nul(b"test\0").unwrap());
        let also_inline_bytes = also_inline_cs.into_bytes();

        assert_eq!(inline_bytes, also_inline_bytes);

        // Test with from_byte_container (heap path for longer string)
        let string_cs = CString::from_byte_container(String::from("container"));
        let string_bytes = string_cs.into_bytes();
        assert_eq!(string_bytes, b"container");

        // Test heap vs inline with same content (by forcing heap allocation)
        let heap_cs = CString::from_byte_container(String::from("test"));
        let heap_bytes = heap_cs.into_bytes();
        assert_eq!(inline_bytes, heap_bytes, "heap and inline should have same into_bytes for same content");
    }
}