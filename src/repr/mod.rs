use core::mem::ManuallyDrop;

use crate::{ReserveError, repr::{capacity::Capacity, heap::HeapBuf, inline::InlineBuf, static_buf::StaticBuf}};

mod marker;
mod inline;
mod static_buf;
mod heap;
mod capacity;
mod container;
mod traits;
mod num;

pub(crate) use traits::IntoSso;
pub use container::ByteContainer;

mod utf8_marker;
pub(crate) use utf8_marker::Utf8Marker;

mod null_marker;
pub(crate) use null_marker::NullMarker;

pub(crate) use marker::ByteMarker;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    Inline,
    Heap,
    Static
}

#[repr(C)]
pub union Sso<Marker: ByteMarker> {
    repr: Repr<Marker>,
    inline: InlineBuf<Marker>,
    static_buf: StaticBuf<Marker>,
    heap: ManuallyDrop<HeapBuf<Marker>>
}

#[repr(C, packed)]
struct SubRepr(
    *const (),
    usize,
    u8
);

pub(crate) const MAX_SIZE: usize = 24;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Repr<Marker: ByteMarker> (
    /// We have a pointer in the representation to properly carry provenance.
    *const (),
    /// Then we need two `usize`s (aka WORDs) of data, for the first we just define a `usize`...
    usize,

    /// Some padding...
    [u8; MAX_SIZE - core::mem::size_of::<SubRepr>()],

    /// ...so that the last byte can be a [`ByteMarker`], which allows the compiler to see a niche
    /// value.
    Marker
);

unsafe impl<Marker: ByteMarker> Send for Sso<Marker> {}
unsafe impl<Marker: ByteMarker> Sync for Sso<Marker> {}

impl<Marker: ByteMarker> Sso<Marker> {
    pub(crate) const EMPTY: Self = Self::const_new(Marker::EMPTY_STR);

    #[inline]
    pub(crate) fn new(text: &[u8]) -> Result<Self, ReserveError> {
        let len = text.len();

        if len == 0 {
            Ok(Self::EMPTY)
        } else if len <= MAX_SIZE {
            // SAFETY: We checked that the length of text is less than or equal to MAX_SIZE
            let inline = unsafe { InlineBuf::new(text) };
            Ok(Self::from_inline(inline))
        } else {
            HeapBuf::new(text).map(Self::from_heap)
        }
    }

    #[inline]
    pub(crate) const fn const_new(text: &'static [u8]) -> Self {
        if text.len() <= MAX_SIZE {
            let inline = InlineBuf::new_const(text);
            Self::from_inline(inline)
        } else {
            let repr = StaticBuf::new(text);
            Self::from_static(repr)
        }
    }

    #[inline]
    pub(crate) fn as_static_bytes(&self) -> Option<&'static [u8]> {
        if self.is_static_buf() {
            // SAFETY: A `Repr` is transmuted from `StaticStr`
            let s = unsafe { self.as_static_buf_unchecked() };
            Some(s.get_bytes())
        } else {
            None
        }
    }

    #[inline]
    pub(crate) fn with_capacity(capacity: usize) -> Result<Self, ReserveError> {
        if capacity <= MAX_SIZE {
            Ok(Self::EMPTY)
        } else {
            HeapBuf::with_capacity(capacity).map(Self::from_heap)
        }
    }

    pub(crate) fn shrink_to(&mut self, min_capacity: usize) {
        // Note: We can't shrink the inline variant since it's buffer is a fixed size
        // or the static str variant since it is just a pointer, so we only
        // take action here if our string is heap allocated
        if !self.is_heap_allocated() {
            return;
        }

        // SAFETY: We just checked the discriminant to make sure we're heap allocated
        let heap = unsafe { &mut self.heap };

        let old_capacity = heap.capacity();
        let new_capacity = heap.len.max(min_capacity);

        if new_capacity <= MAX_SIZE {
            // Inline string if possible.

            let mut inline = InlineBuf::empty();
            // SAFETY: Our src is on the heap, so it does not overlap with our new inline
            // buffer, and the src is a `Repr` so we can assume it's valid UTF-8
            unsafe {
                inline
                    .0
                    .as_mut_ptr()
                    .copy_from_nonoverlapping(heap.ptr.as_ptr(), heap.len)
            };
            // SAFETY: The src we wrote from was a `Repr` which we can assume is valid UTF-8
            unsafe { inline.set_len(heap.len) }
            *self = Self::from_inline(inline);
            return;
        }

        // Return if the string cannot be strunk.
        if new_capacity >= old_capacity {
            return;
        }

        // Try to shrink in-place.
        if heap.realloc(new_capacity).is_ok() {
            return;
        }

        // Otherwise try to allocate a new, smaller chunk.
        // We can ignore the error. The string keeps its old capacity, but that's okay.
        if let Ok(mut new_this) = Self::with_capacity(new_capacity) {
            new_this.push_bytes(self.as_slice());
            *self = new_this;
        }
    }

    #[inline]
    pub(crate) fn as_slice(&self) -> &[u8] {
        // initially has the value of the stack pointer, conditionally becomes the heap pointer
        let mut pointer = self as *const Self as *const u8;
        let heap_pointer = unsafe { self.repr.0 as *const u8 };
        let storage = self.marker().storage();
        if storage != Storage::Inline {
            pointer = heap_pointer;
        }

        // initially has the value of the stack length, conditionally becomes the heap length
        let mut length = self.marker().inline_len();
        let heap_length = unsafe { self.repr.1 };
        if storage != Storage::Inline {
            length = heap_length;
        }

        // SAFETY: We know the data is valid, aligned, and part of the same contiguous allocated
        // chunk. It's also valid for the lifetime of self
        unsafe { core::slice::from_raw_parts(pointer, length) }
    }

    #[inline]
    pub(crate) fn as_mut_slice(&mut self) -> &mut [u8] {
        let len = self.len();
        let buf = unsafe { self.as_mut_buf() };
        &mut buf[0..len]
    }

    #[inline]
    pub(crate) fn from_container(s: impl ByteContainer, should_inline: bool) -> Result<Self, ReserveError> {
        let og_cap = s.capacity();
        let (cap, heap_marker) = Capacity::new::<Marker>(og_cap);

        #[cold]
        fn empty<Marker: ByteMarker>() -> Result<Sso<Marker>, ReserveError> {
            Ok(Sso::EMPTY)
        }

        if og_cap == 0 {
            // We don't expect converting from an empty String often, so we make this code path cold
            empty()
        } else if should_inline && s.len() <= MAX_SIZE {
            // SAFETY: Checked to make sure the string would fit inline
            let inline = unsafe { InlineBuf::new(s.as_bytes()) };
            Ok(Sso::from_inline(inline))
        } else {
            let mut s = core::mem::ManuallyDrop::new(s.into_bytes());
            let len = s.len();
            let raw_ptr = s.as_mut_ptr();

            let ptr = core::ptr::NonNull::new(raw_ptr).expect("string with capacity has null ptr?");
            let heap = HeapBuf::from_raw(ptr, len, cap, heap_marker);

            Ok(Self::from_heap(heap))
        }
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        // This ugly looking code results in two conditional moves and only one comparison, without
        // branching. The outcome of a comparison is a tristate `{lt, eq, gt}`, but the compiler
        // won't use this optimization if you match on `len_inline.cmp(&MAX_SIZE)`, so we have to
        // do it manually.

        // Force the compiler to read the variable, so it won't put the reading in a branch.
        let len_heap = unsafe { self.repr.1 };

        let marker = self.marker();

        // Extending the variable early results in fewer instructions, because loading and
        // extending can be done in one instruction.
        let mut len = marker.inline_len();

        // our discriminant is stored in the last byte and denotes stack vs heap
        //
        // Note: We should never add an `else` statement here, keeping the conditional simple allows
        // the compiler to optimize this to a conditional-move instead of a branch
        if marker.storage() != Storage::Inline {
            len = len_heap;
        }

        len
    }

    
    /// Returns `true` if the length is 0, `false` otherwise
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        let len_heap = unsafe { self.repr.1 };
        let marker = self.marker();
        let mut len = marker.inline_len();
        if marker.storage() != Storage::Inline {
            len = len_heap;
        }
        len == 0
    }

    #[inline(always)]
    const fn is_static_buf(&self) -> bool {
        self.last_byte() == Marker::STATIC_BUF_MASK
    }

    #[inline(always)]
    const unsafe fn as_static_buf_unchecked(&self) -> &StaticBuf<Marker> {
        // SAFETY: An `StaticBuf` and `Repr` have the same size
        unsafe { &*(self as *const _ as *const StaticBuf<Marker>) }
    }

    
    #[inline]
    fn as_static_mut(&mut self) -> Option<&mut StaticBuf<Marker>> {
        if self.is_static_buf() {
            // SAFETY: A `Repr` is transmuted from `StaticStr`
            Some(unsafe { &mut self.static_buf })
        } else {
            None
        }
    }

    #[inline(always)]
    unsafe fn as_heap_unchecked(&self) -> &HeapBuf<Marker> {
        // SAFETY: A `HeapBuffer` and `Repr` have the same size
        unsafe { &*(self as *const _ as *const HeapBuf<Marker>) }
    }

    #[inline(always)]
    const fn from_inline(inline: InlineBuf<Marker>) -> Self {
        // SAFETY: An `InlineBuffer` and `Repr` have the same size
       Self {
            inline
       }
    }

    #[inline(always)]
    const fn from_static(static_buf: StaticBuf<Marker>) -> Self {
        // SAFETY: An `StaticBuf` and `Repr` have the same size
       Self {
            static_buf
       }
    }

    #[inline(always)]
    const fn from_heap(heap_buf: HeapBuf<Marker>) -> Self {
        // SAFETY: An `HeapBuf` and `Repr` have the same size
       Self {
            heap: ManuallyDrop::new(heap_buf)
       }
    }

    #[inline]
    pub(crate) fn push_bytes(&mut self, s: &[u8]) {
        // If `s` is empty, then there's no reason to reserve or push anything
        // at all.
        if s.is_empty() {
            return;
        }

        let len = self.len();
        let str_len = s.len();

        // Reserve at least enough space to fit `s`
        self.reserve(str_len).unwrap();

        // SAFETY: `s` which we're appending to the buffer, is valid UTF-8
        let slice = unsafe { self.as_mut_buf() };
        let push_buffer = &mut slice[len..len + str_len];

        debug_assert_eq!(push_buffer.len(), s.len());

        // Copy the string into our buffer
        push_buffer.copy_from_slice(s);

        // Increment the length of our string
        //
        // SAFETY: We appended `s` which is valid UTF-8, and if our size became greater than
        // MAX_SIZE, our call to reserve would make us heap allocated
        unsafe { self.set_len(len + str_len) };
    }

    /// Returns the overall capacity of the underlying buffer
    #[inline]
    pub(crate) fn capacity(&self) -> usize {
        #[cold]
        fn heap_capacity<Marker: ByteMarker>(this: &Sso<Marker>) -> usize {
            // SAFETY: We just checked the discriminant to make sure we're heap allocated
            let heap_buffer = unsafe { this.as_heap_unchecked() };
            heap_buffer.capacity()
        }

        if let Some(s) = self.as_static_bytes() {
            s.len()
        } else if self.is_heap_allocated() {
            heap_capacity(self)
        } else {
            MAX_SIZE
        }
    }

    #[inline(always)]
    pub(crate) fn is_heap_allocated(&self) -> bool {
        self.marker().storage() == Storage::Heap
    }

    #[inline(always)]
    pub(crate) fn marker(&self) -> Marker {
        unsafe { self.repr.3 }
    }

    #[inline(always)]
    const fn last_byte(&self) -> u8 {
        unsafe {
            (*(self as *const Self as *const InlineBuf<Marker>)).0[MAX_SIZE-1]
        }
    }

    pub(crate) unsafe fn set_len(&mut self, len: usize) {
        if let Some(s) = self.as_static_mut() {
            unsafe { s.set_len(len) };
        } else if self.is_heap_allocated() {
            // SAFETY: We just checked the discriminant to make sure we're heap allocated
            // SAFETY: The caller guarantees that `len` bytes is valid UTF-8
            unsafe { self.heap.set_len(len) };
        } else {
            // SAFETY: We just checked the discriminant to make sure we're an InlineBuffer
            // SAFETY: The caller guarantees that len <= MAX_SIZE
            unsafe { self.inline.set_len(len) };
        }
    }

    pub(crate) unsafe fn as_mut_buf(&mut self) -> &mut [u8] {
        #[cold]
        fn inline_static_str<Marker: ByteMarker>(this: &mut Sso<Marker>) {
            if let Some(s) = this.as_static_bytes() {
                *this = Sso::new(s).unwrap();
            }
        }

        if self.is_static_buf() {
            inline_static_str(self);
        }

        // the last byte stores our discriminant and stack length
        let marker = self.marker();

        let (ptr, cap) = if marker.storage() == Storage::Heap {
            // SAFETY: We just checked the discriminant to make sure we're heap allocated
            let heap_buffer = unsafe { self.as_heap_unchecked() };
            let ptr = heap_buffer.ptr.as_ptr();
            let cap = heap_buffer.capacity();

            (ptr, cap)
        } else {
            let ptr = self as *mut Self as *mut u8;
            (ptr, MAX_SIZE)
        };

        // SAFETY: Our data is valid for `cap` bytes, and is initialized
        unsafe { core::slice::from_raw_parts_mut(ptr, cap) }
    }

    #[inline]
    pub(crate) fn reserve(&mut self, additional: usize) -> Result<(), ReserveError> {
        let len = self.len();
        let needed_capacity = len.checked_add(additional).ok_or(ReserveError(()))?;

        if !self.is_static_buf() && needed_capacity <= self.capacity() {
            // we already have enough space, no-op
            // If self.is_static_str() is true, then we would have to convert
            // it to other variants since static_str variant cannot be modified.
            Ok(())
        } else if needed_capacity <= MAX_SIZE {
            // It's possible to have a `Repr` that is heap allocated with a capacity less than
            // MAX_SIZE, if that `Repr` was created From a String or Box<str>
            //
            // SAFETY: Our needed_capacity is >= our length, which is <= than MAX_SIZE
            let inline = unsafe { InlineBuf::new(self.as_slice()) };
            *self = Self::from_inline(inline);
            Ok(())
        } else if !self.is_heap_allocated() {
            // We're not heap allocated, but need to be, create a HeapBuffer
            let heap = HeapBuf::with_additional(self.as_slice(), additional)?;
            *self = Self::from_heap(heap);
            Ok(())
        } else {
            // We're already heap allocated, but we need more capacity
            //
            // SAFETY: We checked above to see if we're heap allocated
            let heap_buffer = unsafe { &mut self.heap };

            // To reduce allocations, we amortize our growth
            let amortized_capacity = heap::amortized_growth(len, additional);
            // Attempt to grow our capacity, allocating a new HeapBuffer on failure
            if heap_buffer.realloc(amortized_capacity).is_err() {
                // Create a new HeapBuffer
                let heap = HeapBuf::with_additional(self.as_slice(), additional)?;
                *self = Self::from_heap(heap);
            }

            Ok(())
        }
    }
}


impl<Marker: ByteMarker> Extend<char> for Sso<Marker> {
    #[inline]
    fn extend<T: IntoIterator<Item = char>>(&mut self, iter: T) {
        let iter = iter.into_iter();

        let (lower_bound, _) = iter.size_hint();
        if lower_bound > 0 {
            // Ignore the error and hope that the lower_bound is incorrect.
            let _: Result<(), ReserveError> = self.reserve(lower_bound);
        }

        for c in iter {
            self.push_bytes(
                c.encode_utf8(&mut [0; 4])
                    .as_bytes()
            );
        }
    }
}

impl<Marker: ByteMarker> Clone for Sso<Marker> {
    #[inline]
    fn clone(&self) -> Self {
        #[inline(never)]
        fn clone_heap<Marker: ByteMarker>(this: &Sso<Marker>) -> Sso<Marker> {
            Sso::new(this.as_slice()).unwrap()
        }

        // There are only two cases we need to care about: If the string is allocated on the heap
        // or not. If it is, then the data must be cloned properly, otherwise we can simply copy
        // the `Repr`.
        if self.is_heap_allocated() {
            clone_heap(self)
        } else {
            // SAFETY: We just checked that `self` can be copied because it is an inline string or
            // a reference to a `&'static str`.
            unsafe { core::ptr::read(self) }
        }
    }

    #[inline]
    fn clone_from(&mut self, source: &Self) {
        #[inline(never)]
        fn clone_from_heap<Marker: ByteMarker>(this: &mut Sso<Marker>, source: &Sso<Marker>) {
            unsafe { this.set_len(0) };
            this.push_bytes(source.as_slice());
        }

        // There are only two cases we need to care about: If the string is allocated on the heap
        // or not. If it is, then the data must be cloned proberly, otherwise we can simply copy
        // the `Repr`.
        if source.is_heap_allocated() {
            clone_from_heap(self, source)
        } else {
            // SAFETY: We just checked that `source` can be copied because it is an inline string or
            // a reference to a `&'static str`.
            *self = unsafe { core::ptr::read(source) }
        }
    }
}

impl<Marker: ByteMarker> Drop for Sso<Marker> {
    #[inline]
    fn drop(&mut self) {
        // By "outlining" the actual Drop code and only calling it if we're a heap variant, it
        // allows dropping an inline variant to be as cheap as possible.
        if self.is_heap_allocated() {
            outlined_drop(self)
        }

        #[cold]
        fn outlined_drop<Marker: ByteMarker>(this: &mut Sso<Marker>) {
            // SAFETY: We just checked the discriminant to make sure we're heap allocated
            let heap_buffer = unsafe { &mut this.heap };
            heap_buffer.dealloc();
        }
    }
}