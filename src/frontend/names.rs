//! Names and types that are looked at again and again as a program is compiled, each kept once for as long as the compiler
//! runs: what refers to one is as big as an address or two, and copied without taking memory. (Each thread has a table of
//! its own of those it met, so none waits for another; one name met by two threads is there twice, and still the same name.)

use super::types::Ty;
use crate::fast::{HashMap, HashSet};
use std::cell::RefCell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

thread_local! {
    static NAMES: RefCell<HashSet<Name>> = RefCell::new(HashSet::default());
    static TYPES: RefCell<HashSet<&'static Ty>> = RefCell::new(HashSet::default());
    static LISTS: RefCell<HashSet<&'static [Ty]>> = RefCell::new(HashSet::default());
}

/// A name's text, and what a map finds it by, worked out once.
struct Text {
    hash: u64,
    text: &'static str,
    /// see `Name::kinds`
    kinds: AtomicU32,
    /// the struct of this name as a type, for what points to one (see `kept`)
    a_struct: OnceLock<&'static Ty>,
}

/// (in `Text::kinds`: they're worked out)
const KNOWN: u32 = 1 << 31;

impl Text {
    /// (as a `str` is hashed: its bytes, and then one that's in no text)
    fn of(text: &'static str) -> Text {
        let mut hash = crate::fast::Fast::default();
        std::hash::Hasher::write(&mut hash, text.as_bytes());
        Text { hash: hash.before(END), text, kinds: AtomicU32::new(0), a_struct: OnceLock::new() }
    }
}

/// What a `str`'s hash ends with.
const END: u64 = 0xff;
static NONE: Text = Text { hash: END, text: "", kinds: AtomicU32::new(0), a_struct: OnceLock::new() };

/// A struct's, an enum's or a trait's name.
#[derive(Clone, Copy)]
pub struct Name(&'static Text);

impl Name {
    pub fn as_str(&self) -> &'static str {
        self.0.text
    }

    /// Which of `count` tables (a power of two) the name is in, where names are spread over some.
    #[inline]
    pub fn part(&self, count: usize) -> usize {
        // (a map finds its place by other bits)
        (self.0.hash >> 48) as usize & (count - 1)
    }

    /// What `of` says of the name's text (31 bits), asked once: a program's words are looked through again and again (see
    /// `preprocess::Found`).
    pub fn kinds(&self, of: fn(&str) -> u32) -> u32 {
        let known = self.0.kinds.load(Ordering::Relaxed);
        if known != 0 {
            return known & !KNOWN;
        }
        let kinds = of(self.0.text);
        self.0.kinds.store(kinds | KNOWN, Ordering::Relaxed);
        kinds
    }
}

impl Default for Name {
    fn default() -> Name {
        Name(&NONE)
    }
}

impl From<&str> for Name {
    fn from(text: &str) -> Name {
        NAMES.with_borrow_mut(|names| {
            names.get(text).copied().unwrap_or_else(|| {
                let name = Name(Box::leak(Box::new(Text::of(Box::leak(text.into())))));
                names.insert(name);
                name
            })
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
        name.as_str().to_string()
    }
}

impl std::ops::Deref for Name {
    type Target = str;
    fn deref(&self) -> &str {
        self.0.text
    }
}

impl std::borrow::Borrow<str> for Name {
    fn borrow(&self) -> &str {
        self.0.text
    }
}

impl Eq for Name {}

impl PartialEq for Name {
    fn eq(&self, other: &Name) -> bool {
        std::ptr::eq(self.0, other.0) || self.0.hash == other.0.hash && self.0.text == other.0.text
    }
}

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.0.text == other
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        self.0.text == *other
    }
}

impl PartialEq<String> for Name {
    fn eq(&self, other: &String) -> bool {
        self.0.text == other
    }
}

impl PartialEq<Name> for String {
    fn eq(&self, other: &Name) -> bool {
        self == other.0.text
    }
}

impl PartialEq<Name> for str {
    fn eq(&self, other: &Name) -> bool {
        self == other.0.text
    }
}

impl PartialEq<Name> for &str {
    fn eq(&self, other: &Name) -> bool {
        *self == other.0.text
    }
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        self.0.text
    }
}

impl AsRef<std::path::Path> for Name {
    fn as_ref(&self) -> &std::path::Path {
        self.0.text.as_ref()
    }
}

impl PartialOrd for Name {
    fn partial_cmp(&self, other: &Name) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Name {
    fn cmp(&self, other: &Name) -> std::cmp::Ordering {
        self.0.text.cmp(other.0.text)
    }
}

impl std::hash::Hash for Name {
    fn hash<H: std::hash::Hasher>(&self, hasher: &mut H) {
        // (as its text is: a map of names is asked for a `str` too)
        hasher.write_u64(self.0.hash);
    }
}

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.pad(self.0.text)
    }
}

impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.0.text, f)
    }
}

/// What a map of names is asked for: a name, which is found by what's known of it already, or a text.
pub trait Named {
    fn text(&self) -> &str;
    fn found_in<'m, V>(&self, map: &'m HashMap<Name, V>) -> Option<&'m V>;
    /// The same of several maps, each name in the one `Name::part` says.
    fn found_in_part<'m, V>(&self, maps: &'m [HashMap<Name, V>]) -> Option<&'m V> {
        let text = self.text();
        // SAFETY: as in `of_both`: this name is gone when this function ends.
        let text = Text::of(unsafe { std::mem::transmute::<&str, &'static str>(text) });
        let name = Name(unsafe { std::mem::transmute::<&Text, &'static Text>(&text) });
        maps[name.part(maps.len())].get(&name)
    }
}

impl Named for Name {
    #[inline]
    fn text(&self) -> &str {
        self.0.text
    }
    #[inline]
    fn found_in<'m, V>(&self, map: &'m HashMap<Name, V>) -> Option<&'m V> {
        map.get(self)
    }
    #[inline]
    fn found_in_part<'m, V>(&self, maps: &'m [HashMap<Name, V>]) -> Option<&'m V> {
        maps[self.part(maps.len())].get(self)
    }
}

impl Named for str {
    #[inline]
    fn text(&self) -> &str {
        self
    }
    #[inline]
    fn found_in<'m, V>(&self, map: &'m HashMap<Name, V>) -> Option<&'m V> {
        map.get(self)
    }
}

impl Named for String {
    #[inline]
    fn text(&self) -> &str {
        self
    }
    #[inline]
    fn found_in<'m, V>(&self, map: &'m HashMap<Name, V>) -> Option<&'m V> {
        map.get(self.as_str())
    }
}

impl<T: Named + ?Sized> Named for &T {
    #[inline]
    fn text(&self) -> &str {
        (**self).text()
    }
    #[inline]
    fn found_in<'m, V>(&self, map: &'m HashMap<Name, V>) -> Option<&'m V> {
        (**self).found_in(map)
    }
    #[inline]
    fn found_in_part<'m, V>(&self, maps: &'m [HashMap<Name, V>]) -> Option<&'m V> {
        (**self).found_in_part(maps)
    }
}

/// What `map` has for the names `a` and `b`, which needn't be kept for it.
pub fn of_both<'m, V>(map: &'m HashMap<(Name, Name), V>, a: &str, b: &str) -> Option<&'m V> {
    // SAFETY: these two names are gone when this function ends: `get` only compares them with the map's own.
    let (a, b) = unsafe { (Text::of(std::mem::transmute::<&str, &'static str>(a)), Text::of(std::mem::transmute::<&str, &'static str>(b))) };
    let key = unsafe { (Name(std::mem::transmute::<&Text, &'static Text>(&a)), Name(std::mem::transmute::<&Text, &'static Text>(&b))) };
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
        Ty::F32 => &Ty::F32,
        Ty::I8 => &Ty::I8,
        Ty::Bool => &Ty::Bool,
        Ty::I16 => &Ty::I16,
        Ty::U16 => &Ty::U16,
        Ty::U32 => &Ty::U32,
        Ty::I128 => &Ty::I128,
        Ty::U128 => &Ty::U128,
        Ty::Struct(name) => name.0.a_struct.get_or_init(|| Box::leak(Box::new(ty))),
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

    /// A map of names finds one by its text, however long that is, and one of two names by both.
    #[test]
    fn a_name_is_found_by_its_text() {
        let texts: Vec<String> = (0..40).map(|n| "a longer name than most, of forty letters"[..n].to_string()).collect();
        let names: HashSet<Name> = texts.iter().map(Name::from).collect();
        assert!(texts.iter().all(|t| names.contains(t.as_str()) && names.get(t.as_str()).unwrap() == t) && names.len() == 40);
        assert!(names.contains(&Name::default()) && !names.contains("another"));
        let both: HashMap<(Name, Name), usize> = texts.iter().enumerate().map(|(i, t)| ((t.into(), texts[39 - i].as_str().into()), i)).collect();
        assert!((0..40).all(|i| of_both(&both, &texts[i], &texts[39 - i]) == Some(&i)) && of_both(&both, &texts[1], &texts[1]).is_none());
    }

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
