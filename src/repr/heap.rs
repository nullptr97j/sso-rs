use core::alloc::Layout;
use core::marker::PhantomData;
use core::{cmp, mem, ptr};

use crate::ReserveError;
use crate::repr::capacity::{Capacity, HeapMarker};
use crate::repr::marker::ByteMarker;

use super::MAX_SIZE;

/// The minimum size we'll allocate on the heap is one usize larger than our max inline size
const MIN_HEAP_SIZE: usize = MAX_SIZE + mem::size_of::<usize>();

const UNKNOWN: usize = 0;
pub(crate) type StrBuffer = [u8; UNKNOWN];

/// [`HeapBuffer`] grows at an amortized rates of 1.5x
///
/// Note: this is different than [`std::string::String`], which grows at a rate of 2x. It's debated
/// which is better, for now we'll stick with a rate of 1.5x
#[inline(always)]
pub(crate) fn amortized_growth(cur_len: usize, additional: usize) -> usize {
    let required = cur_len.saturating_add(additional);
    let amortized = cur_len.saturating_mul(3) / 2;
    amortized.max(required)
}

#[repr(C, packed)]
struct SubHeapBuf {
    ptr: ptr::NonNull<u8>,
    len: usize,
    cap: Capacity,
    marker: HeapMarker
}

#[repr(C)]
pub(crate) struct HeapBuf<Marker: ByteMarker> {
    pub(crate) ptr: ptr::NonNull<u8>,
    pub(crate) len: usize,
    pub(crate) cap: Capacity,
    pub(crate) _padding: [u8; MAX_SIZE - core::mem::size_of::<SubHeapBuf>()],
    pub(crate) marker: HeapMarker,
    pub(crate) _phantom: PhantomData<Marker>
}

impl<Marker: ByteMarker> HeapBuf<Marker> {
    #[inline]
    pub(crate) fn from_raw(
        ptr: ptr::NonNull<u8>, len: usize,
        cap: Capacity, marker: HeapMarker
    ) -> Self {
        Self { ptr, len, cap, _padding: [0u8; _], marker, _phantom: PhantomData }
    }

    /// Create a [`HeapBuf`] with the provided text
    #[inline]
    pub(crate) fn new(text: &[u8]) -> Result<Self, ReserveError> {
        let len = text.len();
        let (cap, marker, ptr) = allocate_ptr::<Marker>(len)?;

        // copy our string into the buffer we just allocated
        //
        // SAFETY: We know both `src` and `dest` are valid for respectively reads and writes of
        // length `len` because `len` comes from `src`, and `dest` was allocated to be at least that
        // length. We also know they're non-overlapping because `dest` is newly allocated
        unsafe { ptr.as_ptr().copy_from_nonoverlapping(text.as_ptr(), len) };
        Ok(Self::from_raw(ptr, len, cap, marker))
    }

    /// Create an empty [`HeapBuffer`] with a specific capacity
    #[inline]
    pub(crate) fn with_capacity(capacity: usize) -> Result<Self, ReserveError> {
        let len = 0;
        let (cap, marker, ptr) = allocate_ptr::<Marker>(capacity)?;

        Ok(Self::from_raw(ptr, len, cap, marker))
    }

    /// Create a [`HeapBuffer`] with `text` that has _at least_ `additional` bytes of capacity
    ///
    /// To prevent frequent re-allocations, this method will create a [`HeapBuffer`] with a capacity
    /// of `text.len() + additional` or `text.len() * 1.5`, whichever is greater
    #[inline]
    pub(crate) fn with_additional(text: &[u8], additional: usize) -> Result<Self, ReserveError> {
        let len = text.len();
        let new_capacity = amortized_growth(len, additional);
        let (cap, marker, ptr) = allocate_ptr::<Marker>(new_capacity)?;

        // copy our string into the buffer we just allocated
        //
        // SAFETY: We know both `src` and `dest` are valid for respectively reads and writes of
        // length `len` because `len` comes from `src`, and `dest` was allocated to be at least that
        // length. We also know they're non-overlapping because `dest` is newly allocated
        unsafe { ptr.as_ptr().copy_from_nonoverlapping(text.as_ptr(), len) };

        Ok(Self::from_raw(ptr, len, cap, marker))
    }

    /// Return the capacity of the [`HeapBuffer`]
    #[inline]
    pub(crate) fn capacity(&self) -> usize {
        // SAFETY: Checked above that the capacity is on the stack
        unsafe { self.cap.as_usize() }
    }

    /// Try to grow the [`HeapBuffer`] by reallocating, returning an error if we fail
    pub(crate) fn realloc(&mut self, new_capacity: usize) -> Result<usize, ()> {
        // We can't reallocate to a size less than our length, or else we'd clip the string
        if new_capacity < self.len {
            return Err(());
        }

        // HeapBuffer doesn't support 0 byte heap sizes
        if new_capacity == 0 {
            return Err(());
        }

        // Always allocate at least MIN_HEAP_SIZE
        let new_capacity = cmp::max(new_capacity, MIN_HEAP_SIZE);

        let (new_cap, marker) = Capacity::new::<Marker>(new_capacity);

        // SAFETY: checked above that our capacity is valid
        let cap = unsafe { self.cap.as_usize() };

        // current capacity is the same as the new, nothing to do!
        if cap == new_capacity {
            return Ok(new_capacity);
        }

        let cur_layout = inline_capacity::layout(cap).map_err(|_| ())?;
        let new_layout = inline_capacity::layout(new_capacity).map_err(|_| ())?;
        let new_size = new_layout.size();

        // It's possible `new_size` could overflow since inline_capacity::layout pads for
        // alignment
        if new_size < new_capacity {
            return Err(());
        }

        // SAFETY:
        // * We're using the same allocator that we used for `ptr`
        // * The layout is the same because we checked that the capacity is inline
        // * `new_size` will be > 0, we return early if the requested capacity is 0
        // * Checked above if `new_size` overflowed when rounding to alignment
        let (new_cap, new_ptr) = match ptr::NonNull::new(unsafe {
            ::alloc::alloc::realloc(self.ptr.as_ptr(), cur_layout, new_size)
        }) {
            Some(ptr) => (new_cap, ptr),
            None => return Err(()),
        };

        // set our new pointer and new capacity
        self.ptr = new_ptr;
        self.cap = new_cap;
        self.marker = marker;

        Ok(new_capacity)
    }

    /// Set's the length of the content for this [`HeapBuffer`]
    ///
    /// # SAFETY:
    /// * The caller must guarantee that `len` bytes in the buffer are valid UTF-8
    #[inline]
    pub(crate) unsafe fn set_len(&mut self, len: usize) {
        self.len = len;
    }

    /// Deallocates the memory owned by the provided [`HeapBuffer`]
    #[inline]
    pub(crate) fn dealloc(&mut self) {
        deallocate_ptr(self.ptr, self.cap);
    }
}

impl<Marker: ByteMarker> Clone for HeapBuf<Marker> {
    fn clone(&self) -> Self {
        // Create a new HeapBuffer with the same capacity as the original
        let mut new = Self::with_capacity(self.capacity()).unwrap();

        // SAFETY:
        // * `src` and `dst` don't overlap because we just created `dst`
        // * `src` and `dst` are both valid for `self.len` bytes because self.len < capacity
        unsafe {
            new.ptr
                .as_ptr()
                .copy_from_nonoverlapping(self.ptr.as_ptr(), self.len)
        };
        // SAFETY:
        // * We copied the text from self, which is valid UTF-8
        unsafe { new.set_len(self.len) };

        new
    }
}

impl<Marker: ByteMarker> Drop for HeapBuf<Marker> {
    fn drop(&mut self) {
        self.dealloc()
    }
}

/// Allocates a buffer on the heap that we can use to store a string, optionally stores the capacity
/// of said buffer on the heap.
///
/// Returns a [`Capacity`] that either indicates the capacity is stored on the heap, or is stored
/// in the `Capacity` itself.
#[inline]
pub(crate) fn allocate_ptr<Marker: ByteMarker>(capacity: usize) -> Result<(Capacity, HeapMarker, ptr::NonNull<u8>), ReserveError> {
    // We allocate at least MIN_HEAP_SIZE bytes because we need to allocate at least one byte
    let capacity = capacity.max(MIN_HEAP_SIZE);
    let (cap, marker) = Capacity::new::<Marker>(capacity);

    // HeapBuffer doesn't support 0 sized allocations, we should always allocate at least
    // MIN_HEAP_SIZE bytes
    debug_assert!(capacity > 0);

    let ptr = unsafe { inline_capacity::alloc(capacity) };

    Ok((cap, marker, ptr?))
}

/// Deallocates a buffer on the heap, handling when the capacity is also stored on the heap
#[inline]
pub(crate) fn deallocate_ptr(ptr: ptr::NonNull<u8>, cap: Capacity) {
    // SAFETY: Our capacity is always inline on 64-bit archs
    unsafe { inline_capacity::dealloc(ptr, cap.as_usize()) }
}

/// SAFETY: `layout` must not be zero sized
#[inline]
pub(crate) unsafe fn do_alloc(layout: Layout) -> Result<ptr::NonNull<u8>, ReserveError> {
    debug_assert!(layout.size() > 0);

    // SAFETY: `alloc(...)` has undefined behavior if the layout is zero-sized. We specify that
    // `capacity` must be > 0 as a constraint to uphold the safety of this method. If capacity
    // is greater than 0, then our layout will be non-zero-sized.
    let raw_ptr = unsafe { ::alloc::alloc::alloc(layout) };

    // Check to make sure our pointer is non-null.
    // Implementations are encouraged to return null on memory exhaustion rather than aborting.
    ptr::NonNull::new(raw_ptr).ok_or(ReserveError(()))
}

mod inline_capacity {
    use core::{alloc, ptr};

    use super::{do_alloc, StrBuffer};
    use crate::ReserveError;

    /// # SAFETY:
    /// * `capacity` must be > 0
    pub(crate) unsafe fn alloc(capacity: usize) -> Result<ptr::NonNull<u8>, ReserveError> {
        let layout = layout(capacity)?;
        unsafe { do_alloc(layout) }
    }

    /// Deallocates a pointer which references a `HeapBuffer` whose capacity is stored inline
    ///
    /// # Safety
    /// * `ptr` must point to the start of a `HeapBuffer` whose capacity is on the inline
    pub(crate) unsafe fn dealloc(ptr: ptr::NonNull<u8>, capacity: usize) {
        if let Ok(layout) = layout(capacity) {
            unsafe { ::alloc::alloc::dealloc(ptr.as_ptr(), layout) };
        }
    }

    #[repr(C)]
    struct HeapBufferInnerInlineCapacity {
        buffer: StrBuffer,
    }

    #[inline(always)]
    pub(crate) fn layout(capacity: usize) -> Result<alloc::Layout, ReserveError> {
        let buffer_layout = alloc::Layout::array::<u8>(capacity).map_err(|_| ReserveError(()))?;
        let layout = alloc::Layout::new::<HeapBufferInnerInlineCapacity>()
            .extend(buffer_layout)
            .map_err(|_| ReserveError(()))?
            .0
            .pad_to_align();
        Ok(layout)
    }
}