//! Names and types that are looked at again and again as a program is compiled, each kept once for as long as the compiler
//! runs: what refers to one is as big as an address or two, and copied without taking memory. (Each thread has a table of
//! its own of those it met, so none waits for another; one name met by two threads is there twice, and still the same name.)

use super::types::Ty;
use crate::fast::{HashMap, HashSet};
use std::cell::RefCell;

thread_local! {
    static NAMES: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::default());
    static TYPES: RefCell<HashSet<&'static Ty>> = RefCell::new(HashSet::default());
    static LISTS: RefCell<HashSet<&'static [Ty]>> = RefCell::new(HashSet::default());
}

/// A struct's, an enum's or a trait's name.
#[derive(Clone, Copy, Eq, Default)]
pub struct Name(&'static str);

impl Name {
    pub fn as_str(&self) -> &'static str {
        self.0
    }
}

impl From<&str> for Name {
    fn from(text: &str) -> Name {
        NAMES.with_borrow_mut(|names| {
            Name(names.get(text).copied().unwrap_or_else(|| {
                let text: &'static str = Box::leak(text.into());
                names.insert(text);
                text
            }))
        })
    }
}

impl From<String> for Name {
    fn from(text: String) -> Name {
        text.as_str().into()
    }
}

impl From<&String> for Name {
    fn from(text: &String) -> Name {
        text.as_str().into()
    }
}

impl From<&&str> for Name {
    fn from(text: &&str) -> Name {
        (*text).into()
    }
}

impl From<&Name> for Name {
    fn from(name: &Name) -> Name {
        *name
    }
}

impl From<Name> for String {
    fn from(name: Name) -> String {
        name.0.to_string()
    }
}

impl std::ops::Deref for Name {
    type Target = str;
    fn deref(&self) -> &str {
        self.0
    }
}

impl std::borrow::Borrow<str> for Name {
    fn borrow(&self) -> &str {
        self.0
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Name) -> bool {
        std::ptr::eq(self.0, other.0) || self.0 == other.0
    }
}

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for Name {
    fn eq(&self, other: &String) -> bool {
        self.0 == other
    }
}

impl PartialEq<Name> for String {
    fn eq(&self, other: &Name) -> bool {
        self == other.0
    }
}

impl PartialEq<Name> for str {
    fn eq(&self, other: &Name) -> bool {
        self == other.0
    }
}

impl PartialEq<Name> for &str {
    fn eq(&self, other: &Name) -> bool {
        *self == other.0
    }
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        self.0
    }
}

impl AsRef<std::path::Path> for Name {
    fn as_ref(&self) -> &std::path::Path {
        self.0.as_ref()
    }
}

impl PartialOrd for Name {
    fn partial_cmp(&self, other: &Name) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Name {
    fn cmp(&self, other: &Name) -> std::cmp::Ordering {
        self.0.cmp(other.0)
    }
}

impl std::hash::Hash for Name {
    fn hash<H: std::hash::Hasher>(&self, hasher: &mut H) {
        self.0.hash(hasher);
    }
}

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.pad(self.0)
    }
}

impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.0, f)
    }
}

/// What `map` has for the names `a` and `b`, which needn't be kept for it.
pub fn of_both<'m, V>(map: &'m HashMap<(Name, Name), V>, a: &str, b: &str) -> Option<&'m V> {
    // SAFETY: these two names are gone when this function ends: `get` only compares them with the map's own.
    let key = unsafe { (Name(std::mem::transmute::<&str, &'static str>(a)), Name(std::mem::transmute::<&str, &'static str>(b))) };
    map.get(&key)
}

/// `ty`, to be referred to.
pub fn kept(ty: Ty) -> &'static Ty {
    match ty {
        Ty::Unknown => &Ty::Unknown,
        Ty::Int => &Ty::Int,
        Ty::U8 => &Ty::U8,
        Ty::Char => &Ty::Char,
        Ty::Str => &Ty::Str,
        Ty::Float => &Ty::Float,
        Ty::I64 => &Ty::I64,
        Ty::U64 => &Ty::U64,
        Ty::Void => &Ty::Void,
        _ => TYPES.with_borrow_mut(|types| {
            types.get(&ty).copied().unwrap_or_else(|| {
                let ty: &'static Ty = Box::leak(Box::new(ty));
                types.insert(ty);
                ty
            })
        }),
    }
}

/// `types`, to be referred to.
pub fn kept_list(list: Vec<Ty>) -> &'static [Ty] {
    if list.is_empty() {
        return &[];
    }
    LISTS.with_borrow_mut(|lists| {
        lists.get(list.as_slice()).copied().unwrap_or_else(|| {
            let list: &'static [Ty] = Box::leak(list.into_boxed_slice());
            lists.insert(list);
            list
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_kept_once() {
        let (a, b) = (Name::from("Point"), Name::from("Point".to_string()));
        assert!(std::ptr::eq(a.as_str(), b.as_str()) && a == b && a == "Point" && a != Name::from("Points"));
        // (another thread's is another text, and the same name)
        let other = std::thread::spawn(|| Name::from("Point")).join().unwrap();
        assert!(!std::ptr::eq(a.as_str(), other.as_str()) && a == other);
        assert!(HashSet::from_iter([a]).contains(&other) && HashSet::from_iter([a]).contains("Point"));
        let list = Ty::Struct("List<int>".into());
        assert!(std::ptr::eq(kept(list), kept(list)) && *kept(list) == list);
        assert!(std::ptr::eq(kept_list(vec![Ty::Int, list]), kept_list(vec![Ty::Int, list])));
        assert_eq!(format!("{list:?} {:>7}|", a), "Struct(\"List<int>\")   Point|");
    }
}
