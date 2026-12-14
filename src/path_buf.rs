#[cfg(feature = "std")]
use std::path::{Path, PathBuf};
#[cfg(feature = "std")]
use std::ffi::OsStr;
use core::ops::Deref;
#[cfg(feature = "std")]
use std::borrow::Borrow;
use core::hash::{Hash, Hasher};
use core::cmp::Ordering;

use crate::{ReserveError, SmallString};

#[cfg(feature = "std")]
#[derive(Default, Clone)]
pub struct SmallPathBuf(pub(crate) SmallString);

#[cfg(feature = "std")]
impl SmallPathBuf {
    pub const EMPTY: Self = Self(SmallString::EMPTY);

    #[inline]
    #[track_caller]
    pub fn new<T: AsRef<Path>>(path: T) -> Self {
        Self::try_new(path).unwrap()
    }

    pub fn try_new<T: AsRef<Path>>(path: T) -> Result<Self, ReserveError> {
        let path_ref = path.as_ref();
        // Convert the path to a string slice.
        // Note: This will fail if the path contains invalid UTF-8.
        let s = path_ref.to_str().ok_or(ReserveError(()))?;

        SmallString::try_new(s).map(Self)
    }

    #[inline]
    #[track_caller]
    pub fn with_capacity(capacity: usize) -> Self {
        Self::try_with_capacity(capacity).unwrap()
    }

    #[inline]
    pub fn try_with_capacity(capacity: usize) -> Result<Self, ReserveError> {
        SmallString::try_with_capacity(capacity).map(Self)
    }


    #[inline]
    pub const fn const_new(path: &'static str) -> Self {
        Self(SmallString::const_new(path))
    }

    #[inline]
    pub fn as_path(&self) -> &Path {
        Path::new(self.0.as_str())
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
    pub fn is_heap_allocated(&self) -> bool {
        self.0.is_heap_allocated()
    }

    #[inline]
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Pushes a new component onto the path.
    /// Mimics `std::path::PathBuf::push` behavior.
    pub fn push<P: AsRef<Path>>(&mut self, path: P) {
        let path = path.as_ref();
        let path_str = path.to_str().expect("SmallPathBuf only supports valid UTF-8 paths");

        if path.is_absolute() {
            self.0 = SmallString::new(path_str);
            return;
        }

        // Add a component separator if the current path doesn't end with one
        let current = self.0.as_str();
        if !current.is_empty() && !current.ends_with(std::path::MAIN_SEPARATOR) {
            self.0.push(std::path::MAIN_SEPARATOR);
        }

        self.0.push_str(path_str);
    }

    /// Pops the last component off the path. Returns `true` if a component was removed.
    pub fn pop(&mut self) -> bool {
        match self.as_path().parent() {
            Some(parent) => {
                let parent_len = parent.as_os_str().len();
                unsafe { self.0.set_len(parent_len) };
                true
            }
            None => false,
        }
    }

    #[inline]
    pub fn into_path_buf(self) -> PathBuf {
        PathBuf::from(self.0.into_string())
    }

    #[inline]
    pub fn into_small_string(self) -> SmallString {
        self.0
    }

    #[must_use]
    #[inline]
    pub fn join<P: AsRef<Path>>(&self, path: P) -> Self {
        self._join(path.as_ref())
    }

    // Extracted non-generic inner function to reduce code bloat from monomorphization
    fn _join(&self, path: &Path) -> Self {
        let path_str = path.to_str().expect("SmallPathBuf only supports valid UTF-8 paths");

        // 1. Calculate estimated capacity: self len + path len + 1 (for potential separator)
        let estimated_capacity = self.len() + path_str.len() + 1;

        // 2. Allocate a new buffer with the exact or greater capacity upfront
        let mut buf = Self::with_capacity(estimated_capacity);

        // 3. Populate the buffer without intermediary reallocations
        buf.0.push_str(self.0.as_str());
        buf.push(path);

        buf
    }
}

#[cfg(feature = "std")]
impl Deref for SmallPathBuf {
    type Target = Path;

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.as_path()
    }
}

#[cfg(feature = "std")]
impl AsRef<Path> for SmallPathBuf {
    #[inline]
    fn as_ref(&self) -> &Path {
        self.as_path()
    }
}

#[cfg(feature = "std")]
impl AsRef<OsStr> for SmallPathBuf {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        self.as_path().as_os_str()
    }
}

#[cfg(feature = "std")]
impl AsRef<str> for SmallPathBuf {
    #[inline]
    fn as_ref(&self) -> &str {
        self.0.as_str()
    }
}

#[cfg(feature = "std")]
impl Borrow<Path> for SmallPathBuf {
    #[inline]
    fn borrow(&self) -> &Path {
        self.as_path()
    }
}

#[cfg(feature = "std")]
impl core::fmt::Debug for SmallPathBuf {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.as_path(), f)
    }
}

#[cfg(feature = "std")]
impl core::fmt::Display for SmallPathBuf {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.as_path().display(), f)
    }
}

// Partial Equality helpers for cross-type comparisons
#[cfg(feature = "std")]
impl PartialEq<Path> for SmallPathBuf {
    #[inline]
    fn eq(&self, other: &Path) -> bool {
        self.as_path() == other
    }
}

#[cfg(feature = "std")]
impl PartialEq<PathBuf> for SmallPathBuf {
    #[inline]
    fn eq(&self, other: &PathBuf) -> bool {
        self.as_path() == other.as_path()
    }
}

#[cfg(feature = "std")]
impl PartialEq<str> for SmallPathBuf {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.0.as_str() == other
    }
}

// Implement Eq, PartialEq, Hash, Ord by delegating to as_path() to satisfy Borrow<Path> contract
#[cfg(feature = "std")]
impl PartialEq for SmallPathBuf {
    fn eq(&self, other: &Self) -> bool {
        self.as_path() == other.as_path()
    }
}

#[cfg(feature = "std")]
impl Eq for SmallPathBuf {}

#[cfg(feature = "std")]
impl Hash for SmallPathBuf {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_path().hash(state);
    }
}

#[cfg(feature = "std")]
impl PartialOrd for SmallPathBuf {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(feature = "std")]
impl Ord for SmallPathBuf {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_path().cmp(other.as_path())
    }
}

// Conversions
#[cfg(feature = "std")]
impl From<PathBuf> for SmallPathBuf {
    #[inline]
    fn from(p: PathBuf) -> Self {
        let s = p.into_os_string().into_string().expect("Path contains invalid UTF-8");
        Self(SmallString::from(s))
    }
}

#[cfg(feature = "std")]
impl From<SmallPathBuf> for PathBuf {
    #[inline]
    fn from(p: SmallPathBuf) -> Self {
        p.into_path_buf()
    }
}

#[cfg(feature = "std")]
impl From<SmallString> for SmallPathBuf {
    #[inline]
    fn from(s: SmallString) -> Self {
        Self(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, MAIN_SEPARATOR};
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    #[test]
    fn test_new_and_empty() {
        let empty = SmallPathBuf::EMPTY;
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.as_path(), Path::new(""));
        assert!(!empty.is_heap_allocated());

        let path = SmallPathBuf::new("src/main.rs");
        assert_eq!(path.as_path(), Path::new("src/main.rs"));
        assert_eq!(path.len(), 11);
    }

    #[test]
    fn test_const_new() {
        const STATIC_PATH: SmallPathBuf = SmallPathBuf::const_new("const/path/test");
        assert_eq!(STATIC_PATH.as_path(), Path::new("const/path/test"));
        assert!(!STATIC_PATH.is_heap_allocated());
    }

    #[test]
    fn test_push_relative() {
        let mut path = SmallPathBuf::new("foo");

        // Pushing a relative component should introduce a separator
        path.push("bar");
        let expected_1 = format!("foo{}bar", MAIN_SEPARATOR);
        assert_eq!(path.as_path(), Path::new(&expected_1));

        // Pushing when a trailing separator already exists shouldn't double it
        let mut path_with_sep = SmallPathBuf::new(format!("foo{}", MAIN_SEPARATOR));
        path_with_sep.push("bar");
        assert_eq!(path_with_sep.as_path(), Path::new(&expected_1));
    }

    #[test]
    fn test_push_absolute() {
        let mut path = SmallPathBuf::new("relative/path");

        // Pushing an absolute path should completely replace the buffer
        #[cfg(unix)]
        {
            path.push("/absolute/system/path");
            assert_eq!(path.as_path(), Path::new("/absolute/system/path"));
        }

        #[cfg(windows)]
        {
            path.push("C:\\absolute\\system\\path");
            assert_eq!(path.as_path(), Path::new("C:\\absolute\\system\\path"));
        }
    }

    #[test]
    fn test_join() {
        let base = SmallPathBuf::new("base");
        let combined = base.join("child").join("grandchild.txt");

        let expected = format!("base{}child{}grandchild.txt", MAIN_SEPARATOR, MAIN_SEPARATOR);
        assert_eq!(combined.as_path(), Path::new(&expected));

        // Ensure the original base was untouched (functional/immutable pattern)
        assert_eq!(base.as_path(), Path::new("base"));
    }

    #[test]
    fn test_pop() {
        let mut path = SmallPathBuf::new("dir/subdir/file.txt");

        assert!(path.pop());
        assert_eq!(path.as_path(), Path::new("dir/subdir"));

        assert!(path.pop());
        assert_eq!(path.as_path(), Path::new("dir"));

        assert!(path.pop());
        assert_eq!(path.as_path(), Path::new(""));

        // Popping an empty path should return false
        assert!(!path.pop());
    }

    #[test]
    fn test_invalid_utf8_error() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        // Create a non-UTF-8 sequence (invalid byte 0xFF)
        let invalid_bytes = b"invalid_\xff_path";
        let os_str = OsStr::from_bytes(invalid_bytes);
        let bad_path = Path::new(os_str);

        // This should return an error, not panic
        let result = SmallPathBuf::try_new(bad_path);
        assert!(result.is_err());
    }

    #[test]
    fn test_borrow_contract_eq() {
        // Path compares by components, so "a//b" == "a/b"
        let path1 = SmallPathBuf::new("a//b");
        let path2 = SmallPathBuf::new("a/b");
        assert_eq!(path1, path2);

        // Also test with Path
        assert_eq!(path1.as_path(), Path::new("a/b"));
    }

    #[test]
    fn test_borrow_contract_hash() {
        let path1 = SmallPathBuf::new("a//b");
        let path2 = SmallPathBuf::new("a/b");

        let mut hasher1 = DefaultHasher::new();
        let mut hasher2 = DefaultHasher::new();
        path1.hash(&mut hasher1);
        path2.hash(&mut hasher2);
        assert_eq!(hasher1.finish(), hasher2.finish());

        // Also test HashMap lookup
        use std::collections::HashMap;
        let mut map = HashMap::new();
        map.insert(path1, "value");
        // Path::new returns &Path, so we pass it directly (not &Path::new)
        assert_eq!(map.get(Path::new("a/b")), Some(&"value"));
    }

    #[test]
    fn test_borrow_contract_ord() {
        // "a/b" and "a.b" sort differently as Path vs str
        let path1 = SmallPathBuf::new("a/b");
        let path2 = SmallPathBuf::new("a.b");

        // As Path: "a/b" < "a.b" (separator sorts before '.')
        assert!(path1 < path2);
        assert!(path1.as_path() < path2.as_path());
    }

    #[test]
    fn test_conversions_and_traits() {
        let small_path = SmallPathBuf::new("test/conversion");

        // Deref test
        let _: &Path = &small_path;

        // AsRef tests
        let _: &std::ffi::OsStr = small_path.as_ref();
        let _: &str = small_path.as_ref();

        // Convert to standard PathBuf
        let pb: PathBuf = small_path.clone().into();
        assert_eq!(pb, PathBuf::from("test/conversion"));

        // Convert back from standard PathBuf
        let round_trip = SmallPathBuf::from(pb);
        assert_eq!(round_trip, small_path);
    }
}