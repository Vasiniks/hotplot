//! Memory for small things: trees of formulas and their code are thousands of pieces of a few dozen bytes, for which the heap of
//! Windows is slow. Each thread keeps what it gives back, by size, and takes it again; everything larger goes to the system.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ptr::null_mut;

const STEP: usize = 16;
const LARGEST: usize = 512;
const BLOCK: usize = 1 << 16;

struct Own {
    /// for each size what was given back: every piece begins with the address of the next
    free: [*mut u8; LARGEST / STEP],
    /// the block that is being cut up
    at: *mut u8,
    left: usize,
}
thread_local! {
    static OWN: UnsafeCell<Own> = const { UnsafeCell::new(Own { free: [null_mut(); LARGEST / STEP], at: null_mut(), left: 0 }) };
}
pub struct Pool;

fn small(l: &Layout) -> bool {
    l.size() <= LARGEST && l.align() <= STEP && l.size() > 0
}

// A piece is `STEP * n` bytes at a multiple of STEP, for one user at a time: it leaves its list when it is given out and comes back when it is
// given back, maybe to the list of another thread. Blocks are never returned to the system.
unsafe impl GlobalAlloc for Pool {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if !small(&l) {
            return unsafe { System.alloc(l) };
        }
        let k = (l.size() - 1) / STEP;
        OWN.with(|own| unsafe {
            let own = &mut *own.get();
            let p = own.free[k];
            if !p.is_null() {
                own.free[k] = *(p as *mut *mut u8);
                return p;
            }
            let size = (k + 1) * STEP;
            if own.left < size {
                let block = System.alloc(Layout::from_size_align_unchecked(BLOCK, STEP));
                if block.is_null() {
                    return block;
                }
                (own.at, own.left) = (block, BLOCK);
            }
            let p = own.at;
            (own.at, own.left) = (p.add(size), own.left - size);
            p
        })
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if !small(&l) {
            return unsafe { System.dealloc(p, l) };
        }
        OWN.with(|own| unsafe {
            let own = &mut *own.get();
            let k = (l.size() - 1) / STEP;
            *(p as *mut *mut u8) = own.free[k];
            own.free[k] = p;
        })
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let new = unsafe { Layout::from_size_align_unchecked(size, l.align()) };
        if !small(&l) && !small(&new) {
            return unsafe { System.realloc(p, l, size) };
        }
        if small(&l) && small(&new) && (l.size() - 1) / STEP == (size - 1) / STEP {
            return p;
        }
        unsafe {
            let q = self.alloc(new);
            if !q.is_null() {
                std::ptr::copy_nonoverlapping(p, q, l.size().min(size));
                self.dealloc(p, l);
            }
            q
        }
    }
}
