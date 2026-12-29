//! The objects of one kind that apps have handles for.
use crate::Handle;
use core::ptr;

/// A handle holds how many objects there were before, the kind, and the place in the
/// table. So no other object ever gets the same one.
pub struct Table<T, const N: usize> { kind: u8, made: usize, entries: [Option<(Handle, T)>; N] }
// SAFETY: A handle is only a number and never used as an address.
unsafe impl<T: Send, const N: usize> Send for Table<T, N> {}

impl<T, const N: usize> Table<T, N> {
    pub const fn new(kind: u8) -> Self { Self { kind, made: 0, entries: [const { None }; N] } }
    pub fn is_full(&self) -> bool { self.entries.iter().all(Option::is_some) }
    pub fn insert(&mut self, value: T) -> Option<Handle> {
        let index = self.entries.iter().position(Option::is_none)?;
        self.made = self.made.checked_add(1).filter(|made| *made <= usize::MAX >> 16)?;
        let handle = ptr::without_provenance_mut(self.made << 16 | usize::from(self.kind) << 8 | (index + 1));
        self.entries[index] = Some((handle, value));
        Some(handle)
    }
    fn entry(&mut self, handle: Handle) -> Option<&mut Option<(Handle, T)>> {
        self.entries.iter_mut().find(|entry| entry.as_ref().is_some_and(|(own, _)| *own == handle))
    }
    pub fn get(&mut self, handle: Handle) -> Option<&mut T> { self.entry(handle)?.as_mut().map(|(_, value)| value) }
    pub fn remove(&mut self, handle: Handle) -> Option<T> { self.entry(handle)?.take().map(|(_, value)| value) }
    /// Take out any one of them.
    pub fn pop(&mut self) -> Option<T> { self.entries.iter_mut().find_map(Option::take).map(|(_, value)| value) }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Handle, &mut T)> {
        self.entries.iter_mut().flatten().map(|(handle, value)| (*handle, value))
    }
}
