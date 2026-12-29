//! Threads that stay. A new one for every small piece of work would cost more than it saves, and would leave its memory behind (pool.rs).
//! In a web page there are none: everything is done by whoever asks.
#[cfg(not(target_arch = "wasm32"))]
mod threads {
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Condvar, Mutex, OnceLock};

    type Work = Box<dyn FnOnce() + Send>;
    struct Crew {
        todo: Mutex<VecDeque<Work>>,
        come: Condvar,
        many: usize,
    }
    fn crew() -> &'static Crew {
        static CREW: OnceLock<&'static Crew> = OnceLock::new();
        CREW.get_or_init(|| {
            // one is left for the window, and more than a few get in each other's way
            let many = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, 12);
            let crew: &'static Crew = Box::leak(Box::new(Crew { todo: Mutex::default(), come: Condvar::new(), many }));
            for _ in 0..many {
                std::thread::spawn(move || loop {
                    let mut todo = crew.todo.lock().unwrap();
                    let work = loop {
                        match todo.pop_front() { Some(w) => break w, None => todo = crew.come.wait(todo).unwrap() }
                    };
                    drop(todo);
                    work();
                });
            }
            crew
        })
    }

    /// some time soon, elsewhere
    pub fn later(work: impl FnOnce() + Send + 'static) {
        crew().todo.lock().unwrap().push_back(Box::new(work));
        crew().come.notify_one();
    }

    struct Shared {
        next: AtomicUsize,
        n: usize,
        /// how many are at it, and whether nobody may begin anymore
        busy: Mutex<(usize, bool)>,
        done: Condvar,
        act: *const (dyn Fn(usize) + Sync),
    }
    // `act` is only called between the entry in `busy` and the end of it, and `each` doesn't return before
    unsafe impl Send for Shared {}
    unsafe impl Sync for Shared {}
    impl Shared {
        fn go(&self) {
            loop {
                let k = self.next.fetch_add(1, Ordering::Relaxed);
                if k >= self.n {
                    return;
                }
                unsafe { (*self.act)(k) }
            }
        }
    }
    /// act(0), act(1) ... act(n-1) side by side; back when all are done
    pub fn each(n: usize, act: &(dyn Fn(usize) + Sync)) {
        let crew = crew();
        let act: *const (dyn Fn(usize) + Sync) = unsafe { std::mem::transmute(act) };
        let s = Arc::new(Shared { next: AtomicUsize::new(0), n, busy: Mutex::default(), done: Condvar::new(), act });
        {
            let mut todo = crew.todo.lock().unwrap();
            for _ in 1..n.min(crew.many + 1) {
                let s = s.clone();
                // before whatever waits: somebody stands here until it is done
                todo.push_front(Box::new(move || {
                    let mut busy = s.busy.lock().unwrap();
                    if busy.1 {
                        return;
                    }
                    busy.0 += 1;
                    drop(busy);
                    // a mistake in there ends the work, not this thread: whoever waits finds something missing
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.go()));
                    s.busy.lock().unwrap().0 -= 1;
                    s.done.notify_one();
                }));
            }
        }
        crew.come.notify_all();
        // also when `act` ends in a mistake here
        struct Wait(Arc<Shared>);
        impl Drop for Wait {
            fn drop(&mut self) {
                let mut busy = self.0.busy.lock().unwrap();
                busy.1 = true;
                while busy.0 > 0 {
                    busy = self.0.done.wait(busy).unwrap();
                }
            }
        }
        Wait(s).0.go();
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use threads::later;

/// may be done by another thread, where there are any
#[cfg(not(target_arch = "wasm32"))]
pub trait Goes: Send {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send> Goes for T {}
#[cfg(target_arch = "wasm32")]
pub trait Goes {}
#[cfg(target_arch = "wasm32")]
impl<T> Goes for T {}

/// something large isn't needed anymore: to give back its memory takes milliseconds, which a picture hasn't
pub fn away<T: Goes + 'static>(old: T) {
    #[cfg(not(target_arch = "wasm32"))]
    later(move || drop(old));
    #[cfg(target_arch = "wasm32")]
    drop(old);
}

/// the results of f(0), f(1) ... f(n-1), worked out side by side
#[cfg(not(target_arch = "wasm32"))]
pub fn all<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    if n > 1 {
        let out: Vec<std::sync::Mutex<Option<T>>> = (0..n).map(|_| Default::default()).collect();
        threads::each(n, &|k| *out[k].lock().unwrap() = Some(f(k)));
        return out.into_iter().map(|x| x.into_inner().unwrap().unwrap()).collect();
    }
    (0..n).map(f).collect()
}
/// ... in a page one after the other: what belongs to the graphics card can't leave its thread there
#[cfg(target_arch = "wasm32")]
pub fn all<T>(n: usize, f: impl Fn(usize) -> T) -> Vec<T> {
    (0..n).map(f).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn everything_is_done_once() {
        for n in [0, 1, 2, 100, 5000] {
            assert_eq!(super::all(n, |k| k * 2), (0..n).map(|k| k * 2).collect::<Vec<_>>());
        }
        // one inside the other
        let sums = super::all(20, |i| super::all(20, |k| i * k).iter().sum::<usize>());
        assert_eq!(sums, (0..20).map(|i| i * 190).collect::<Vec<_>>());
    }
}
