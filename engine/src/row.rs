//! The numbers or points of a list. Copies share them. A list to which something is joined often only gets it written beside what is
//! there: `f(n) = join(new, f(n-1))`, or `L -> join(L, new)`, takes as long as it has new elements, not as long as the whole list.
use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::rc::Rc;

/// Places for `room` elements. Those from `used.0` to before `used.1` hold one, and are never written again: `Row`s look at them.
struct Store<T: Copy> {
    at: *mut T,
    room: usize,
    used: Cell<(usize, usize)>,
    /// made by joining: it is likely to grow again
    joined: bool,
}
impl<T: Copy> Store<T> {
    fn of(v: Vec<T>, joined: bool) -> Self {
        let mut v = ManuallyDrop::new(v);
        Store { at: v.as_mut_ptr(), room: v.capacity(), used: Cell::new((0, v.len())), joined }
    }
}
impl<T: Copy> Drop for Store<T> {
    fn drop(&mut self) {
        // SAFETY: at and room are those of the Vec it was made from; a T that is Copy needs no dropping
        drop(unsafe { Vec::from_raw_parts(self.at, 0, self.room) });
    }
}

pub struct Row<T: Copy> {
    all: Rc<Store<T>>,
    from: usize,
    to: usize,
}
impl<T: Copy> Row<T> {
    pub fn new(v: Vec<T>) -> Self {
        let to = v.len();
        Row { all: Rc::new(Store::of(v, false)), from: 0, to }
    }
    /// one behind the other
    pub fn joined(parts: &[Part<T>]) -> Self {
        let len = |p: &Part<T>| p.slice().len();
        let total: usize = parts.iter().map(len).sum();
        let Some(big) = (0..parts.len()).filter(|&i| matches!(parts[i], Part::Many(_))).max_by_key(|&i| len(&parts[i])) else {
            return Row::new(parts.iter().flat_map(|p| p.slice()).copied().collect());
        };
        let Part::Many(row) = &parts[big] else { unreachable!() };
        let before: usize = parts[..big].iter().map(len).sum();
        let after = total - before - row.len();
        if before + after == 0 {
            return row.clone();
        }
        let store = &row.all;
        let used = store.used.get();
        let fits = (before == 0 || row.from == used.0 && before <= row.from) && (after == 0 || row.to == used.1 && after <= store.room - row.to);
        let (store, from) = if fits && !row.is_empty() {
            store.used.set((if before > 0 { row.from - before } else { used.0 }, if after > 0 { row.to + after } else { used.1 }));
            (store.clone(), row.from - before)
        } else {
            // the second time there is room for more of the same
            let spare = if store.joined { total } else { 0 };
            let front = if before > 0 { spare } else { 0 };
            let store = Store::<T>::of(Vec::with_capacity(front + total + if after > 0 { spare } else { 0 }), true);
            store.used.set((front, front + total));
            // SAFETY: a new store, long enough
            unsafe { std::ptr::copy_nonoverlapping(row.as_ptr(), store.at.add(front + before), row.len()) };
            (Rc::new(store), front)
        };
        let mut at = from;
        for (i, p) in parts.iter().enumerate() {
            let p = p.slice();
            if i != big {
                // SAFETY: these places were outside `used` until now, so nobody looks at them, and they lie within the store
                unsafe { std::ptr::copy_nonoverlapping(p.as_ptr(), store.at.add(at), p.len()) };
            }
            at += p.len();
        }
        Row { all: store, from, to: from + total }
    }
    /// where it lies, and how long it is: no other one does as long as this one is there
    pub fn place(&self) -> [u64; 2] {
        [self.as_ptr() as u64, self.len() as u64]
    }
    pub fn same_place(&self, b: &Self) -> bool {
        Rc::ptr_eq(&self.all, &b.all) && (self.from, self.to) == (b.from, b.to)
    }
}
/// what is joined: one element, or those of a list
pub enum Part<T: Copy> {
    One(T),
    Many(Row<T>),
}
impl<T: Copy> Part<T> {
    fn slice(&self) -> &[T] {
        match self {
            Part::One(x) => std::slice::from_ref(x),
            Part::Many(l) => l,
        }
    }
}
impl<T: Copy> Deref for Row<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        // SAFETY: from..to lies in `used`, which only grows: written, and not written again
        unsafe { std::slice::from_raw_parts(self.all.at.add(self.from), self.to - self.from) }
    }
}
impl<T: Copy> Clone for Row<T> {
    fn clone(&self) -> Self {
        Row { all: self.all.clone(), from: self.from, to: self.to }
    }
}
impl<T: Copy> Default for Row<T> {
    fn default() -> Self {
        Row::new(vec![])
    }
}
impl<T: Copy + PartialEq> PartialEq for Row<T> {
    fn eq(&self, b: &Self) -> bool {
        self.same_place(b) || **self == **b
    }
}
impl<T: Copy + std::fmt::Debug> std::fmt::Debug for Row<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        (**self).fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::{Part, Row};

    /// against plain vectors: whatever is joined to whatever, no list changes afterwards
    #[test]
    fn joining_changes_no_other_list() {
        let mut x = 7u64;
        let mut some = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n as u64) as usize };
        for _ in 0..300 {
            let mut all = vec![(Row::new(vec![1u32, 2, 3]), vec![1u32, 2, 3]), (Row::default(), vec![])];
            for step in 0..60u32 {
                let (mut parts, mut plain) = (vec![], vec![]);
                for _ in 0..1 + some(3) {
                    if some(2) == 0 {
                        parts.push(Part::One(step));
                        plain.push(step);
                    } else {
                        let (row, vec) = &all[all.len() - 1 - some(all.len().min(4))];
                        if plain.len() + vec.len() > 5000 {
                            continue;
                        }
                        parts.push(Part::Many(row.clone()));
                        plain.extend(vec);
                    }
                }
                all.push((Row::joined(&parts), plain));
                if some(9) == 0 {
                    all.remove(some(all.len()));
                }
                assert!(all.iter().all(|(row, vec)| **row == vec[..]));
            }
        }
    }
}
