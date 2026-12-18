//! 4096-byte page-aligned heap buffer for zero-copy Direct-I/O transfers.
//!
//! Designed to be sound under Miri (strict provenance, explicit `size == 0`
//! handling without `alloc`/`dealloc`) and verifiable with Kani bounded proofs.

use std::alloc::{alloc, dealloc, Layout};
use std::ptr::NonNull;

/// Required alignment in bytes for macOS `F_NOCACHE` / raw block Direct-I/O.
pub const ALIGNED_BUFFER_ALIGN: usize = 4096;

/// Zero-sized marker with 4096-byte alignment so `NonNull::dangling()` for
/// `size == 0` is strictly 4096-aligned without integer-to-pointer casts.
#[repr(align(4096))]
struct PageAlignedMarker;

/// Heap buffer whose base pointer is guaranteed to be aligned to 4096 bytes.
pub struct AlignedBuffer {
    ptr: NonNull<u8>,
    size: usize,
    layout: Layout,
}

// Safety: `AlignedBuffer` uniquely owns its heap allocation (`NonNull<u8>`),
// and all mutation requires `&mut self`.
unsafe impl Send for AlignedBuffer {}
unsafe impl Sync for AlignedBuffer {}

impl AlignedBuffer {
    /// Allocate a 4096-byte aligned buffer of `size` bytes initialized to `fill`.
    ///
    /// When `size == 0`, no heap allocation is performed and `NonNull::dangling()`
    /// (4096-aligned) is used.
    ///
    /// # Panics
    /// Panics if `size` exceeds `std::alloc::Layout` limits (`isize::MAX` rounded
    /// down to `ALIGNED_BUFFER_ALIGN`).
    pub fn new(size: usize, fill: u8) -> Self {
        match Self::try_new(size, fill) {
            Ok(buf) => buf,
            Err(err) => panic!("{err}"),
        }
    }

    /// Fallible constructor returning `Err` if `size` exceeds allocator layout bounds.
    pub fn try_new(size: usize, fill: u8) -> Result<Self, String> {
        if size == 0 {
            let layout = Layout::from_size_align(0, ALIGNED_BUFFER_ALIGN)
                .map_err(|_| "Invalid zero-size aligned layout".to_string())?;
            let ptr = NonNull::<PageAlignedMarker>::dangling().cast::<u8>();
            return Ok(Self {
                ptr,
                size: 0,
                layout,
            });
        }

        let layout = Layout::from_size_align(size, ALIGNED_BUFFER_ALIGN)
            .map_err(|_| "AlignedBuffer size exceeds allocator limits".to_string())?;

        // Safety: `size > 0` and `layout` has non-zero size and power-of-two alignment (4096).
        let raw = unsafe { alloc(layout) };
        let ptr = match NonNull::new(raw) {
            Some(p) => p,
            None => return Err("Allocation failed".to_string()),
        };

        // Safety: `ptr` points to `size` newly allocated, writable, non-overlapping bytes.
        unsafe {
            std::ptr::write_bytes(ptr.as_ptr(), fill, size);
        }

        Ok(Self { ptr, size, layout })
    }

    /// Return the raw immutable base pointer (always 4096-byte aligned).
    pub fn as_ptr(&self) -> *const u8 {
        self.ptr.as_ptr()
    }

    /// Return the raw mutable base pointer (always 4096-byte aligned).
    pub fn as_mut_ptr(&mut self) -> *mut u8 {
        self.ptr.as_ptr()
    }

    /// Return the buffer length in bytes.
    pub fn len(&self) -> usize {
        self.size
    }

    /// Return `true` when `len() == 0`.
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// View the buffer contents as an immutable byte slice.
    pub fn as_slice(&self) -> &[u8] {
        if self.size == 0 {
            &[]
        } else {
            // Safety: `self.ptr` is valid for reads of `self.size` initialized bytes
            // for the lifetime of `&self`.
            unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.size) }
        }
    }

    /// View the buffer contents as a mutable byte slice.
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        if self.size == 0 {
            &mut []
        } else {
            // Safety: `self.ptr` is uniquely owned and valid for reads/writes of
            // `self.size` bytes for the lifetime of `&mut self`.
            unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.size) }
        }
    }
}

impl Drop for AlignedBuffer {
    fn drop(&mut self) {
        if self.size > 0 {
            // Safety: `self.ptr` was allocated by `std::alloc::alloc` with `self.layout`
            // and `self.size > 0`.
            unsafe {
                dealloc(self.ptr.as_ptr(), self.layout);
            }
        }
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(12)]
    fn proof_aligned_buffer_empty() {
        let fill: u8 = kani::any();
        let result = AlignedBuffer::try_new(0, fill);
        assert!(result.is_ok());
        if let Ok(mut buf) = result {
            assert!(buf.len() == 0);
            assert!(buf.is_empty());
            assert!((buf.as_ptr() as usize) % ALIGNED_BUFFER_ALIGN == 0);
            assert!(buf.as_slice().is_empty());
            assert!(buf.as_mut_slice().is_empty());
        }
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn proof_aligned_buffer_nonzero_alignment_and_bounds() {
        let size: usize = kani::any();
        kani::assume(size > 0 && size <= 8);
        let fill: u8 = kani::any();
        let new_val: u8 = kani::any();

        if let Ok(mut buf) = AlignedBuffer::try_new(size, fill) {
            assert!((buf.as_ptr() as usize) % ALIGNED_BUFFER_ALIGN == 0);
            assert!((buf.as_mut_ptr() as usize) % ALIGNED_BUFFER_ALIGN == 0);
            assert!(buf.len() == size);
            assert!(!buf.is_empty());

            let idx: usize = kani::any();
            kani::assume(idx < size);
            assert!(buf.as_slice()[idx] == fill);

            buf.as_mut_slice()[idx] = new_val;
            assert!(buf.as_slice()[idx] == new_val);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_aligned_buffer_empty_lifecycle() {
        let mut buf = AlignedBuffer::new(0, 0xFF);
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());
        assert_eq!((buf.as_ptr() as usize) % ALIGNED_BUFFER_ALIGN, 0);
        assert_eq!((buf.as_mut_ptr() as usize) % ALIGNED_BUFFER_ALIGN, 0);
        assert_eq!(buf.as_ptr(), buf.as_mut_ptr() as *const u8);
        assert!(!buf.as_ptr().is_null());
        assert!(buf.as_slice().is_empty());
        assert!(buf.as_mut_slice().is_empty());
    }

    #[test]
    fn test_aligned_buffer_cross_thread_send_drop() {
        let mut buf = AlignedBuffer::new(65536, 0x42);
        let ro_ptr = buf.as_ptr();
        let rw_ptr = buf.as_mut_ptr();
        assert!(!ro_ptr.is_null());
        assert_eq!(ro_ptr, rw_ptr as *const u8);
        assert_eq!((ro_ptr as usize) % ALIGNED_BUFFER_ALIGN, 0);
        buf.as_mut_slice()[0] = 0x11;
        buf.as_mut_slice()[65535] = 0x99;
        assert_eq!(unsafe { *ro_ptr }, 0x11);

        let handle = std::thread::spawn(move || {
            assert_eq!((buf.as_ptr() as usize) % ALIGNED_BUFFER_ALIGN, 0);
            assert_eq!(buf.as_slice()[0], 0x11);
            assert_eq!(buf.as_slice()[1], 0x42);
            assert_eq!(buf.as_slice()[65535], 0x99);
            drop(buf);
        });
        assert!(handle.join().is_ok());
    }

    #[test]
    fn test_aligned_buffer_rejects_overflow_layout() {
        let huge = isize::MAX as usize;
        assert!(AlignedBuffer::try_new(huge, 0).is_err());
    }

    proptest! {
        #[test]
        fn prop_aligned_buffer_invariants(size in 0usize..=65536, fill in any::<u8>()) {
            let mut buf = AlignedBuffer::new(size, fill);
            prop_assert_eq!((buf.as_ptr() as usize) % ALIGNED_BUFFER_ALIGN, 0);
            prop_assert_eq!(buf.len(), size);
            prop_assert_eq!(buf.is_empty(), size == 0);
            prop_assert_eq!(buf.as_slice().len(), size);

            if size > 0 {
                prop_assert_eq!(buf.as_slice()[0], fill);
                prop_assert_eq!(buf.as_slice()[size - 1], fill);
                buf.as_mut_slice()[0] = fill ^ 0xFF;
                prop_assert_eq!(buf.as_slice()[0], fill ^ 0xFF);
                if size > 1 {
                    buf.as_mut_slice()[size - 1] = fill ^ 0x55;
                    prop_assert_eq!(buf.as_slice()[size - 1], fill ^ 0x55);
                }
            }
        }

        #[test]
        fn prop_aligned_buffer_cross_thread_drop(size in 0usize..=16384, fill in any::<u8>()) {
            let buf = AlignedBuffer::new(size, fill);
            let handle = std::thread::spawn(move || {
                assert_eq!((buf.as_ptr() as usize) % ALIGNED_BUFFER_ALIGN, 0);
                assert_eq!(buf.len(), size);
                if size > 0 {
                    assert_eq!(buf.as_slice()[0], fill);
                    assert_eq!(buf.as_slice()[size - 1], fill);
                }
            });
            prop_assert!(handle.join().is_ok());
        }
    }
}
