use core::{borrow::Borrow, fmt, ops::{Add, AddAssign}, str::Utf8Error};

use crate::{ReserveError, repr::{ByteMarker, Sso, Storage, Utf8Marker}};
use alloc::string::String;

pub struct SmallString(pub(crate) Sso<Utf8Marker>);

impl SmallString {
    pub const EMPTY: Self = Self(Sso::EMPTY);

    #[inline]
    #[track_caller]
    pub fn new<T: AsRef<str>>(text: T) -> Self {
        Self::try_new(text).unwrap()
    }

    #[inline]
    pub fn try_new<T: AsRef<str>>(text: T) -> Result<Self, ReserveError> {
        Sso::new(text.as_ref().as_bytes()).map(Self)
    }

    #[inline]
    pub const fn const_new(text: &'static str) -> Self {
        Self(Sso::const_new(text.as_bytes()))
    }

    #[inline]
    pub fn is_heap_allocated(&self) -> bool {
        self.0.is_heap_allocated()
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        unsafe {
            core::str::from_utf8_unchecked(self.0.as_slice())
        }
    }

    #[inline]
    pub fn as_mut_str(&mut self) -> &mut str {
        let len = self.len();
        unsafe { core::str::from_utf8_unchecked_mut(&mut self.0.as_mut_buf()[..len]) }
    }

    #[inline]
    pub fn as_static_str(&self) -> Option<&'static str> {
        match self.0.as_static_bytes() {
            Some(bytes) => unsafe {
                Some(core::str::from_utf8_unchecked(bytes))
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
        Sso::with_capacity(capacity).map(Self)
    }

    #[inline]
    pub fn from_utf8<B: AsRef<[u8]>>(buf: B) -> Result<Self, Utf8Error> {
        Ok(Self::new(
            core::str::from_utf8(buf.as_ref())?
        ))
    }

    #[inline]
    #[must_use]
    #[track_caller]
    /// # Safety
    /// `buf` must be valid UTF-8.
    pub unsafe fn from_utf8_unchecked<B: AsRef<[u8]>>(buf: B) -> Self {
        Self::new(
            unsafe { core::str::from_utf8_unchecked(buf.as_ref()) }
        )
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        self.0.capacity()
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_slice()
    }

    #[inline]
    pub fn push(&mut self, ch: char) {
        let mut buf = [0; 4];
        let bytes = ch.encode_utf8(&mut buf);
        self.push_str(bytes);
    }

    #[inline]
    pub fn push_str(&mut self, s: &str) {
        self.0.push_bytes(s.as_bytes())
    }

    #[inline]
    pub fn pop(&mut self) -> Option<char> {
        let ch = self.as_str().chars().next_back()?;

        // SAFETY: We know this is a valid length which falls on a char boundary
        unsafe { self.set_len(self.len() - ch.len_utf8()) };

        Some(ch)
    }

    #[inline]
    pub fn remove(&mut self, idx: usize) -> char {
        let len = self.len();
        let substr = &mut self.as_mut_str()[idx..];

        // get the char we want to remove
        let ch = substr
            .chars()
            .next()
            .expect("cannot remove a char from the end of a string");
        let ch_len = ch.len_utf8();

        // shift everything back one character
        let num_bytes = substr.len() - ch_len;
        let ptr = substr.as_mut_ptr();

        // SAFETY: Both src and dest are valid for reads of `num_bytes` amount of bytes,
        // and are properly aligned
        unsafe {
            core::ptr::copy(ptr.add(ch_len) as *const u8, ptr, num_bytes);
            self.set_len(len - ch_len);
        }

        ch
    }

    #[inline]
    pub fn insert(&mut self, idx: usize, ch: char) {
        self.insert_str(idx, ch.encode_utf8(&mut [0; 4]));
    }

    pub fn insert_str(&mut self, idx: usize, string: &str) {
        assert!(self.is_char_boundary(idx), "idx must lie on char boundary");

        let new_len = self.len() + string.len();
        self.reserve(string.len());

        // SAFETY: We just checked that we may split self at idx.
        //         We set the length only after reserving the memory.
        //         We fill the gap with valid UTF-8 data.
        unsafe {
            // first move the tail to the new back
            let data = self.as_mut_ptr();
            core::ptr::copy(
                data.add(idx),
                data.add(idx + string.len()),
                new_len - idx - string.len(),
            );

            // then insert the new bytes
            core::ptr::copy_nonoverlapping(string.as_ptr(), data.add(idx), string.len());

            // and lastly resize the string
            self.set_len(new_len);
        }
    }

    #[inline]
    pub fn truncate(&mut self, new_len: usize) {
        if new_len < self.len() {
            assert!(self.as_str().is_char_boundary(new_len), "truncation index not on char boundary");
            unsafe {
                self.set_len(new_len);
            }
        }
    }

    #[inline]
    pub fn clear(&mut self) {
        unsafe { self.set_len(0) };
    }

    #[inline]
    #[track_caller]
    pub fn reserve(&mut self, additional: usize) {
        self.try_reserve(additional).unwrap()
    }

    #[inline]
    pub fn try_reserve(&mut self, additional: usize) -> Result<(), ReserveError> {
        self.0.reserve(additional)
    }

    #[inline]
    pub fn shrink_to_fit(&mut self) {
        if !self.0.is_heap_allocated() {
            return;
        }
        
        let content_len = self.len();
        let current_cap = self.0.capacity();
        
        if content_len < current_cap {
            if let Ok(new_sso) = Sso::with_capacity(content_len) {
                let mut new_string = SmallString(new_sso);
                new_string.push_str(self.as_str());
                *self = new_string;
            }
        }
    }

    #[inline]
    pub fn shrink_to(&mut self, min_capacity: usize) {
        if !self.0.is_heap_allocated() {
            return;
        }
        
        let content_len = self.len();
        let target_cap = content_len.max(min_capacity);
        let current_cap = self.0.capacity();
        
        if target_cap < current_cap {
            if let Ok(new_sso) = Sso::with_capacity(target_cap) {
                let mut new_string = SmallString(new_sso);
                new_string.push_str(self.as_str());
                *self = new_string;
            }
        }
    }

    #[inline]
    pub fn into_string(self) -> String {
        unsafe {
            String::from_utf8_unchecked(self.0.as_slice().to_vec())
        }
    }

    #[inline]
    pub fn into_bytes(self) -> alloc::vec::Vec<u8> {
        self.0.as_slice().to_vec()
    }

    /// Forces the length of the [`SmallString`] to `new_len`.
    ///
    /// This is a low-level operation that maintains none of the normal invariants for
    /// `SmallString`. If you want to modify the `SmallString` you should use methods like
    /// `push`, `push_str` or `pop`.
    ///
    /// # Safety
    /// * `new_len` must be less than or equal to `capacity()`
    /// * The elements at `old_len..new_len` must be initialized
    #[inline]
    pub unsafe fn set_len(&mut self, new_len: usize) {
        unsafe { self.0.set_len(new_len) }
    }

    #[inline]
    pub fn as_ptr(&self) -> *const u8 {
        self.0.as_slice().as_ptr()
    }

    #[inline]
    pub fn as_mut_ptr(&mut self) -> *mut u8 {
        unsafe { self.0.as_mut_buf().as_mut_ptr() }
    }

    #[inline]
    #[track_caller]
    pub fn from_string_buffer(s: String) -> Self {
        Self(Sso::from_container(s, false).unwrap())
    }

    #[must_use]
    #[inline]
    pub fn to_lowercase(&self) -> Self {
        Self::from_str_to_lowercase(
            self.as_str()
        )
    }

    #[must_use]
    #[inline]
    pub fn to_uppercase(&self) -> Self {
        Self::from_str_to_uppercase(
            self.as_str()
        )
    }

    #[must_use = "this returns the lowercase string as a new SmallString, \
                  without modifying the original"]
    pub fn from_str_to_lowercase(input: &str) -> Self {
        let mut s = Self::with_capacity(input.len());

        // Extend with lowercase chars
        s.0.extend(input.chars().flat_map(|c| c.to_lowercase()));

        s
    }

    #[must_use = "this returns the uppercase string as a new SmallString, \
                  without modifying the original"]
    pub fn from_str_to_uppercase(input: &str) -> Self {
        let mut s = Self::with_capacity(input.len());

        // Extend with lowercase chars
        s.0.extend(input.chars().flat_map(|c| c.to_uppercase()));

        s
    }

    /// In-place ASCII lowercase (never allocates, preserves inline)
    #[inline]
    pub fn make_ascii_lowercase(&mut self) {
        let buf = self.0.as_mut_slice();
        for byte in buf.iter_mut() {
            if byte.is_ascii_uppercase() {
                *byte = byte.to_ascii_lowercase();
            }
        }
    }

    /// In-place ASCII uppercase (never allocates, preserves inline)
    #[inline]
    pub fn make_ascii_uppercase(&mut self) {
        let buf = self.0.as_mut_slice();
        for byte in buf.iter_mut() {
            if byte.is_ascii_lowercase() {
                *byte = byte.to_ascii_uppercase();
            }
        }
    }

    /// Returns a new ASCII-lowercased version (always inline-safe)
    #[must_use]
    #[inline]
    pub fn to_ascii_lowercase(&self) -> Self {
        let mut result = self.clone();
        result.make_ascii_lowercase();
        result
    }

    /// Returns a new ASCII-uppercased version (always inline-safe)
    #[must_use]
    #[inline]
    pub fn to_ascii_uppercase(&self) -> Self {
        let mut result = self.clone();
        result.make_ascii_uppercase();
        result
    }

    
    pub fn from_utf8_lossy(v: &[u8]) -> Self {
        let mut iter = v.utf8_chunks();

        let Some(chunk) = iter.next() else {
            return Self::EMPTY;
        };
        let first_valid = chunk.valid();
        if chunk.invalid().is_empty() {
            debug_assert_eq!(first_valid.len(), v.len());
            return Self::new(first_valid);
        }

        const REPLACEMENT: &str = "\u{FFFD}";

        let mut res = String::with_capacity(v.len());
        res.push_str(first_valid);
        res.push_str(REPLACEMENT);

        for chunk in iter {
            res.push_str(chunk.valid());
            if !chunk.invalid().is_empty() {
                res.push_str(REPLACEMENT);
            }
        }

        Self::new(res)
    }

    pub fn retain(&mut self, mut predicate: impl FnMut(char) -> bool) {
        // We iterate over the string, and copy character by character.

        struct SetLenOnDrop<'a> {
            self_: &'a mut SmallString,
            src_idx: usize,
            dst_idx: usize,
        }

        let mut g = SetLenOnDrop {
            self_: self,
            src_idx: 0,
            dst_idx: 0,
        };
        let s = g.self_.as_mut_str();
        while let Some(ch) = s[g.src_idx..].chars().next() {
            let ch_len = ch.len_utf8();
            if predicate(ch) {
                // SAFETY: We know that both indices are valid, and that we don't split a char.
                unsafe {
                    let p = s.as_mut_ptr();
                    core::ptr::copy(p.add(g.src_idx), p.add(g.dst_idx), ch_len);
                }
                g.dst_idx += ch_len;
            }
            g.src_idx += ch_len;
        }

        impl Drop for SetLenOnDrop<'_> {
            fn drop(&mut self) {
                // SAFETY: We know that the index is a valid position to break the string.
                unsafe { self.self_.set_len(self.dst_idx) };
            }
        }
        drop(g);
    }
}

impl Clone for SmallString {
    fn clone(&self) -> Self {
        SmallString(self.0.clone())
    }
}

impl Default for SmallString {
    fn default() -> Self {
        SmallString::new("")
    }
}

impl PartialEq for SmallString {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for SmallString {}

impl PartialEq<str> for SmallString {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for SmallString {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for SmallString {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl core::ops::Deref for SmallString {
    type Target = str;
    
    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

impl core::ops::DerefMut for SmallString {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.as_mut_str()
    }
}

impl AsRef<str> for SmallString {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<[u8]> for SmallString {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl core::fmt::Debug for SmallString {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_str(), f)
    }
}

impl core::fmt::Display for SmallString {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(self.as_str(), f)
    }
}

impl From<&str> for SmallString {
    fn from(s: &str) -> Self {
        SmallString::new(s)
    }
}

impl From<String> for SmallString {
    fn from(s: String) -> Self {
        SmallString::from_string_buffer(s)
    }
}

impl From<SmallString> for String {
    fn from(s: SmallString) -> Self {
        s.into_string()
    }
}

impl TryFrom<&[u8]> for SmallString {
    type Error = Utf8Error;
    
    fn try_from(bytes: &[u8]) -> Result<Self, Self::Error> {
        SmallString::from_utf8(bytes)
    }
}

impl TryFrom<alloc::vec::Vec<u8>> for SmallString {
    type Error = Utf8Error;
    
    fn try_from(vec: alloc::vec::Vec<u8>) -> Result<Self, Self::Error> {
        SmallString::from_utf8(vec)
    }
}

impl core::hash::Hash for SmallString {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl PartialOrd for SmallString {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SmallString {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

#[cfg(feature = "std")]
impl std::io::Write for SmallString {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // Handle multi-byte UTF-8 characters that may be split across writes
        // by using a small internal buffer for incomplete sequences
        let mut valid_end = buf.len();

        // Check if the buffer ends with an incomplete UTF-8 sequence
        if let Err(e) = core::str::from_utf8(buf) {
            // Find the valid prefix
            valid_end = e.valid_up_to();

            // If there's an incomplete sequence at the end, we need to keep those bytes
            // for the next write. For simplicity, we'll just write the valid prefix
            // and return an error for the incomplete part, but the standard approach
            // is to buffer. Since SmallString doesn't have internal buffering state,
            // we write what we can and return the number of bytes consumed.
            if valid_end == 0 {
                // No valid UTF-8 at all, this is an error
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, e));
            }
        }

        if valid_end > 0 {
            let s = unsafe { core::str::from_utf8_unchecked(&buf[..valid_end]) };
            self.push_str(s);
        }

        Ok(valid_end)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl core::str::FromStr for SmallString {
    type Err = ReserveError;
    
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        SmallString::try_new(s)
    }
}

impl fmt::Write for SmallString {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.push_str(s);
        Ok(())
    }

    fn write_fmt(mut self: &mut Self, args: fmt::Arguments<'_>) -> fmt::Result {
        match args.as_str() {
            Some(s) => {
                if self.is_empty() && !self.0.is_heap_allocated() {
                    // Since self is currently an empty inline variant or
                    // an empty `StaticStr` variant, constructing a new one
                    // with `Self::const_new` is more efficient since
                    // it is guaranteed to be O(1).
                    *self = Self::const_new(s);
                } else {
                    self.push_str(s);
                }
                Ok(())
            }
            None => fmt::write(&mut self, args),
        }
    }
}

impl Add<&str> for SmallString {
    type Output = Self;
    fn add(mut self, rhs: &str) -> Self::Output {
        self.push_str(rhs);
        self
    }
}

impl AddAssign<&str> for SmallString {
    fn add_assign(&mut self, rhs: &str) {
        self.push_str(rhs);
    }
}

impl Borrow<str> for SmallString {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new() {
        let s = SmallString::new("hello");
        assert_eq!(s.as_str(), "hello");
        assert_eq!(s.len(), 5);
        assert!(!s.is_empty());
    }

    #[test]
    fn test_empty() {
        let s = SmallString::default();
        assert_eq!(s.as_str(), "");
        assert_eq!(s.len(), 0);
        assert!(s.is_empty());
    }

    #[test]
    fn test_push() {
        let mut s = SmallString::new("he");
        s.push('l');
        s.push('l');
        s.push('o');
        assert_eq!(s.as_str(), "hello");
    }

    #[test]
    fn test_push_str() {
        let mut s = SmallString::new("he");
        s.push_str("llo");
        assert_eq!(s.as_str(), "hello");
    }

    #[test]
    fn test_pop() {
        let mut s = SmallString::new("hello");
        assert_eq!(s.pop(), Some('o'));
        assert_eq!(s.pop(), Some('l'));
        assert_eq!(s.as_str(), "hel");
    }

    #[test]
    fn test_insert() {
        let mut s = SmallString::new("hllo");
        s.insert(1, 'e');
        assert_eq!(s.as_str(), "hello");
    }

    #[test]
    fn test_insert_str() {
        let mut s = SmallString::new("hlo");
        s.insert_str(1, "el");
        assert_eq!(s.as_str(), "hello");
    }

    #[test]
    fn test_remove() {
        let mut s = SmallString::new("hello");
        assert_eq!(s.remove(1), 'e');
        assert_eq!(s.as_str(), "hllo");
    }

    #[test]
    fn test_truncate() {
        let mut s = SmallString::new("hello");
        s.truncate(2);
        assert_eq!(s.as_str(), "he");
        s.truncate(5);
        assert_eq!(s.as_str(), "he");
    }

    #[test]
    fn test_clear() {
        let mut s = SmallString::new("hello");
        s.clear();
        assert_eq!(s.as_str(), "");
        assert!(s.is_empty());
    }

    #[test]
    fn test_retain() {
        let mut s = SmallString::new("hello world");
        s.retain(|c| c != 'o');
        assert_eq!(s.as_str(), "hell wrld");
    }

    #[test]
    fn test_from_traits() {
        let s = SmallString::from("hello");
        assert_eq!(s.as_str(), "hello");
        
        let s = SmallString::from(String::from("world"));
        assert_eq!(s.as_str(), "world");
        
        let string: String = s.into();
        assert_eq!(string, "world");
    }

    #[test]
    fn test_equality() {
        let s1 = SmallString::new("hello");
        let s2 = SmallString::new("hello");
        let s3 = SmallString::new("world");
        
        assert_eq!(s1, s2);
        assert_ne!(s1, s3);
        assert_eq!(s1, "hello");
        assert_eq!(s1, String::from("hello"));
    }

    #[test]
    fn test_ascii_lowercase() {
        let mut s = SmallString::new("HELLO WORLD!");
        s.make_ascii_lowercase();
        assert_eq!(s.as_str(), "hello world!");
        assert_eq!(s.storage(), Storage::Inline);
    }

    #[test]
    fn test_ascii_uppercase() {
        let mut s = SmallString::new("hello world!");
        s.make_ascii_uppercase();
        assert_eq!(s.as_str(), "HELLO WORLD!");
        assert_eq!(s.storage(), Storage::Inline);
    }

    #[test]
    fn test_ascii_mixed() {
        let mut s = SmallString::new("Hello WoRlD 123!");
        s.make_ascii_lowercase();
        assert_eq!(s.as_str(), "hello world 123!");
        
        s.make_ascii_uppercase();
        assert_eq!(s.as_str(), "HELLO WORLD 123!");
    }

    #[test]
    fn test_ascii_preserves_non_ascii() {
        let mut s = SmallString::new("Hello 世界!");
        s.make_ascii_uppercase();
        // Non-ASCII characters should remain unchanged
        assert_eq!(s.as_str(), "HELLO 世界!");
    }

    #[test]
    fn test_to_ascii_lowercase() {
        let s = SmallString::new("HELLO WORLD!");
        let lower = s.to_ascii_lowercase();
        assert_eq!(lower.as_str(), "hello world!");
        assert_eq!(s.as_str(), "HELLO WORLD!"); // Original unchanged
        assert_eq!(lower.storage(), Storage::Inline);
    }

    #[test]
    fn test_to_ascii_uppercase() {
        let s = SmallString::new("hello world!");
        let upper = s.to_ascii_uppercase();
        assert_eq!(upper.as_str(), "HELLO WORLD!");
        assert_eq!(s.as_str(), "hello world!"); // Original unchanged
        assert_eq!(upper.storage(), Storage::Inline);
    }

    #[test]
    fn test_unicode_lowercase() {
        let s = SmallString::new("HELLO Σß WORLD");
        let lower = s.to_lowercase();
        assert_eq!(lower.as_str(), "hello σß world");
        // May or may not be inline depending on length
        // "hello σss world" is 16 chars vs original 15
    }

    #[test]
    fn test_unicode_uppercase() {
        let s = SmallString::new("straße");
        let upper = s.to_uppercase();
        assert_eq!(upper.as_str(), "STRASSE");
        // "straße" is 6 chars, "STRASSE" is 7 chars - GROWS!
        assert_eq!(upper.len(), 7);
    }

    #[test]
    fn test_unicode_uppercase_german() {
        let s = SmallString::new("weiß");
        let upper = s.to_uppercase();
        assert_eq!(upper.as_str(), "WEISS");
        assert_eq!(upper.len(), 5);
    }

    #[test]
    fn test_unicode_lowercase_turkish() {
        let s = SmallString::new("İstanbul");
        let lower = s.to_lowercase();
        // Turkish dotted i: İ → i\u0307
        assert_eq!(lower.as_str(), "i\u{307}stanbul");
        // Length increased due to combining character
        assert!(lower.len() > 8);
    }

    #[test]
    fn test_unicode_preserves_original() {
        let original = SmallString::new("Hello 世界 Σß");
        let lower = original.to_lowercase();
        let upper = original.to_uppercase();
        
        assert_eq!(original.as_str(), "Hello 世界 Σß");
        assert_ne!(lower.as_str(), original.as_str());
        assert_ne!(upper.as_str(), original.as_str());
    }

    #[test]
    fn test_empty_string_cases() {
        let s = SmallString::new("");
        assert_eq!(s.to_lowercase().as_str(), "");
        assert_eq!(s.to_uppercase().as_str(), "");
        
        let mut s = SmallString::new("");
        s.make_ascii_lowercase();
        assert_eq!(s.as_str(), "");
        s.make_ascii_uppercase();
        assert_eq!(s.as_str(), "");
    }

    #[test]
    fn test_long_string_promotion_on_unicode() {
        // Create a string that exactly fits inline (24 bytes)
        let s = SmallString::new("This string has 24 bytes");
        assert_eq!(s.len(), 24);
        assert_eq!(s.storage(), Storage::Inline);
        
        // Uppercase might increase length (e.g., ß → SS)
        let upper = s.to_uppercase();
        if upper.len() > s.len() {
            assert_eq!(upper.storage(), Storage::Heap);
        }
    }

    #[test]
    fn test_ascii_no_promotion() {
        // 23-byte ASCII string
        let mut s = SmallString::new("This string has 24 bytes");
        assert_eq!(s.storage(), Storage::Inline);
        
        s.make_ascii_uppercase();
        assert_eq!(s.storage(), Storage::Inline); // Still inline!
        assert_eq!(s.as_str(), "THIS STRING HAS 24 BYTES");
        
        s.make_ascii_lowercase();
        assert_eq!(s.storage(), Storage::Inline);
        assert_eq!(s.as_str(), "this string has 24 bytes");
    }

    #[test]
    fn test_from_str_to_lowercase() {
        let s = SmallString::from_str_to_lowercase("HELLO WORLD");
        assert_eq!(s.as_str(), "hello world");
        assert_eq!(s.storage(), Storage::Inline);
    }

    #[test]
    fn test_from_str_to_uppercase() {
        let s = SmallString::from_str_to_uppercase("hello world");
        assert_eq!(s.as_str(), "HELLO WORLD");
        assert_eq!(s.storage(), Storage::Inline);
    }
}