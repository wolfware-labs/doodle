use readers::*;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static CALLS: AtomicUsize = AtomicUsize::new(0);

use std::alloc::{GlobalAlloc, Layout, System};

struct Counting;
#[global_allocator]
static ALLOCATOR: Counting = Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn main() {
    let data = rows();
    let target = wanted("text", reference(&data));
    let start = CALLS.load(Relaxed);
    let mut result = ResultSet::default();
    for row in black_box(&data) {
        let copy = black_box(row.label.clone());
        result.hash = append(result.hash, &copy);
        result.count += 1;
    }
    let count = CALLS.load(Relaxed) - start;
    assert_eq!(result, target);
    println!("owned {count} {result:?}");
    assert!(count > 0);
    for name in ["derived", "closures"] {
        let source = bind(&data, table(name));
        for form in ["text", "borrow"] {
            let start = CALLS.load(Relaxed);
            let result = black_box(read(form, black_box(&data), black_box(&source)));
            let count = CALLS.load(Relaxed) - start;
            assert_eq!(result, target);
            assert_eq!(count, 0);
            println!("{name} {form} {count} {result:?}");
        }
    }
}
