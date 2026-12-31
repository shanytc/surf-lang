//! What's found out about a function and holds until it's changed (how often each register is read, what's live where), kept
//! for the next pass that asks. No pass has to say that it changed something: a function's blocks and their order are
//! `Watched`, which can't be changed but through `deref_mut`, and that notes it.

use super::Func;
use std::cell::{Cell, RefCell};
use std::ops::{Deref, DerefMut};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

/// A value, and a number that no other value has had, nor this one before it was last changed (0: none's been asked for since).
#[derive(Clone, Default)]
pub(super) struct Watched<T> {
    it: T,
    since: Cell<u64>,
}

impl<T> Watched<T> {
    fn since(&self) -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if self.since.get() == 0 {
            self.since.set(NEXT.fetch_add(1, Ordering::Relaxed));
        }
        self.since.get()
    }
}

impl<T> From<T> for Watched<T> {
    fn from(it: T) -> Self {
        Watched { it, since: Cell::new(0) }
    }
}

impl<T> Deref for Watched<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.it
    }
}

impl<T> DerefMut for Watched<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.since.set(0);
        &mut self.it
    }
}

impl<T: IntoIterator> IntoIterator for Watched<T> {
    type Item = T::Item;
    type IntoIter = T::IntoIter;
    fn into_iter(self) -> T::IntoIter {
        self.it.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Watched<T>
where
    &'a T: IntoIterator,
{
    type Item = <&'a T as IntoIterator>::Item;
    type IntoIter = <&'a T as IntoIterator>::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        (&self.it).into_iter()
    }
}

impl<'a, T> IntoIterator for &'a mut Watched<T>
where
    &'a mut T: IntoIterator,
{
    type Item = <&'a mut T as IntoIterator>::Item;
    type IntoIter = <&'a mut T as IntoIterator>::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        (&mut **self).into_iter()
    }
}

/// How often each register is read, and written.
pub(super) type Counts = Rc<(Vec<u32>, Vec<u32>)>;

/// An answer, and what the function was when it was found: its blocks, their order, and how many registers there are.
type Answer<T> = RefCell<Option<([u64; 3], Rc<T>)>>;

/// What's kept of a function.
#[derive(Clone, Default)]
pub(super) struct Answers {
    pub counts: Answer<(Vec<u32>, Vec<u32>)>,
    pub live: Answer<Vec<super::Bits>>,
    pub faint: Answer<Vec<super::Bits>>,
}

/// The answer in `from`, if `f` is what it was then; else what `find` finds, kept there.
pub(super) fn kept<T: PartialEq>(f: &Func, from: impl Fn(&Answers) -> &Answer<T>, find: impl FnOnce() -> T) -> Rc<T> {
    let now = [f.blocks.since(), f.order.since(), f.wide.len() as u64];
    let was = from(&f.kept).borrow().clone();
    if let Some((then, answer)) = &was
        && *then == now
    {
        debug_assert!(**answer == find(), "internal error: a function was changed, and what was known of it kept");
        return answer.clone();
    }
    let answer = Rc::new(find());
    *from(&f.kept).borrow_mut() = Some((now, answer.clone()));
    answer
}
