//! Structs and traits as the parser reads them: their fields, methods, and the traits structs say
//! they implement. The type checker and `lower` work from these.
//!
//! Structs are written C's way (`struct P { int x; }`), Rust's (`struct P { x: int }`),
//! TypeScript's (`type P = { x: int }`) or as a `class`. Traits are Rust's `trait` or TypeScript's
//! `interface`: methods, fields (as TypeScript's interfaces have) and default methods (as Rust's
//! traits have). A struct fits a trait by having its fields and methods (as in TypeScript and Go),
//! or by saying so (`impl Shape for Circle`, `class Circle implements Shape`), which is checked.
//!
//! Methods are IR functions with names no program can write (they start with `__sf_`, see
//! [`method_function`]); a method that takes the struct (`self`, `this`) gets it as its first
//! parameter.

use crate::frontend::names::Name;
use crate::fast::HashMap;

use super::{Expr, Type};
use crate::diagnostics::Span;

/// Who can use a field or method: anyone (the default, also `pub`, `public`), only the struct's
/// own methods (`private`), or also those of structs made from it (`protected`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Access {
    #[default]
    Public,
    Protected,
    Private,
}

impl Access {
    /// The word for it: `public`, `protected` or `private`.
    pub fn word(self) -> &'static str {
        match self {
            Access::Public => "public",
            Access::Protected => "protected",
            Access::Private => "private",
        }
    }
}

/// A field of a struct or trait.
#[derive(Debug, Clone)]
pub struct Field {
    pub name: Name,
    /// [`Type::Infer`] for a field made by assigning to it in a constructor (Python's
    /// `self.x = x`): its type is worked out (see `Types`)
    pub ty: Type,
    pub span: Span,
    pub access: Access,
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: Name,
    pub fields: Vec<Field>,
    /// where its name is written
    pub span: Span,
    /// a new type made from another (Go's `type Meters float`): kept as a struct with one field
    /// (named [`NEWTYPE_FIELD`]) holding a value of that type
    pub newtype: Option<Type>,
}

/// One of an enum's values: its name, its number (counting up from 0, or what's written), the
/// text it stands for in an enum of strings (TypeScript's `Up = "UP"`), and the data it carries
/// (Rust's `Circle(float)`: fields named `0`, `1`, ...; `Rect { w: int, h: int }`: by name).
#[derive(Debug, Clone)]
pub struct Variant {
    pub name: Name,
    pub value: i64,
    pub text: Option<Name>,
    pub fields: Vec<Field>,
    /// its data is written with names (`Rect { w, h }`), not in order (`Circle(r)`)
    pub named: bool,
    pub span: Span,
}

/// An enum: a type whose values are one of its variants. Without data it's a number to the code
/// generators (`Type::Enum`); with data it's kept in memory as a struct is (`Type::Struct` of its
/// name): which variant it is (an int, the variant's number), then room for the biggest
/// variant's data (see `lower`).
#[derive(Debug, Clone)]
pub struct EnumDef {
    pub name: Name,
    pub variants: Vec<Variant>,
    pub span: Span,
}

impl EnumDef {
    pub fn has_data(&self) -> bool {
        self.variants.iter().any(|v| !v.fields.is_empty())
    }

    pub fn variant(&self, name: &str) -> Option<&Variant> {
        self.variants.iter().find(|v| v.name == name)
    }

    /// Whether its values stand for strings (`enum Dir { Up = "UP" }`, `type Dir = "up" | "down"`).
    pub fn of_strings(&self) -> bool {
        self.variants.iter().any(|v| v.text.is_some())
    }
}

/// The enum every optional type is one of (`Option<int>`: nothing, or an int), and its two
/// values. `None` alone (`null`, `nullptr`, `nil`) is also a pointer to nothing.
pub const OPTION: &str = "Option";
pub const NONE: &str = "None";
pub const SOME: &str = "Some";

/// The name of the field that reads what an optional holds (a value that isn't an optional, or
/// is a pointer, holds itself), as `Expr::Field` reads it: a name no program can write.
pub const VALUE: &str = "#value";

/// A function's name used as a value, as `Expr::Call` writes it: `#function("add")`. (Names no
/// program can write, here and below.)
pub const FUNCTION: &str = "#function";
/// A call of a value that's a function, as `Expr::Method` writes it: `f.#call(args)`.
pub const CALL_VALUE: &str = "#call";
/// A lambda, as `Expr::Call` writes it: `#closure("__sf_lambda3", n, total)`, the function made
/// of it and the variables of the function around it that it uses.
pub const CLOSURE: &str = "#closure";
/// A new place for a shared variable, as `Expr::Call` writes it: `#cell(sizeof(int))` (see `cells`).
pub const CELL: &str = "#cell";
/// What `defer` runs, as the parser writes it: `if #defer() { ... }`, which `lower` runs where
/// the block the `defer` is in ends, and nowhere else.
pub const DEFER: &str = "#defer";
/// The first parameter of a function made of a lambda: the lambda's own value, which holds what
/// it captured.
pub const ENV: &str = "__sf_env";

/// What a value of an enum with data starts with: which variant it is. (A name no program can write.)
pub const ENUM_TAG: &str = "#tag";

/// The name of field `field` of variant `variant` in an enum's value, as `Expr::Field` reads it
/// (`match` takes a variant's data out this way): a name no program can write.
pub fn variant_field(variant: &str, field: &str) -> String {
    format!("#{variant}.{field}")
}

/// The name of the field that says whether an enum's value is variant `variant`, as
/// `Expr::Field` reads it (a pattern's test): a name no program can write.
pub fn variant_test(variant: &str) -> String {
    format!("?{variant}")
}

/// The variant `name` tests for (see `variant_test`), if it's such a name.
pub fn variant_tested(name: &str) -> Option<&str> {
    name.strip_prefix('?')
}

/// The variant and field that `name` reads (see `variant_field`), if it's such a name.
pub fn variant_field_parts(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix('#')?.split_once('.')
}

/// The field holding a new type's value (a name no program can write).
pub const NEWTYPE_FIELD: &str = "0";

/// A method a trait asks for: its parameters after the receiver, and its result.
#[derive(Debug, Clone)]
pub struct MethodSig {
    pub name: Name,
    pub params: Vec<(Name, Type)>,
    pub returns: Type,
    pub span: Span,
    /// the IR function with its default body (Rust), which gets the trait view as `self`
    pub default: Option<Name>,
}

#[derive(Debug, Clone)]
pub struct TraitDef {
    pub name: Name,
    pub fields: Vec<Field>,
    pub methods: Vec<MethodSig>,
    /// where its name is written
    pub span: Span,
    /// traits it includes (`trait A: B`, `interface A extends B`), with where each is named
    pub parents: Vec<(Name, Span)>,
}

/// A method written for a struct: the IR function it is, and whether it takes the struct (`self`,
/// `this`); one that doesn't is called on the type (`Point::new()`, `Point.origin()`).
#[derive(Debug, Clone)]
pub struct Method {
    pub function: Name,
    pub receiver: bool,
    pub span: Span,
    pub access: Access,
}

/// Every struct and trait of a program.
#[derive(Debug, Clone, Default)]
pub struct Defs {
    /// whether the runtime's functions, known by `runtime::fact` alone, aren't among the program's yet, and whether it has
    /// the math's too (see `runtime::place`)
    pub runtime: Option<bool>,
    /// whether the program is one of C's (see `frontend::c`): what a variable starts with is what the program gives it
    pub c: bool,
    /// whether the program is for Windows (whose C library lacks some of C99, see `clib::missing`)
    pub windows: bool,
    /// the ints that never change (`const PLAIN: int = 4;`), by their IR names: each reads as its number
    pub numbers: crate::fast::HashMap<Name, i64>,
    /// the same for those declared `i64` or `u64` (its bits)
    pub wide_numbers: crate::fast::HashMap<Name, i64>,
    pub structs: Vec<StructDef>,
    pub traits: Vec<TraitDef>,
    pub enums: Vec<EnumDef>,
    /// the optional types the program uses (`Option<int>`: an enum of `None` and `Some(int)`),
    /// each made the first time it's named or a `Some(...)` of it is typed
    /// (shared by every copy of these definitions: the type checker's and `lower`'s see the same)
    pub optionals: std::sync::Arc<std::sync::RwLock<Vec<&'static EnumDef>>>,
    /// (struct, method name) -> the method; a constructor is named `constructor`
    pub methods: Methods,
    /// (struct, trait, where it's said): `impl Shape for Circle`, `class Circle implements Shape`
    pub impls: Vec<(Name, String, Span)>,
    /// the class each class is made from (`class Cpu extends Base`, `class Cpu : public Base`,
    /// `class Cpu(Base)`), with where that's said
    pub bases: HashMap<Name, (Name, Span)>,
    /// variables (IR names) that see values others own: `for x in a` (`a`'s values aren't cleaned
    /// up through `x`, see `lower`)
    pub borrowed: crate::fast::HashSet<Name>,
    /// variables that Rust would lend what they see (`for x in &xs`, `if let Some(x) = m.get(&k)`), and which hold the
    /// value itself here: `*x` is `x`, unless that's a pointer (see `Types::lent_value`)
    pub lent: crate::fast::HashSet<Name>,
    /// the lambdas written with Rust's `move`: the shared values they use (a list, a channel's
    /// `Sender`, ...) are theirs, the variables outside them no longer hold them (see `lower`)
    pub moving: crate::fast::HashSet<Name>,
    /// the text each float written in the code is written with, by its bits (`1.10`, which the
    /// float doesn't keep: a decimal made of it has its written digits, see
    /// `operators::float_as_decimal`); `None` where one number is written two ways
    pub float_texts: HashMap<u64, Option<Name>>,
    /// whether the program itself (not Surf's libraries) names C's `malloc`, `free` and the like
    /// (see `lower::new_in_blocks`)
    pub c_heap: bool,
    /// whether the program itself has a pointer to bytes, or calls a C function that changes what one points at: a
    /// text written in the code, which nothing else changes, may be written to then (see `common::data_section`)
    pub raw_bytes: bool,
    /// whether a `List`, `Map` or `Set` is one the program itself defines, not Surf's (see `lower::only_frees`)
    pub own_collections: bool,
    /// the generic structs the program makes a value of without its types (`BinaryHeap::new()`): how many types each
    /// takes, and what its methods say of them (see `Types::new_generic`)
    pub says: HashMap<Name, (usize, super::generics::Says)>,
    /// the parameters (IR names) that hold a lambda whose function is known, in the copies made for one (see `known`)
    pub known: HashMap<Name, Name>,
    /// whether the program has vectors, once that's been looked for (see `vectors::used`)
    pub vectors: Option<bool>,
}

/// The methods of a program's structs, by the struct's name and theirs. Those of Surf's libraries' that it seems to have
/// no use for aren't read: asking for one of them is remembered, and the program read again (see `libraries::Reading`).
#[derive(Debug, Clone, Default)]
pub struct Methods {
    all: HashMap<(Name, Name), Method>,
    pub reading: Option<std::sync::Arc<super::libraries::Reading>>,
}

impl Methods {
    /// Struct `strukt`'s method `name`.
    pub fn get(&self, strukt: &str, name: &str) -> Option<&Method> {
        let found = super::names::of_both(&self.all, strukt, name);
        if found.is_none()
            && let Some(reading) = &self.reading
        {
            reading.is_unread(strukt, name);
        }
        found
    }

    pub fn has(&self, strukt: &str, name: &str) -> bool {
        self.get(strukt, name).is_some()
    }

    /// Whether one of the methods of struct `strukt` that weren't read is `such`.
    pub fn has_unread(&self, strukt: &str, such: impl Fn(&str) -> bool) -> bool {
        self.reading.as_ref().is_some_and(|reading| reading.has_unread(strukt, such))
    }
}

impl std::ops::Deref for Methods {
    type Target = HashMap<(Name, Name), Method>;
    fn deref(&self) -> &Self::Target {
        &self.all
    }
}

impl std::ops::DerefMut for Methods {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.all
    }
}

/// How the name of a call that makes a generic struct's value starts, its types not written: `BinaryHeap::new()` is
/// `#new:BinaryHeap:new()`, of the type of where it goes, or of what's first put in it (see `Types::new_generic`).
pub const NEW: &str = "#new:";

/// The generic struct and the function of it that `name` (see `NEW`) stands for.
pub fn new_generic(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix(NEW)?.split_once(':')
}

/// The method `Point(...)` and `new Point(...)` run when a struct has one (TypeScript's
/// `constructor`, Python's `__init__`, C++'s `Point(...)`).
pub const CONSTRUCTOR: &str = "constructor";

/// The method `delete p` runs before freeing what `p` points to (C++'s `~Point()`, Python's
/// `__del__`, Rust's `impl Drop for Point { fn drop(&mut self) ... }`).
pub const DESTRUCTOR: &str = "destructor";

impl Defs {
    /// What's known of function `name`, if it's one of the runtime's that aren't among the program's yet.
    pub fn of_runtime(&self, name: &str) -> Option<super::runtime::Fact> {
        let math = self.runtime?;
        if super::runtime::is_runtime(name) { super::runtime::fact(name).filter(|fact| math || !fact.math) } else { None }
    }

    pub fn strukt(&self, name: &str) -> Option<&StructDef> {
        self.structs.iter().find(|s| s.name == name)
    }

    pub fn enum_def(&self, name: &str) -> Option<&EnumDef> {
        self.enums.iter().find(|e| e.name == name).or_else(|| self.optionals.read().unwrap().iter().copied().find(|e| e.name == name))
    }

    /// The name of the optional type of `inner` (`Option<int>`): the enum of `None` and
    /// `Some(inner)`, made now if the program hasn't used it yet. (An optional pointer is the
    /// pointer itself: null is its nothing. See `Types::optional_of`.)
    pub fn optional(&self, inner: &Type) -> String {
        let name = format!("{OPTION}<{}>", inner.name());
        if self.enum_def(&name).is_none() {
            let span = Span::at(0);
            let holds = Field { name: ("0").into(), ty: inner.clone(), span, access: Access::Public };
            let variant = |name: &str, value: i64, fields: Vec<Field>| Variant { name: name.into(), value, text: None, fields, named: false, span };
            let def = EnumDef { name: name.as_str().into(), variants: vec![variant(NONE, 0, Vec::new()), variant(SOME, 1, vec![holds])], span };
            self.optionals.write().unwrap().push(Box::leak(Box::new(def)));
        }
        name
    }

    /// What an optional type named `name` holds, if it's one.
    pub fn optional_inner(&self, name: &str) -> Option<Type> {
        if !name.starts_with("Option<") {
            return None;
        }
        self.optionals.read().unwrap().iter().find(|e| e.name == name).and_then(|e| e.variant(SOME)).and_then(|v| v.fields.first()).map(|f| f.ty.clone())
    }

    /// The type of field `field` of variant `variant` of enum `name` (see `variant_field`).
    pub fn variant_field_type(&self, name: &str, variant: &str, field: &str) -> Option<Type> {
        self.enum_def(name)?.variant(variant)?.fields.iter().find(|f| f.name == field).map(|f| f.ty.clone())
    }

    /// The type new type `name` is made from (Go's `type Meters float`), if it's one.
    pub fn newtype(&self, name: &str) -> Option<&Type> {
        self.strukt(name)?.newtype.as_ref()
    }

    pub fn trait_def(&self, name: &str) -> Option<&TraitDef> {
        self.traits.iter().find(|t| t.name == name)
    }

    /// The struct's number in a trait view (see `lower`): 1, 2, ... in order of declaration.
    pub fn struct_id(&self, name: &str) -> i64 {
        self.structs.iter().position(|s| s.name == name).map_or(0, |i| i as i64 + 1)
    }

    /// The type of field `field` of struct or trait `owner`.
    pub fn field_type(&self, owner: &str, field: &str) -> Option<Type> {
        let fields = match self.strukt(owner) {
            Some(s) => &s.fields,
            None => &self.trait_def(owner)?.fields,
        };
        fields.iter().find(|f| f.name == field).map(|f| f.ty.clone())
    }

    /// Field `field` of struct `owner`, if it has one.
    pub fn field(&self, owner: &str, field: &str) -> Option<&Field> {
        self.strukt(owner)?.fields.iter().find(|f| f.name == field)
    }

    /// The method `method` of struct `strukt`: its own, or the one of the nearest class it's made
    /// from that has one.
    pub fn method(&self, strukt: &str, method: &str) -> Option<&Method> {
        if self.bases.is_empty() {
            return self.methods.get(strukt, method);
        }
        self.lineage(strukt).into_iter().find_map(|s| self.methods.get(s, method))
    }

    /// The class whose method `method` struct `strukt` has (see `method`).
    pub fn method_owner(&self, strukt: &str, method: &str) -> Option<Name> {
        self.lineage(strukt).into_iter().find(|s| self.methods.has(s, method)).map(str::to_string).map(Name::from)
    }

    /// The class that declares field `field` of struct `strukt` (the first of those it's made from
    /// to have it: a class has the fields of the class it's made from, first).
    pub fn field_owner(&self, strukt: &str, field: &str) -> Option<Name> {
        self.lineage(strukt).into_iter().rev().find(|s| self.strukt(s).is_some_and(|d| d.fields.iter().any(|f| f.name == field))).map(str::to_string).map(Name::from)
    }

    /// `strukt`, then the class it's made from, then that one's, ...
    pub fn lineage<'a>(&'a self, strukt: &'a str) -> Vec<&'a str> {
        let mut line = vec![strukt];
        let mut at = strukt;
        while let Some((base, _)) = self.bases.get(at) {
            if line.contains(&base.as_str()) {
                break; // (a cycle, reported elsewhere)
            }
            line.push(base);
            at = base;
        }
        line
    }

    /// The classes made from `class`, directly or not, in the order they're declared.
    pub fn subclasses(&self, class: &str) -> Vec<Name> {
        self.structs.iter().filter(|s| s.name != class && self.is_made_from(&s.name, class)).map(|s| s.name.clone()).collect()
    }

    /// Whether `strukt` is a class made from another or that others are made from: its values
    /// start with a hidden number saying which class they are (see `lower`), so a method called
    /// through a pointer or view runs the version of the class the value really is.
    pub fn is_polymorphic(&self, strukt: &str) -> bool {
        self.bases.contains_key(strukt) || self.bases.values().any(|(b, _)| b == strukt)
    }

    /// The names of struct `strukt`'s methods, with those of the classes it's made from (sorted).
    pub fn method_names(&self, strukt: &str) -> Vec<Name> {
        let line = self.lineage(strukt);
        let mut names: Vec<Name> = self.methods.keys().filter(|(s, _)| line.contains(&s.as_str())).map(|(_, m)| m.clone()).collect();
        names.sort();
        names.dedup();
        names
    }

    /// Whether class `strukt` is made from `base`, directly or through others.
    pub fn is_made_from(&self, strukt: &str, base: &str) -> bool {
        let mut at = strukt;
        for _ in 0..self.structs.len() {
            match self.bases.get(at) {
                Some((b, _)) if b == base => return true,
                Some((b, _)) => at = b,
                None => return false,
            }
        }
        false
    }

    /// Whether struct `strukt` says it implements `interface`.
    pub fn says_implements(&self, strukt: &str, interface: &str) -> bool {
        self.impls.iter().any(|(s, t, _)| s == strukt && t == interface)
    }

    /// The default method `method` a struct gets from a trait it says it implements (as in Rust):
    /// the trait and the method's signature.
    pub fn inherited(&self, strukt: &str, method: &str) -> Option<(&TraitDef, &MethodSig)> {
        self.impls.iter().filter(|(s, _, _)| s == strukt).find_map(|(_, t, _)| {
            let t = self.trait_def(t)?;
            let m = t.methods.iter().find(|m| m.name == method && m.default.is_some())?;
            Some((t, m))
        })
    }
}

/// The IR name of method `method` of struct `owner`.
pub fn method_function(owner: &str, method: &str) -> String {
    format!("__sf_m{}{owner}_{method}", owner.len())
}

/// The IR name of trait `interface`'s default body for `method`.
pub fn default_function(interface: &str, method: &str) -> String {
    format!("__sf_d{}{interface}_{method}", interface.len())
}

/// The IR name of the function that finds and calls `method` for whichever struct a view of
/// `interface` sees (made by `lower`).
pub fn dispatch_function(interface: &str, method: &str) -> String {
    format!("__sf_t{}{interface}_{method}", interface.len())
}

/// The IR name of the function giving the address of field `field` in whichever struct a view of
/// `interface` sees (made by `lower`).
pub fn field_function(interface: &str, field: &str) -> String {
    format!("__sf_f{}{interface}_{field}", interface.len())
}

/// The IR name of the function comparing two `strukt`s field by field (made by `lower`).
pub fn equal_function(strukt: &str) -> String {
    format!("__sf_e{}{strukt}", strukt.len())
}

/// A function's name as the program writes it: `Point.area` for a method.
pub fn display_name(function: &str) -> String {
    match owner_and_name(function, &['m', 'd']) {
        Some((owner, method)) => format!("{owner}.{method}"),
        None => function.to_string(),
    }
}

/// The struct and method an IR name of [`method_function`] stands for.
pub fn method_parts(function: &str) -> Option<(&str, &str)> {
    owner_and_name(function, &['m'])
}

/// The owner and name in a generated function name (`__sf_<tag><len><owner>_<name>`) with one of
/// the tags `tags`.
fn owner_and_name<'a>(function: &'a str, tags: &[char]) -> Option<(&'a str, &'a str)> {
    let rest = function.strip_prefix("__sf_")?;
    let tag = rest.chars().next()?;
    if !tags.contains(&tag) {
        return None;
    }
    let digits = rest[1..].chars().take_while(char::is_ascii_digit).count();
    let len: usize = rest[1..1 + digits].parse().ok()?;
    let after = &rest[1 + digits..];
    let owner = after.get(..len)?;
    let name = after.get(len..)?.strip_prefix('_')?;
    Some((owner, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn method_names_read_back() {
        assert_eq!(display_name(&method_function("Point", "len")), "Point.len");
        assert_eq!(display_name(&method_function("A_b", "c_d")), "A_b.c_d");
        assert_eq!(display_name(&default_function("Shape", "describe")), "Shape.describe");
        assert_eq!(display_name("main"), "main");
        assert_eq!(display_name("__sf_fabs"), "__sf_fabs");
        // structs with underscores can't make the same name
        assert_ne!(method_function("A_b", "c"), method_function("A", "b_c"));
    }
}

/// The value a list is filled with, if `e` makes one so (`vec![value; n]`, see `lists.sf`).
pub fn filled_with(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::At { expr, .. } => filled_with(expr),
        Expr::Call { name, args } if name.starts_with("list_filled<") => args.first(),
        _ => None,
    }
}
