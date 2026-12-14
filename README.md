# sso

A Small String Optimization (SSO) crate for Rust providing stack-allocated strings with a familiar `String`-like API.

## Overview

`sso` provides three string types optimized for different use cases:

| Type | Description | NUL-terminated |
|------|-------------|----------------|
| [`SmallString`] | UTF-8 string, general purpose | No |
| [`CString`] | C-compatible string | Yes |
| [`PathBuf`] | Filesystem path (requires `std` feature) | N/A |

All types store short strings inline (up to 24 bytes) without heap allocation, falling back to heap allocation for longer strings.

## Features

- **Zero-cost SSO**: Strings ≤ 24 bytes stored inline on the stack
- **`no_std` compatible**: Core functionality works without the standard library (enable with `default-features = false`)
- **Drop-in API**: Mirrors `String`/`CString`/`PathBuf` methods where possible
- **Fast formatting**: `sformat!` macro for efficient formatted strings
- **Numeric formatting**: Specialized `IntoSso` implementations for integers/floats (uses [`ryu`] for fast float formatting)
- **Miri clean**: No undefined behavior detected

## Installation

```toml
[dependencies]
sso = { git = "https://github.com/nullptr97j/sso-rs" }

# For no_std environments:
sso = { git = "https://github.com/nullptr97j/sso-rs", default-features = false }
```

## Quick Start

```rust
use sso::{SmallString, CString, sformat};

// SmallString - general purpose UTF-8 string
let mut s = SmallString::new("hello");
s.push_str(" world");
assert_eq!(s, "hello world");

// Inline storage - no heap allocation for short strings
assert!(!s.is_heap_allocated());

// Formatting macro
let greeting = sformat!("Hello, {}!", "world");

// CString - NUL-terminated for FFI
use core::ffi::CStr;
let cstr = CString::new(CStr::from_bytes_with_nul(b"hello\0").unwrap());
cstr.push_bytes(b" world").unwrap();
// into_bytes() returns content WITHOUT NUL terminator
let bytes = cstr.into_bytes(); // b"hello world"

// PathBuf - filesystem paths (requires "std" feature)
#[cfg(feature = "std")]
{
    use sso::PathBuf;
    let mut path = PathBuf::new("src");
    path.push("main.rs");
    assert_eq!(path.as_path(), std::path::Path::new("src/main.rs"));
}
```

## Types

### `SmallString`

A UTF-8 string with small string optimization. API mirrors `String`:

```rust
let mut s = SmallString::new("hello");
s.push('!');
s.push_str(" world");
s.insert(5, ',');
s.remove(0);

// Capacity management
s.reserve(100);
s.shrink_to_fit();
s.shrink_to(50);

// Conversion
let std_string: String = s.into();
let small: SmallString = std_string.into();

// Formatting
let s = sformat!("{} + {} = {}", 1, 2, 3);
```

### `CString`

A NUL-terminated C-compatible string. API mirrors `std::ffi::CString`:

```rust
use core::ffi::CStr;

let cstr = CString::new(CStr::from_bytes_with_nul(b"hello\0").unwrap());
cstr.push_bytes(b" world").unwrap();
cstr.push(NonZeroU8::new(b'!').unwrap());

// Access as CStr
let c_str: &CStr = cstr.as_cstr();

// Convert to bytes (content only, no NUL)
let bytes: Vec<u8> = cstr.into_bytes();

// Convert with NUL terminator
let bytes_with_nul: Vec<u8> = cstr.into_bytes_with_nul();
```

### `PathBuf` (requires `std` feature)

A filesystem path with SSO. API mirrors `std::path::PathBuf`:

```rust
let mut path = PathBuf::new("home");
path.push("user");
path.push("documents");
assert_eq!(path, PathBuf::from("home/user/documents"));

// Borrow contract respected: HashMap lookup by &Path works correctly
use std::collections::HashMap;
let mut map = HashMap::new();
map.insert(PathBuf::from("a/b"), 1);
assert_eq!(map.get(std::path::Path::new("a//b")), Some(&1));
```

## `no_std` Support

The crate is fully `no_std` compatible when built without default features:

```toml
[dependencies]
sso = { git = "https://github.com/nullptr97j/sso-rs", default-features = false }
```

Available in `no_std`:

- `SmallString`
- `CString`
- `sformat!` macro
- All traits (`ToSmallString`, `ByteContainer`, etc.)

Requires `std` feature:

- `PathBuf`
- `std::io::Write` implementations

## Performance

- **Inline strings**: Zero allocation, memcpy only
- **Heap strings**: 1.5x growth factor (vs 2x in `String`)
- **Numeric formatting**: Specialized implementations avoid intermediate allocations
- **Clone**: Inline variants are `Copy`-like (bitwise copy)

## Credits

This crate is heavily inspired by and built upon **[compact_str](https://github.com/ParkMyCar/compact_str)** by [ParkMyCar](https://github.com/ParkMyCar).

The core SSO representation, the `Utf8Marker`/`NullMarker` design, and many implementation details are derived from compact_str's excellent work. This crate adapts those ideas with:

- Separate `CString` and `PathBuf` types
- `no_std` support with proper feature gating
- Fixed several soundness issues (realloc capacity, Borrow contract, panic-free fallible APIs)
- Renamed macro to avoid std shadowing
- Additional tests and Miri verification
