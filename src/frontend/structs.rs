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

use std::collections::HashMap;

use super::Type;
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
    pub name: String,
    /// [`Type::Infer`] for a field made by assigning to it in a constructor (Python's
    /// `self.x = x`): its type is worked out (see `Types`)
    pub ty: Type,
    pub span: Span,
    pub access: Access,
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<Field>,
    /// where its name is written
    pub span: Span,
    /// a new type made from another (Go's `type Meters float`): kept as a struct with one field
    /// (named [`NEWTYPE_FIELD`]) holding a value of that type
    pub newtype: Option<Type>,
}

/// The field holding a new type's value (a name no program can write).
pub const NEWTYPE_FIELD: &str = "0";

/// A method a trait asks for: its parameters after the receiver, and its result.
#[derive(Debug, Clone)]
pub struct MethodSig {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub returns: Type,
    pub span: Span,
    /// the IR function with its default body (Rust), which gets the trait view as `self`
    pub default: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TraitDef {
    pub name: String,
    pub fields: Vec<Field>,
    pub methods: Vec<MethodSig>,
    /// where its name is written
    pub span: Span,
    /// traits it includes (`trait A: B`, `interface A extends B`), with where each is named
    pub parents: Vec<(String, Span)>,
}

/// A method written for a struct: the IR function it is, and whether it takes the struct (`self`,
/// `this`); one that doesn't is called on the type (`Point::new()`, `Point.origin()`).
#[derive(Debug, Clone)]
pub struct Method {
    pub function: String,
    pub receiver: bool,
    pub span: Span,
    pub access: Access,
}

/// Every struct and trait of a program.
#[derive(Debug, Clone, Default)]
pub struct Defs {
    pub structs: Vec<StructDef>,
    pub traits: Vec<TraitDef>,
    /// (struct, method name) -> the method; a constructor is named `constructor`
    pub methods: HashMap<(String, String), Method>,
    /// (struct, trait, where it's said): `impl Shape for Circle`, `class Circle implements Shape`
    pub impls: Vec<(String, String, Span)>,
    /// the class each class is made from (`class Cpu extends Base`, `class Cpu : public Base`,
    /// `class Cpu(Base)`), with where that's said
    pub bases: HashMap<String, (String, Span)>,
    /// variables (IR names) that see values others own: `for x in a` (`a`'s values aren't cleaned
    /// up through `x`, see `lower`)
    pub borrowed: std::collections::HashSet<String>,
}

/// The method `Point(...)` and `new Point(...)` run when a struct has one (TypeScript's
/// `constructor`, Python's `__init__`, C++'s `Point(...)`).
pub const CONSTRUCTOR: &str = "constructor";

/// The method `delete p` runs before freeing what `p` points to (C++'s `~Point()`, Python's
/// `__del__`, Rust's `impl Drop for Point { fn drop(&mut self) ... }`).
pub const DESTRUCTOR: &str = "destructor";

impl Defs {
    pub fn strukt(&self, name: &str) -> Option<&StructDef> {
        self.structs.iter().find(|s| s.name == name)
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
        self.lineage(strukt).into_iter().find_map(|s| self.methods.get(&(s.to_string(), method.to_string())))
    }

    /// The class whose method `method` struct `strukt` has (see `method`).
    pub fn method_owner(&self, strukt: &str, method: &str) -> Option<String> {
        self.lineage(strukt).into_iter().find(|s| self.methods.contains_key(&(s.to_string(), method.to_string()))).map(str::to_string)
    }

    /// The class that declares field `field` of struct `strukt` (the first of those it's made from
    /// to have it: a class has the fields of the class it's made from, first).
    pub fn field_owner(&self, strukt: &str, field: &str) -> Option<String> {
        self.lineage(strukt).into_iter().rev().find(|s| self.strukt(s).is_some_and(|d| d.fields.iter().any(|f| f.name == field))).map(str::to_string)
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
    pub fn subclasses(&self, class: &str) -> Vec<String> {
        self.structs.iter().filter(|s| s.name != class && self.is_made_from(&s.name, class)).map(|s| s.name.clone()).collect()
    }

    /// Whether `strukt` is a class made from another or that others are made from: its values
    /// start with a hidden number saying which class they are (see `lower`), so a method called
    /// through a pointer or view runs the version of the class the value really is.
    pub fn is_polymorphic(&self, strukt: &str) -> bool {
        self.bases.contains_key(strukt) || self.bases.values().any(|(b, _)| b == strukt)
    }

    /// The names of struct `strukt`'s methods, with those of the classes it's made from (sorted).
    pub fn method_names(&self, strukt: &str) -> Vec<String> {
        let line = self.lineage(strukt);
        let mut names: Vec<String> = self.methods.keys().filter(|(s, _)| line.contains(&s.as_str())).map(|(_, m)| m.clone()).collect();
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
