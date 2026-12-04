//! Structs and traits turned into what the code generators already know: stack bytes, pointers,
//! calls and generated functions.
//!
//! - A struct (or trait view) is kept in memory, and a value of that type is its address: a local
//!   is an area of the stack (`Type::Array` of bytes), zeroed where it's declared; a field is a
//!   load or store at the field's offset; copying one (`q = p`) calls `__sf_copy`.
//! - A function taking a struct gets the address of a copy the caller makes (a method gets the
//!   struct itself as `self`); one returning a struct gets the address to write it to as an extra,
//!   last parameter, and returns it.
//! - `Point { x: 1 }` (and the other ways of writing one) calls a generated function that zeroes
//!   a temporary area and sets the fields given; `Point(...)` calls the constructor if there is one.
//! - A trait view is two values: where the struct is, and which struct it is (its number, see
//!   `Defs::struct_id`). Calling a trait's method calls a generated function that compares the
//!   number with each struct fitting the trait and calls that struct's method (or the trait's
//!   default one); a trait's field is found the same way.
//! - `p == q` calls a generated function comparing each field; `print(p)` shows each field, as
//!   Rust's `{:?}` does: `Point { x: 1, y: 2 }`.
//! - A new type (Go's `type Meters float`) is a struct with one field holding its value:
//!   arithmetic, comparisons and conversions work on that value (the result of arithmetic is a
//!   new one), a number written in the code becomes one, and `print` shows the value.
//!
//! Layouts are C's: each field at the next offset that's a multiple of its alignment (its size;
//! a `float` is 8-byte aligned on every target), the struct's size a multiple of its largest
//! alignment. A trait view is a pointer, then the struct's number (an int).

use std::collections::{HashMap, HashSet};

use super::format::{self, Hole, Piece};
use super::structs::{self, Defs, CONSTRUCTOR};
use super::typecheck::fit_problems;
use super::types::{MethodTarget, Ty, Types};
use super::{Expr, IRNode, Literal, Local, PrintArg, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;

/// Function name -> (parameters, return type).
pub type Functions = HashMap<String, (Vec<(String, Type)>, Type)>;

/// The runtime's functions this uses (see `runtime.sf`).
const COPY: &str = "__sf_copy";
const ZERO: &str = "__sf_zero";
const VIEW: &str = "__sf_view";
const VIEW_EQUAL: &str = "__sf_view_eq";

/// Lower the structs and traits of program `nodes` (with structs and traits `defs`) for a target
/// whose pointers take `pointer` bytes; returns the program and its functions' signatures.
pub fn lower(nodes: Vec<IRNode>, functions: &Functions, defs: &Defs, pointer: i64) -> (Vec<IRNode>, Functions) {
    let _ = functions;
    let types = Types::infer_with(&nodes, HashMap::new(), defs);
    let mut l = Lowering {
        defs,
        types: &types,
        pointer,
        layouts: HashMap::new(),
        generated: Vec::new(),
        made: HashSet::new(),
        literals: HashMap::new(),
        fitting: HashMap::new(),
        func: String::new(),
        temps: Vec::new(),
        pointer_params: HashSet::new(),
        sret: None,
        returns: Ty::Void,
    };
    let mut out = Vec::new();
    for n in &nodes {
        if let IRNode::Function { name, params, return_type, body } = n {
            out.push(l.function(name, params, return_type, body));
        }
    }
    out.append(&mut l.generated);
    let functions = out
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, params, return_type, .. } => Some((name.clone(), (params.clone(), return_type.clone()))),
            _ => None,
        })
        .collect();
    (out, functions)
}

/// Where each field of a struct is, and its size and alignment.
#[derive(Debug, Clone)]
struct Layout {
    size: i64,
    align: i64,
    offsets: HashMap<String, i64>,
}

/// What a struct literal's function is made from: the struct, and the field set by each argument.
type LiteralKey = (String, Vec<usize>);

/// A piece of a `print` being put together (see `Lowering::print`).
#[derive(Debug, Clone)]
enum Seg {
    Text(String),
    /// a placeholder (as written, `{}` or `{:.2}`) and its value
    Hole(String, Expr),
    /// the struct a trait view (at this address) sees, which is known only while running
    View(Expr, String),
}

struct Lowering<'a> {
    defs: &'a Defs,
    types: &'a Types,
    pointer: i64,
    layouts: HashMap<String, Layout>,
    /// functions made along the way
    generated: Vec<IRNode>,
    made: HashSet<String>,
    literals: HashMap<LiteralKey, String>,
    /// the structs that fit each trait
    fitting: HashMap<String, Vec<String>>,
    // the function being lowered:
    func: String,
    /// hidden variables: areas for temporary structs, and values `print` keeps
    temps: Vec<Local>,
    /// parameters that hold a struct's address (structs passed by value, and `self`)
    pointer_params: HashSet<String>,
    /// the parameter holding where a returned struct goes
    sret: Option<String>,
    /// what the function returns
    returns: Ty,
}

fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

fn call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call { name: name.to_string(), args }
}

fn bin(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Box::new(left), op, right: Box::new(right) }
}

fn deref(e: Expr) -> Expr {
    Expr::Unary { op: Token::Star, expr: Box::new(e) }
}

fn address_of(e: Expr) -> Expr {
    Expr::Unary { op: Token::Ampersand, expr: Box::new(e) }
}

fn cast(e: Expr, ty: Type) -> Expr {
    Expr::Cast { expr: Box::new(e), ty }
}

fn pointer_to(ty: Type) -> Type {
    Type::Pointer(Box::new(ty))
}

fn bytes() -> Type {
    pointer_to(Type::U8)
}

/// `e` as a statement: a call, or an expression whose value isn't used.
fn statement(e: Expr) -> IRNode {
    match e {
        Expr::Call { name, args } => IRNode::Call { name, args },
        other => IRNode::Eval(other),
    }
}

/// The IR name of parameter `param` of function `func`.
fn param_var(func: &str, param: &str) -> String {
    format!("{func}_{param}{VAR_NAME_EXTENSION}")
}

/// Whether a value of type `t` is or points to a struct or view.
fn mentions_record(t: &Ty) -> bool {
    match t {
        Ty::Ptr(inner) => mentions_record(inner),
        t => t.is_record(),
    }
}

/// `{` and `}` written as themselves in a `{}` format.
fn escape_braces(text: &str) -> String {
    text.replace('{', "{{").replace('}', "}}")
}

impl Lowering<'_> {
    // ---------------------------------------------------------------- layouts and types

    fn layout(&mut self, strukt: &str) -> Layout {
        if let Some(layout) = self.layouts.get(strukt) {
            return layout.clone();
        }
        let def = self.defs.strukt(strukt).unwrap_or_else(|| panic!("no struct `{strukt}`")).clone();
        let (mut offset, mut align) = (0, 1);
        let mut offsets = HashMap::new();
        for f in &def.fields {
            let (size, a) = self.size_align(&f.ty);
            offset = (offset + a - 1) / a * a;
            offsets.insert(f.name.clone(), offset);
            offset += size;
            align = align.max(a);
        }
        // (an empty struct takes a byte, as in C++, so pointers to them step)
        let size = ((offset + align - 1) / align * align).max(1);
        let layout = Layout { size, align, offsets };
        self.layouts.insert(strukt.to_string(), layout.clone());
        layout
    }

    fn size_align(&mut self, ty: &Type) -> (i64, i64) {
        match ty {
            Type::Int | Type::Char | Type::F32 => (4, 4),
            Type::I8 | Type::U8 => (1, 1),
            Type::Float => (8, 8),
            Type::String | Type::Pointer(_) => (self.pointer, self.pointer),
            Type::Struct(s) => {
                let layout = self.layout(s);
                (layout.size, layout.align)
            }
            Type::Trait(_) => (2 * self.pointer, self.pointer),
            Type::Array(inner, n) => {
                let (size, align) = self.size_align(inner);
                (size * *n as i64, align)
            }
            Type::Void | Type::Infer | Type::Auto => (4, 4),
        }
    }

    /// The bytes of a struct or view of type `t`.
    fn size(&mut self, t: &Ty) -> i64 {
        self.size_align(&t.declared()).0
    }

    /// The area (bytes) a struct or view of type `t` takes.
    fn area(&mut self, t: &Ty) -> Type {
        Type::Array(Box::new(Type::U8), self.size(t) as usize)
    }

    /// Type `ty` as code generation sees it: structs and views are areas.
    fn lower_type(&mut self, ty: &Type) -> Type {
        match ty {
            Type::Struct(_) | Type::Trait(_) => {
                let t = Ty::from_declared(ty);
                self.area(&t)
            }
            Type::Pointer(inner) => pointer_to(self.lower_type(inner)),
            other => other.clone(),
        }
    }

    /// Where field `field` is in struct `strukt`.
    fn offset(&mut self, strukt: &str, field: &str) -> i64 {
        self.layout(strukt).offsets[field]
    }

    /// The address of a field `offset` bytes into the struct at `base`, as a pointer to `ty`.
    fn at_offset(&mut self, base: Expr, offset: i64, ty: &Type) -> Expr {
        let ty = self.lower_type(ty);
        let base = cast(base, bytes());
        let moved = if offset == 0 { base } else { bin(base, Token::Plus, int(offset)) };
        cast(moved, pointer_to(ty))
    }

    /// The struct a view (at `view`) sees.
    fn view_data(&self, view: Expr) -> Expr {
        deref(cast(view, pointer_to(bytes())))
    }

    /// The number of the struct a view (at `view`) sees.
    fn view_id(&self, view: Expr) -> Expr {
        deref(cast(bin(cast(view, bytes()), Token::Plus, int(self.pointer)), pointer_to(Type::Int)))
    }

    /// The type new type `t` is made from, if it's one.
    fn newtype(&self, t: &Ty) -> Option<Type> {
        match t {
            Ty::Struct(name) => self.defs.newtype(name).cloned(),
            _ => None,
        }
    }

    /// The value `e` is, or holds if it's a new type.
    fn unwrap(&mut self, e: &Expr) -> Expr {
        let ty = self.types.of(e);
        let lowered = self.expr(e);
        match self.newtype(&ty) {
            Some(base) => self.value_at(lowered, &base),
            None => lowered,
        }
    }

    /// The value of type `base` held by the new type at `at` (lowered).
    fn value_at(&mut self, at: Expr, base: &Type) -> Expr {
        let lowered = self.lower_type(base);
        deref(cast(at, pointer_to(lowered)))
    }

    /// A new `newtype` holding `value` (lowered).
    fn wrap(&mut self, newtype: &str, value: Expr) -> Expr {
        let target = self.temp_record(&Ty::Struct(newtype.to_string()));
        let function = self.literal_function(newtype, &[0]);
        call(&function, vec![target, value])
    }

    /// The structs that fit trait `interface`, in the order they're declared.
    fn fitting(&mut self, interface: &str) -> Vec<String> {
        if let Some(found) = self.fitting.get(interface) {
            return found.clone();
        }
        let found: Vec<String> = self
            .defs
            .structs
            .iter()
            .filter(|s| fit_problems(self.defs, self.types, &s.name, interface).is_empty())
            .map(|s| s.name.clone())
            .collect();
        self.fitting.insert(interface.to_string(), found.clone());
        found
    }

    // ---------------------------------------------------------------- functions and statements

    fn function(&mut self, name: &str, params: &[(String, Type)], return_type: &Type, body: &[IRNode]) -> IRNode {
        self.func = name.to_string();
        self.temps.clear();
        self.pointer_params.clear();
        self.sret = None;
        let mut lowered = Vec::new();
        for (param, declared) in params {
            let var = param_var(name, param);
            let ty = self.types.var(&var);
            if ty.is_record() {
                self.pointer_params.insert(var);
                lowered.push((param.clone(), pointer_to(self.area(&ty))));
            } else if mentions_record(&ty) {
                lowered.push((param.clone(), self.lower_type(&ty.declared())));
            } else {
                lowered.push((param.clone(), declared.clone()));
            }
        }
        self.returns = self.types.returns(name);
        let returns = if self.returns.is_record() {
            let area = pointer_to(self.area(&self.returns.clone()));
            lowered.push(("__sf_ret".to_string(), area.clone()));
            self.sret = Some(param_var(name, "__sf_ret"));
            area
        } else if mentions_record(&self.returns) {
            self.lower_type(&self.returns.declared())
        } else {
            return_type.clone()
        };
        let mut body = self.block(body);
        if !self.temps.is_empty() {
            body.insert(0, IRNode::VarDecl(std::mem::take(&mut self.temps)));
        }
        IRNode::Function { name: name.to_string(), params: lowered, return_type: returns, body }
    }

    /// A hidden variable of type `ty` in the current function.
    fn temp(&mut self, ty: Type) -> String {
        let name = format!("{}_.t{}{VAR_NAME_EXTENSION}", self.func, self.temps.len() + 1);
        self.temps.push(Local { name: name.clone(), ty, init: None });
        name
    }

    /// The address of a new temporary struct (or view) of type `t`.
    fn temp_record(&mut self, t: &Ty) -> Expr {
        let area = self.area(t);
        address_of(Expr::Variable(self.temp(area)))
    }

    fn block(&mut self, stmts: &[IRNode]) -> Vec<IRNode> {
        let mut out = Vec::new();
        for s in stmts {
            self.stmt(s, &mut out);
        }
        out
    }

    fn stmt(&mut self, s: &IRNode, out: &mut Vec<IRNode>) {
        match s {
            IRNode::VarDecl(locals) => {
                let mut zeroes = Vec::new();
                let mut lowered = Vec::new();
                for local in locals {
                    let ty = self.types.var(&local.name);
                    if ty.is_record() {
                        let size = self.size(&ty);
                        lowered.push(Local { name: local.name.clone(), ty: self.area(&ty), init: None });
                        let at = address_of(Expr::Variable(local.name.clone()));
                        zeroes.push(IRNode::Call { name: ZERO.to_string(), args: vec![at.clone(), int(size)] });
                        // `let m: Meters = 2.5;`: a new type's value written in the code
                        if let (Some(base), Some(init)) = (self.newtype(&ty), &local.init) {
                            let place = self.value_at(at, &base);
                            zeroes.push(IRNode::Store { dst: place, value: Expr::Literal(init.clone()) });
                        }
                    } else if mentions_record(&ty) {
                        lowered.push(Local { ty: self.lower_type(&ty.declared()), ..local.clone() });
                    } else {
                        lowered.push(local.clone());
                    }
                }
                out.push(IRNode::VarDecl(lowered));
                out.extend(zeroes);
            }
            IRNode::Assign { name, value } => {
                let ty = self.types.var(name);
                if ty.is_record() {
                    let value = self.value_into(value, &ty);
                    let size = self.size(&ty);
                    out.push(IRNode::Call { name: COPY.to_string(), args: vec![self.var_address(name), value, int(size)] });
                } else {
                    out.push(IRNode::Assign { name: name.clone(), value: self.expr(value) });
                }
            }
            IRNode::Store { dst, value } => {
                let ty = self.types.of(dst);
                if ty.is_record() {
                    let value = self.value_into(value, &ty);
                    let place = self.address(dst);
                    let size = self.size(&ty);
                    out.push(IRNode::Call { name: COPY.to_string(), args: vec![place, value, int(size)] });
                } else {
                    let value = self.expr(value);
                    out.push(IRNode::Store { dst: self.place(dst), value });
                }
            }
            IRNode::Print { args } => self.print(args, out),
            IRNode::Call { name, args } => {
                let e = self.call(name, args);
                out.push(statement(e));
            }
            IRNode::Eval(e) => {
                let e = self.expr(e);
                out.push(statement(e));
            }
            IRNode::Return(Some(e)) => match self.sret.clone() {
                Some(ret) => {
                    let returns = self.returns.clone();
                    let value = self.value_into(e, &returns);
                    let size = self.size(&returns);
                    out.push(IRNode::Return(Some(call(COPY, vec![Expr::Variable(ret), value, int(size)]))));
                }
                None => {
                    let returns = self.returns.clone();
                    let value = self.value_into(e, &returns);
                    out.push(IRNode::Return(Some(value)));
                }
            },
            IRNode::If { cond, then_branch, else_branch } => {
                let cond = self.expr(cond);
                let then_branch = self.block(then_branch);
                let else_branch = else_branch.as_ref().map(|b| self.block(b));
                out.push(IRNode::If { cond, then_branch, else_branch });
            }
            IRNode::Loop { cond, body, step } => {
                let cond = cond.as_ref().map(|c| self.expr(c));
                let body = self.block(body);
                let step = self.block(step);
                out.push(IRNode::Loop { cond, body, step });
            }
            other => out.push(other.clone()),
        }
    }

    /// The address of variable `var`, a struct or view.
    fn var_address(&self, var: &str) -> Expr {
        if self.pointer_params.contains(var) { Expr::Variable(var.to_string()) } else { address_of(Expr::Variable(var.to_string())) }
    }

    /// The address of place `place` (a variable, `*p`, `a[i]` or a field) holding a struct.
    fn address(&mut self, place: &Expr) -> Expr {
        match place {
            Expr::Variable(v) => self.var_address(v),
            Expr::Unary { op: Token::Star, expr } => self.expr(expr),
            Expr::Field { base, field } => self.field_address(base, field),
            other => self.expr(other),
        }
    }

    /// Place `place` (`*p`, `a[i]`, a field) holding something other than a struct, to store to.
    fn place(&mut self, place: &Expr) -> Expr {
        match place {
            Expr::Unary { op: Token::Star, expr } => deref(self.expr(expr)),
            Expr::Field { base, field } => deref(self.field_address(base, field)),
            other => self.expr(other),
        }
    }

    // ---------------------------------------------------------------- expressions

    /// `e` lowered; a struct (or view) is its address.
    fn expr(&mut self, e: &Expr) -> Expr {
        let ty = self.types.of(e);
        if let Some(lowered) = self.newtype_expr(e, &ty) {
            return lowered;
        }
        match e {
            Expr::Variable(v) if ty.is_record() => self.var_address(v),
            Expr::Field { base, field } => {
                let at = self.field_address(base, field);
                if ty.is_record() { at } else { deref(at) }
            }
            Expr::Method { receiver, method, args } => self.method(receiver, method, args),
            Expr::StructLit { name: Some(name), fields, call, .. } => self.literal(name, fields, *call),
            Expr::StructLit { name: None, .. } => panic!("a struct literal without a type reached `lower`"),
            Expr::Call { name, args } => self.call(name, args),
            Expr::Unary { op: Token::Star, expr } if ty.is_record() => self.expr(expr),
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                // a struct's value is its address already
                inner if self.types.of(inner).is_record() => self.expr(inner),
                Expr::Field { base, field } => self.field_address(base, field),
                inner => address_of(self.expr(inner)),
            },
            Expr::Binary { left, op: op @ (Token::EqualEqual | Token::BangEqual), right } if self.types.of(left).is_record() => {
                let lt = self.types.of(left);
                let (a, b) = (self.expr(left), self.expr(right));
                let equal = match &lt {
                    Ty::Struct(s) => {
                        let f = self.equal_function(s);
                        call(&f, vec![a, b])
                    }
                    _ => call(VIEW_EQUAL, vec![a, b]),
                };
                if *op == Token::EqualEqual { equal } else { bin(equal, Token::EqualEqual, int(0)) }
            }
            Expr::Binary { left, op, right } => bin(self.expr(left), op.clone(), self.expr(right)),
            Expr::Unary { op, expr } => Expr::Unary { op: op.clone(), expr: Box::new(self.expr(expr)) },
            Expr::Cast { expr, ty } => {
                let ty = self.lower_type(ty);
                cast(self.expr(expr), ty)
            }
            Expr::At { expr, at } => Expr::At { expr: Box::new(self.expr(expr)), at: at.clone() },
            Expr::Ternary { cond, then, otherwise } => Expr::Ternary {
                cond: Box::new(self.expr(cond)),
                then: Box::new(self.expr(then)),
                otherwise: Box::new(self.expr(otherwise)),
            },
            Expr::Chain { operands, ops } => Expr::Chain { operands: operands.iter().map(|o| self.expr(o)).collect(), ops: ops.clone() },
            Expr::Sizeof(t) => Expr::Sizeof(self.lower_type(t)),
            Expr::Literal(_) | Expr::Variable(_) => e.clone(),
        }
    }

    /// `e` (of type `ty`) lowered, if it's arithmetic, a comparison or a conversion with a new type.
    fn newtype_expr(&mut self, e: &Expr, ty: &Ty) -> Option<Expr> {
        let is_newtype = |l: &Self, e: &Expr| l.newtype(&l.types.of(e)).is_some();
        let name = |t: &Ty| match t {
            Ty::Struct(n) => n.clone(),
            _ => unreachable!(),
        };
        Some(match e {
            // comparisons of the values (also `==`: a number written in the code has no struct)
            Expr::Binary { left, op, right }
                if matches!(op, Token::EqualEqual | Token::BangEqual | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual)
                    && (is_newtype(self, left) || is_newtype(self, right)) =>
            {
                let (l, r) = (self.unwrap(left), self.unwrap(right));
                bin(l, op.clone(), r)
            }
            Expr::Chain { operands, ops } if operands.iter().any(|o| is_newtype(self, o)) => {
                Expr::Chain { operands: operands.iter().map(|o| self.unwrap(o)).collect(), ops: ops.clone() }
            }
            _ if self.newtype(ty).is_none() => match e {
                // a new type's value as another type: `float(m)`, `m as int`
                Expr::Cast { expr, ty: target } if is_newtype(self, expr) => {
                    let value = self.unwrap(expr);
                    let target = self.lower_type(target);
                    cast(value, target)
                }
                _ => return None,
            },
            // arithmetic on the values, giving a new one
            Expr::Binary { left, op, right } if !matches!(op, Token::AndAnd | Token::OrOr) => {
                let (l, r) = (self.unwrap(left), self.unwrap(right));
                self.wrap(&name(ty), bin(l, op.clone(), r))
            }
            // a division keeps where it's written, for the error when it divides by zero
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => {
                    let (l, r) = (self.unwrap(left), self.unwrap(right));
                    let divided = Expr::At { expr: Box::new(bin(l, op.clone(), r)), at: at.clone() };
                    self.wrap(&name(ty), divided)
                }
                _ => return None,
            },
            Expr::Unary { op: op @ (Token::Minus | Token::Tilde), expr } => {
                let value = self.unwrap(expr);
                self.wrap(&name(ty), Expr::Unary { op: op.clone(), expr: Box::new(value) })
            }
            // `Meters(x)` written as a conversion: `x as Meters`, `(Meters)x`
            Expr::Cast { expr, ty: _ } => {
                let base = self.newtype(ty).unwrap();
                let value = self.unwrap(expr);
                let lowered = self.lower_type(&base);
                self.wrap(&name(ty), cast(value, lowered))
            }
            _ => return None,
        })
    }

    /// `e` going where a value of type `expected` is needed: a struct literal in braces alone
    /// takes that type, and a struct (or a pointer to one) becomes a view of a trait.
    fn value_into(&mut self, e: &Expr, expected: &Ty) -> Expr {
        if let (Expr::StructLit { name: None, fields, call, .. }, Ty::Struct(s)) = (e, expected) {
            return self.literal(s, fields, *call);
        }
        // a number written in the code, going into a new type
        if let (Some(_), Ty::Struct(s)) = (self.newtype(expected), expected)
            && self.types.of(e) != *expected
        {
            let value = self.expr(e);
            return self.wrap(s, value);
        }
        if let Ty::View(_) = expected
            && let Some(strukt) = self.viewed(e)
        {
            let data = self.expr(e);
            return self.view_of(data, &strukt);
        }
        self.expr(e)
    }

    /// The struct `e` is (or points to), if a view of it is made from it.
    fn viewed(&self, e: &Expr) -> Option<String> {
        match self.types.of(e) {
            Ty::Struct(s) => Some(s),
            Ty::Ptr(inner) => match *inner {
                Ty::Struct(s) => Some(s),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether `e` going where `expected` is needed makes a new struct (or view) no one else sees,
    /// which needn't be copied to be passed.
    fn fresh(&self, e: &Expr, expected: &Ty) -> bool {
        match e {
            Expr::StructLit { .. } => true,
            Expr::Call { .. } | Expr::Method { .. } if self.types.of(e).is_record() => true,
            _ => matches!(expected, Ty::View(_)) && self.viewed(e).is_some(),
        }
    }

    /// A view of struct `strukt` at `data`.
    fn view_of(&mut self, data: Expr, strukt: &str) -> Expr {
        let view = self.temp_record(&Ty::View(String::new()));
        call(VIEW, vec![view, cast(data, bytes()), int(self.defs.struct_id(strukt))])
    }

    /// Arguments `args` for parameters of types `params`: a struct goes as the address of a copy
    /// (unless it's a new one already), a struct for a trait as a view of it.
    fn args(&mut self, params: &[Ty], args: &[Expr]) -> Vec<Expr> {
        args.iter()
            .enumerate()
            .map(|(i, a)| match params.get(i) {
                Some(p) if p.is_record() => {
                    let value = self.value_into(a, p);
                    if self.fresh(a, p) {
                        value
                    } else {
                        let copy = self.temp_record(p);
                        let size = self.size(p);
                        call(COPY, vec![copy, value, int(size)])
                    }
                }
                Some(p) => self.value_into(a, p),
                None => self.expr(a),
            })
            .collect()
    }

    /// A call of `name`; a Sulfur function returning a struct gets where to put it.
    fn call(&mut self, name: &str, args: &[Expr]) -> Expr {
        let params = self.types.param_types(name);
        let mut lowered = match &params {
            Some(p) => self.args(p, args),
            None => args.iter().map(|a| self.expr(a)).collect(),
        };
        let returns = self.types.returns(name);
        if params.is_some() && returns.is_record() {
            lowered.push(self.temp_record(&returns));
        }
        call(name, lowered)
    }

    /// `receiver.method(args)`.
    fn method(&mut self, receiver: &Expr, method: &str, args: &[Expr]) -> Expr {
        let ty = self.types.of(receiver);
        let (function, first, params, returns) = match self.types.method_target(&ty, method) {
            MethodTarget::Struct { method: m, .. } => {
                let params = self.types.param_types(&m.function).unwrap_or_default();
                let returns = self.types.returns(&m.function);
                let this = self.expr(receiver);
                (m.function.clone(), this, params.get(1..).unwrap_or_default().to_vec(), returns)
            }
            MethodTarget::Inherited { strukt, sig, .. } => {
                let this = self.expr(receiver);
                let view = self.view_of(this, &strukt);
                let params = sig.params.iter().map(|(_, t)| Ty::from_declared(t)).collect();
                (sig.default.clone().expect("an inherited method has a body"), view, params, Ty::from_declared(&sig.returns))
            }
            MethodTarget::Dynamic { interface, sig } => {
                let function = self.dispatcher(&interface.name, &sig.name);
                let view = self.expr(receiver);
                let params = sig.params.iter().map(|(_, t)| Ty::from_declared(t)).collect();
                (function, view, params, Ty::from_declared(&sig.returns))
            }
            MethodTarget::Float => return self.expr(&super::runtime::float_method(receiver.clone(), method, args.to_vec())),
            MethodTarget::Missing => panic!("no method `{method}` on `{}` reached `lower`", ty.name()),
        };
        let mut lowered = vec![first];
        lowered.extend(self.args(&params, args));
        if returns.is_record() {
            lowered.push(self.temp_record(&returns));
        }
        call(&function, lowered)
    }

    /// The address of field `field` of what `base` is (or points to).
    fn field_address(&mut self, base: &Expr, field: &str) -> Expr {
        let ty = self.types.of(base);
        let field_ty = self.types.field_type(base, field).unwrap_or(Ty::Unknown).declared();
        match ty.record() {
            Some(Ty::Struct(s)) => {
                let at = self.expr(base);
                let offset = self.offset(&s, field);
                self.at_offset(at, offset, &field_ty)
            }
            Some(Ty::View(t)) => {
                let function = self.field_function(&t, field);
                let view = self.expr(base);
                let lowered = self.lower_type(&field_ty);
                cast(call(&function, vec![view]), pointer_to(lowered))
            }
            _ => panic!("a field of `{}` reached `lower`", ty.name()),
        }
    }

    /// Struct `strukt` made from `fields` (see `Expr::StructLit`), in a temporary area.
    fn literal(&mut self, strukt: &str, fields: &[(Option<String>, Expr)], call_form: bool) -> Expr {
        let target = self.temp_record(&Ty::Struct(strukt.to_string()));
        if call_form && let Some(m) = self.defs.method(strukt, CONSTRUCTOR).cloned() {
            // the constructor's parameters, by position or name
            let names: Vec<String> = self.types.params_of(&m.function).iter().skip(1).cloned().collect();
            let mut ordered: Vec<Option<&Expr>> = vec![None; names.len()];
            let mut next = 0;
            for (name, value) in fields {
                let i = match name {
                    Some(n) => names.iter().position(|p| *p == format!("{}_{n}{VAR_NAME_EXTENSION}", m.function)).unwrap_or(next),
                    None => next,
                };
                if let Some(slot) = ordered.get_mut(i) {
                    *slot = Some(value);
                }
                next = i + 1;
            }
            let values: Vec<Expr> = ordered.into_iter().map(|v| v.cloned().unwrap_or_else(|| int(0))).collect();
            let params = self.types.param_types(&m.function).unwrap_or_default();
            let function = self.constructor_function(strukt, &m.function);
            let mut args = vec![target];
            args.extend(self.args(params.get(1..).unwrap_or_default(), &values));
            return call(&function, args);
        }
        let def = self.defs.strukt(strukt).expect("a struct literal's struct").clone();
        if def.newtype.is_some()
            && let [(_, value)] = fields
        {
            // `Meters(x)`: the value (of another new type's, too)
            let value = self.unwrap(value);
            let function = self.literal_function(strukt, &[0]);
            return call(&function, vec![target, value]);
        }
        let mut order: Vec<(usize, &Expr)> = Vec::new();
        let mut next = 0;
        for (name, value) in fields {
            let i = match name {
                Some(n) => def.fields.iter().position(|f| f.name == *n).expect("checked"),
                None => next,
            };
            order.push((i, value));
            next = i + 1;
        }
        let indices: Vec<usize> = order.iter().map(|(i, _)| *i).collect();
        let function = self.literal_function(strukt, &indices);
        let mut args = vec![target];
        for (i, value) in order {
            let ty = Ty::from_declared(&def.fields[i].ty);
            let lowered = self.value_into(value, &ty);
            args.push(lowered);
        }
        call(&function, args)
    }

    // ---------------------------------------------------------------- generated functions

    /// A generated function, unless it's made already; `body` makes its body.
    fn generate(&mut self, name: &str, params: Vec<(String, Type)>, return_type: Type, body: impl FnOnce(&mut Self) -> Vec<IRNode>) {
        if !self.made.insert(name.to_string()) {
            return;
        }
        let body = body(self);
        self.generated.push(IRNode::Function { name: name.to_string(), params, return_type, body });
    }

    /// The function making struct `strukt` from the fields at `indices` (in that order): it zeroes
    /// the struct at its first argument, sets those fields from the others, and returns it.
    fn literal_function(&mut self, strukt: &str, indices: &[usize]) -> String {
        let key = (strukt.to_string(), indices.to_vec());
        if let Some(name) = self.literals.get(&key) {
            return name.clone();
        }
        let name = format!("__sf_l{}{strukt}_{}", strukt.len(), self.literals.iter().filter(|((s, _), _)| s == strukt).count());
        self.literals.insert(key, name.clone());
        let def = self.defs.strukt(strukt).unwrap().clone();
        let t = Ty::Struct(strukt.to_string());
        let area = pointer_to(self.area(&t));
        let size = self.size(&t);
        let mut params = vec![("dst".to_string(), area.clone())];
        for &i in indices {
            let ty = Ty::from_declared(&def.fields[i].ty);
            let lowered = if ty.is_record() { pointer_to(self.area(&ty)) } else { self.lower_type(&def.fields[i].ty) };
            params.push((format!("f{i}"), lowered));
        }
        let indices = indices.to_vec();
        let made = name.clone();
        self.generate(&made, params, area, move |l| {
            let dst = Expr::Variable(param_var(&name, "dst"));
            let mut body = vec![IRNode::Call { name: ZERO.to_string(), args: vec![dst.clone(), int(size)] }];
            for i in indices {
                let field = &def.fields[i];
                let value = Expr::Variable(param_var(&name, &format!("f{i}")));
                let offset = l.offset(&def.name, &field.name);
                let at = l.at_offset(dst.clone(), offset, &field.ty);
                let ty = Ty::from_declared(&field.ty);
                if ty.is_record() {
                    let size = l.size(&ty);
                    body.push(IRNode::Call { name: COPY.to_string(), args: vec![at, value, int(size)] });
                } else {
                    body.push(IRNode::Store { dst: deref(at), value });
                }
            }
            body.push(IRNode::Return(Some(dst)));
            body
        });
        made
    }

    /// The function for `Strukt(args)` when the struct has a constructor (`constructor`, IR
    /// function `function`): it zeroes the struct at its first argument, runs the constructor on
    /// it with the other arguments, and returns it.
    fn constructor_function(&mut self, strukt: &str, function: &str) -> String {
        let name = format!("__sf_n{}{strukt}", strukt.len());
        let t = Ty::Struct(strukt.to_string());
        let area = pointer_to(self.area(&t));
        let size = self.size(&t);
        let wanted = self.types.param_types(function).unwrap_or_default();
        let mut params = vec![("dst".to_string(), area.clone())];
        for (i, ty) in wanted.iter().enumerate().skip(1) {
            let lowered = if ty.is_record() { pointer_to(self.area(ty)) } else { self.lower_type(&ty.declared()) };
            params.push((format!("a{i}"), lowered));
        }
        let count = wanted.len();
        let (made, function) = (name.clone(), function.to_string());
        self.generate(&made, params, area, move |_| {
            let dst = Expr::Variable(param_var(&name, "dst"));
            let mut args = vec![dst.clone()];
            args.extend((1..count).map(|i| Expr::Variable(param_var(&name, &format!("a{i}")))));
            vec![
                IRNode::Call { name: ZERO.to_string(), args: vec![dst.clone(), int(size)] },
                IRNode::Call { name: function, args },
                IRNode::Return(Some(dst)),
            ]
        });
        made
    }

    /// The function calling trait `interface`'s method `method` for whichever struct the view
    /// (its first argument) sees: that struct's method, or the trait's default one.
    fn dispatcher(&mut self, interface: &str, method: &str) -> String {
        let name = structs::dispatch_function(interface, method);
        if self.made.contains(&name) {
            return name;
        }
        let t = self.defs.trait_def(interface).expect("a trait").clone();
        let sig = t.methods.iter().find(|m| m.name == method).expect("a trait's method").clone();
        let view_area = pointer_to(self.area(&Ty::View(interface.to_string())));
        let returns = Ty::from_declared(&sig.returns);
        let mut params = vec![("self".to_string(), view_area)];
        for (i, (_, ty)) in sig.params.iter().enumerate() {
            let ty = Ty::from_declared(ty);
            let lowered = if ty.is_record() { pointer_to(self.area(&ty)) } else { self.lower_type(&ty.declared()) };
            params.push((format!("a{i}"), lowered));
        }
        let return_type = if returns.is_record() {
            let area = pointer_to(self.area(&returns));
            params.push(("__sf_ret".to_string(), area.clone()));
            area
        } else {
            sig.returns.clone()
        };
        let structs = self.fitting(interface);
        let made = name.clone();
        self.generate(&made, params, return_type, move |l| {
            let view = Expr::Variable(param_var(&name, "self"));
            let others: Vec<Expr> = (0..sig.params.len()).map(|i| Expr::Variable(param_var(&name, &format!("a{i}")))).collect();
            let ret = returns.is_record().then(|| Expr::Variable(param_var(&name, "__sf_ret")));
            let mut body = Vec::new();
            for strukt in structs {
                let (function, first) = match l.defs.method(&strukt, method) {
                    Some(m) => {
                        let area = pointer_to(l.area(&Ty::Struct(strukt.clone())));
                        (m.function.clone(), cast(l.view_data(view.clone()), area))
                    }
                    None => (sig.default.clone().expect("a struct fits only if the method has a default"), view.clone()),
                };
                let mut args = vec![first];
                args.extend(others.iter().cloned());
                args.extend(ret.clone());
                let made = call(&function, args);
                let then_branch = if returns == Ty::Void { vec![statement(made), IRNode::Return(None)] } else { vec![IRNode::Return(Some(made))] };
                let cond = bin(l.view_id(view.clone()), Token::EqualEqual, int(l.defs.struct_id(&strukt)));
                body.push(IRNode::If { cond, then_branch, else_branch: None });
            }
            // (a view that sees no struct: an empty one)
            match &ret {
                Some(ret) => body.push(IRNode::Return(Some(ret.clone()))),
                None if returns != Ty::Void => body.push(IRNode::Return(Some(int(0)))),
                None => {}
            }
            body
        });
        made
    }

    /// The function giving the address of trait `interface`'s field `field` in whichever struct
    /// the view (its argument) sees.
    fn field_function(&mut self, interface: &str, field: &str) -> String {
        let name = structs::field_function(interface, field);
        let view_area = pointer_to(self.area(&Ty::View(interface.to_string())));
        let structs = self.fitting(interface);
        let made = name.clone();
        let field = field.to_string();
        self.generate(&made, vec![("self".to_string(), view_area)], bytes(), move |l| {
            let view = Expr::Variable(param_var(&name, "self"));
            let mut body = Vec::new();
            for strukt in structs {
                let offset = l.offset(&strukt, &field);
                let at = bin(cast(l.view_data(view.clone()), bytes()), Token::Plus, int(offset));
                let cond = bin(l.view_id(view.clone()), Token::EqualEqual, int(l.defs.struct_id(&strukt)));
                body.push(IRNode::If { cond, then_branch: vec![IRNode::Return(Some(at))], else_branch: None });
            }
            body.push(IRNode::Return(Some(l.view_data(view))));
            body
        });
        made
    }

    /// The function comparing two `strukt`s (at its arguments) field by field: 1 if all are equal.
    fn equal_function(&mut self, strukt: &str) -> String {
        let name = structs::equal_function(strukt);
        let area = pointer_to(self.area(&Ty::Struct(strukt.to_string())));
        let def = self.defs.strukt(strukt).unwrap().clone();
        let made = name.clone();
        self.generate(&made, vec![("a".to_string(), area.clone()), ("b".to_string(), area)], Type::Int, move |l| {
            let (a, b) = (Expr::Variable(param_var(&name, "a")), Expr::Variable(param_var(&name, "b")));
            let mut body = Vec::new();
            for f in &def.fields {
                let offset = l.offset(&def.name, &f.name);
                let (fa, fb) = (l.at_offset(a.clone(), offset, &f.ty), l.at_offset(b.clone(), offset, &f.ty));
                let differ = match &f.ty {
                    Type::Struct(inner) => {
                        let equal = l.equal_function(inner);
                        bin(call(&equal, vec![fa, fb]), Token::EqualEqual, int(0))
                    }
                    Type::Trait(_) => bin(call(VIEW_EQUAL, vec![fa, fb]), Token::EqualEqual, int(0)),
                    _ => bin(deref(fa), Token::BangEqual, deref(fb)),
                };
                body.push(IRNode::If { cond: differ, then_branch: vec![IRNode::Return(Some(int(0)))], else_branch: None });
            }
            body.push(IRNode::Return(Some(int(1))));
            body
        });
        made
    }

    // ---------------------------------------------------------------- print

    /// `print(...)` with structs among its values (or `{:?}` placeholders): each value is kept in
    /// a variable first (once, right to left as `print` evaluates them), then the format is written out with each struct's
    /// fields, as Rust's `{:?}` shows them (`Point { x: 1, y: 2 }`, strings in quotes). A view's
    /// struct is known only while running: the `print` is made for each struct it may be.
    fn print(&mut self, args: &[PrintArg], out: &mut Vec<IRNode>) {
        let as_expr = |a: &PrintArg| match a {
            PrintArg::Literal(l) => Expr::Literal(l.clone()),
            PrintArg::Variable(v) => Expr::Variable(v.clone()),
            PrintArg::Expr(e) => e.clone(),
        };
        let (template, values): (Option<String>, Vec<Expr>) = match args.first() {
            Some(PrintArg::Literal(Literal::String(t))) => (Some(t.clone()), args[1..].iter().map(as_expr).collect()),
            _ => (None, args.iter().map(as_expr).collect()),
        };
        let types: Vec<Ty> = values.iter().map(|v| self.types.of(v)).collect();
        let pieces = template.as_deref().map(format::parse).unwrap_or_default();
        let debug = pieces.iter().any(|p| matches!(p, Piece::Hole(h) if h.conversion == Some('?')));
        if !types.iter().any(Ty::is_record) && !debug {
            let lowered = args
                .iter()
                .map(|a| match a {
                    PrintArg::Expr(e) => PrintArg::Expr(self.expr(e)),
                    other => other.clone(),
                })
                .collect();
            out.push(IRNode::Print { args: lowered });
            return;
        }
        // (right to left, as `print` evaluates its values)
        let mut kept = Vec::new();
        for (value, ty) in values.iter().zip(&types).rev() {
            let var_ty = if ty.is_record() { pointer_to(self.area(ty)) } else { self.lower_type(&ty.declared()) };
            let var = self.temp(var_ty);
            out.push(IRNode::Assign { name: var.clone(), value: self.expr(value) });
            kept.push(Expr::Variable(var));
        }
        kept.reverse();
        let mut segs = Vec::new();
        let mut next = 0;
        for piece in &pieces {
            match piece {
                Piece::Text(text) => segs.push(Seg::Text(text.clone())),
                Piece::Hole(hole) => {
                    if let (Some(value), Some(ty)) = (kept.get(next), types.get(next)) {
                        self.show(value.clone(), ty, Some(hole), &mut segs);
                    }
                    next += 1;
                }
            }
        }
        for i in next..kept.len() {
            self.show(kept[i].clone(), &types[i], None, &mut segs);
        }
        let node = self.expand(segs);
        out.push(node);
    }

    /// The pieces showing `value` (of type `ty`) in placeholder `hole` (`{}` if none).
    fn show(&mut self, value: Expr, ty: &Ty, hole: Option<&Hole>, segs: &mut Vec<Seg>) {
        if let Some(base) = self.newtype(ty) {
            let inner = self.value_at(value, &base);
            return self.show(inner, &Ty::from_declared(&base), hole, segs);
        }
        match ty {
            Ty::Struct(s) => self.show_struct(s, value, segs),
            Ty::View(t) => segs.push(Seg::View(value, t.clone())),
            _ => match hole {
                Some(h) if h.conversion == Some('?') => self.show_debug(value, ty, segs),
                Some(h) => segs.push(Seg::Hole(hole_text(h), value)),
                None => segs.push(Seg::Hole("{}".to_string(), value)),
            },
        }
    }

    /// `value` as Rust's `{:?}` shows it: strings (and C's `char*`) and characters in quotes; other
    /// pointers as `print` shows them.
    fn show_debug(&mut self, value: Expr, ty: &Ty, segs: &mut Vec<Seg>) {
        let quote = match ty {
            t if t.is_text() => "\"",
            Ty::Char => "'",
            _ => "",
        };
        segs.push(Seg::Text(quote.to_string()));
        segs.push(Seg::Hole("{}".to_string(), value));
        segs.push(Seg::Text(quote.to_string()));
    }

    /// The struct `strukt` at `at`, as `Point { x: 1, y: 2 }`.
    fn show_struct(&mut self, strukt: &str, at: Expr, segs: &mut Vec<Seg>) {
        let def = self.defs.strukt(strukt).unwrap().clone();
        if let Some(base) = &def.newtype {
            // a new type: its value
            let inner = self.value_at(at, base);
            return self.show_debug(inner, &Ty::from_declared(base), segs);
        }
        if def.fields.is_empty() {
            segs.push(Seg::Text(strukt.to_string()));
            return;
        }
        segs.push(Seg::Text(format!("{strukt} {{ ")));
        for (i, f) in def.fields.iter().enumerate() {
            segs.push(Seg::Text(format!("{}{}: ", if i > 0 { ", " } else { "" }, f.name)));
            let offset = self.offset(strukt, &f.name);
            let field = self.at_offset(at.clone(), offset, &f.ty);
            let ty = Ty::from_declared(&f.ty);
            match &ty {
                Ty::Struct(inner) => self.show_struct(inner, field, segs),
                Ty::View(t) => segs.push(Seg::View(field, t.clone())),
                _ => self.show_debug(deref(field), &ty, segs),
            }
        }
        segs.push(Seg::Text(" }".to_string()));
    }

    /// The `print` for `segs`: for a view among them, one for each struct it may see.
    fn expand(&mut self, segs: Vec<Seg>) -> IRNode {
        if let Some(i) = segs.iter().position(|s| matches!(s, Seg::View(..))) {
            let Seg::View(view, interface) = segs[i].clone() else { unreachable!() };
            // a view that sees no struct (never set)
            let mut empty = segs.clone();
            empty[i] = Seg::Text("null".to_string());
            let mut node = self.expand(empty);
            for strukt in self.fitting(&interface).into_iter().rev() {
                let area = pointer_to(self.area(&Ty::Struct(strukt.clone())));
                let data = cast(self.view_data(view.clone()), area);
                let mut shown = segs[..i].to_vec();
                self.show_struct(&strukt, data, &mut shown);
                shown.extend(segs[i + 1..].iter().cloned());
                let then = self.expand(shown);
                let cond = bin(self.view_id(view.clone()), Token::EqualEqual, int(self.defs.struct_id(&strukt)));
                node = IRNode::If { cond, then_branch: vec![then], else_branch: Some(vec![node]) };
            }
            return node;
        }
        // a `{}` format (with a placeholder, so it's read as one)
        let mut template = String::new();
        let mut values = Vec::new();
        for seg in segs {
            match seg {
                Seg::Text(text) => template.push_str(&escape_braces(&text)),
                Seg::Hole(hole, value) => {
                    template.push_str(&hole);
                    values.push(PrintArg::Expr(value));
                }
                Seg::View(..) => unreachable!(),
            }
        }
        if values.is_empty() {
            template.push_str("{}");
            values.push(PrintArg::Expr(Expr::Literal(Literal::String(String::new()))));
        }
        let mut args = vec![PrintArg::Literal(Literal::String(template))];
        args.extend(values);
        IRNode::Print { args }
    }
}

/// Placeholder `hole` written out again (`{}`, `{:8.2}`, `{:.2f}`).
fn hole_text(hole: &Hole) -> String {
    let mut spec = String::new();
    if let Some(w) = hole.width {
        spec.push_str(&w.to_string());
    }
    if let Some(p) = hole.precision {
        spec.push_str(&format!(".{p}"));
    }
    if hole.conversion == Some('f') {
        spec.push('f');
    }
    if spec.is_empty() { "{}".to_string() } else { format!("{{:{spec}}}") }
}
