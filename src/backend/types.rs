//! Pointer inference for 64-bit code.
//!
//! Sulfur values are untyped. On 32-bit targets that doesn't matter: ints and pointers are both
//! 4 bytes. On 64-bit targets pointers are 8 bytes while ints stay 32-bit, so the code generator
//! must know which values are pointers, and what they point to (`*pp` loads 8 bytes when `pp`
//! points to a pointer, 4 when it points to an int; `p + 1` steps 8 or 4 bytes).
//!
//! The types are inferred from how values are made and used, repeated until nothing changes:
//! `&x`, `malloc(...)`, `*`/`**` parameters, dereferences, stores through pointers, arguments
//! passed to functions and values returned from them. Anything never seen as a pointer is an int.

use crate::frontend::{Expr, IRNode, Literal, PrintArg, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;
use std::collections::{HashMap, HashSet};

/// Nested pointers deeper than this are treated as pointers to ints (keeps inference finite).
const MAX_DEPTH: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    Unknown,
    Int,
    Ptr(Box<Ty>),
}

impl Ty {
    pub fn is_ptr(&self) -> bool {
        matches!(self, Ty::Ptr(_))
    }

    /// What a value of this type points to (an int if unknown or not a pointer).
    pub fn pointee(&self) -> Ty {
        match self {
            Ty::Ptr(t) => (**t).clone(),
            _ => Ty::Int,
        }
    }

    /// The type the code generator uses: anything still unknown is an int.
    pub fn resolved(&self) -> Ty {
        match self {
            Ty::Unknown | Ty::Int => Ty::Int,
            Ty::Ptr(t) => Ty::Ptr(Box::new(t.resolved())),
        }
    }

    fn ptr_to(t: Ty) -> Ty {
        if t.depth() >= MAX_DEPTH { Ty::Ptr(Box::new(Ty::Unknown)) } else { Ty::Ptr(Box::new(t)) }
    }

    fn depth(&self) -> usize {
        match self {
            Ty::Ptr(t) => 1 + t.depth(),
            _ => 0,
        }
    }

    /// The least type that is both: pointers win over ints, and nested pointers merge.
    fn join(&self, other: &Ty) -> Ty {
        match (self, other) {
            (Ty::Unknown, t) | (t, Ty::Unknown) => t.clone(),
            (Ty::Int, Ty::Int) => Ty::Int,
            (Ty::Ptr(a), Ty::Ptr(b)) => Ty::ptr_to(a.join(b)),
            (Ty::Ptr(p), Ty::Int) | (Ty::Int, Ty::Ptr(p)) => Ty::Ptr(p.clone()),
        }
    }

    fn from_declared(t: &Type) -> Ty {
        match t {
            Type::Pointer(inner) => Ty::ptr_to(Ty::from_declared(inner)),
            _ => Ty::Unknown,
        }
    }
}

/// Inferred types of every variable (by scoped name) and every function's result.
#[derive(Debug, Default)]
pub struct Types {
    vars: HashMap<String, Ty>,
    returns: HashMap<String, Ty>,
    /// scoped parameter names of each function, in order
    params: HashMap<String, Vec<String>>,
    changed: bool,
}

impl Types {
    pub fn infer(nodes: &[IRNode], ptr_vars: &HashSet<String>) -> Types {
        let mut t = Types::default();
        for n in nodes {
            if let IRNode::Function { name, params, .. } = n {
                let scoped: Vec<String> = params.iter().map(|(p, _)| format!("{name}_{p}{VAR_NAME_EXTENSION}")).collect();
                for ((_, declared), var) in params.iter().zip(&scoped) {
                    t.set(var, Ty::from_declared(declared));
                }
                t.params.insert(name.clone(), scoped);
                t.returns.insert(name.clone(), Ty::Unknown);
            }
        }
        // the parser already saw some variables dereferenced
        for v in ptr_vars {
            t.set(v, Ty::Ptr(Box::new(Ty::Unknown)));
        }

        for _ in 0..64 {
            t.changed = false;
            for n in nodes {
                if let IRNode::Function { name, body, .. } = n {
                    for stmt in body {
                        t.stmt(name, stmt);
                    }
                }
            }
            if !t.changed {
                break;
            }
        }
        t
    }

    /// Type of a variable (scoped name).
    pub fn var(&self, name: &str) -> Ty {
        self.vars.get(name).cloned().unwrap_or(Ty::Unknown)
    }

    /// Type of an expression.
    pub fn of(&self, e: &Expr) -> Ty {
        match e {
            Expr::Literal(Literal::String(_)) => Ty::ptr_to(Ty::Int),
            Expr::Literal(_) | Expr::Sizeof(_) => Ty::Int,
            Expr::Variable(v) => self.var(v),
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                Expr::Variable(v) => Ty::ptr_to(self.var(v)),
                // &*x is x itself
                Expr::Unary { op: Token::Star, expr: inner } => self.of(inner),
                _ => Ty::ptr_to(Ty::Unknown),
            },
            Expr::Unary { op: Token::Star, expr } => self.of(expr).pointee(),
            Expr::Unary { .. } => Ty::Int,
            Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => {
                let l = self.of(left);
                if l.is_ptr() {
                    return l;
                }
                let r = self.of(right);
                if *op == Token::Plus && r.is_ptr() { r } else { Ty::Int }
            }
            Expr::Binary { .. } | Expr::Chain { .. } => Ty::Int,
            Expr::Ternary { then, otherwise, .. } => self.of(then).join(&self.of(otherwise)),
            Expr::Call { name, .. } => match self.returns.get(name) {
                Some(t) => t.clone(),
                None if name == "malloc" => Ty::ptr_to(Ty::Unknown),
                None => Ty::Int,
            },
        }
    }

    fn set(&mut self, var: &str, t: Ty) {
        let old = self.var(var);
        let new = old.join(&t);
        if new != old {
            self.vars.insert(var.to_string(), new);
            self.changed = true;
        }
    }

    fn set_return(&mut self, func: &str, t: Ty) {
        let old = self.returns.get(func).cloned().unwrap_or(Ty::Unknown);
        let new = old.join(&t);
        if new != old {
            self.returns.insert(func.to_string(), new);
            self.changed = true;
        }
    }

    /// `expr` is used as a pointer to `pointee`.
    fn points_to(&mut self, expr: &Expr, pointee: Ty) {
        match expr {
            Expr::Variable(v) => self.set(v, Ty::ptr_to(pointee)),
            // *x is a pointer to `pointee`, so x points to such a pointer
            Expr::Unary { op: Token::Star, expr: inner } => self.points_to(inner, Ty::ptr_to(pointee)),
            // pointer arithmetic keeps the pointer's type
            Expr::Binary { left, op, .. } if matches!(op, Token::Plus | Token::Minus) => self.points_to(left, pointee),
            Expr::Call { name, .. } if self.returns.contains_key(name) => self.set_return(name, Ty::ptr_to(pointee)),
            _ => {}
        }
    }

    fn call(&mut self, name: &str, args: &[Expr]) {
        for a in args {
            self.expr(a);
        }
        if let Some(params) = self.params.get(name).cloned() {
            for (p, a) in params.iter().zip(args) {
                let t = self.of(a);
                self.set(p, t);
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Unary { op: Token::Star, expr } => {
                self.points_to(expr, Ty::Unknown);
                self.expr(expr);
            }
            Expr::Unary { expr, .. } => self.expr(expr),
            Expr::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            Expr::Ternary { cond, then, otherwise } => {
                self.expr(cond);
                self.expr(then);
                self.expr(otherwise);
            }
            Expr::Chain { operands, .. } => {
                for e in operands {
                    self.expr(e);
                }
            }
            Expr::Call { name, args } => self.call(name, args),
            _ => {}
        }
    }

    fn stmt(&mut self, func: &str, stmt: &IRNode) {
        match stmt {
            IRNode::VarDecl(decls) => {
                for (name, init) in decls {
                    let t = match init {
                        Some(Literal::String(_)) => Ty::ptr_to(Ty::Int),
                        _ => Ty::Int,
                    };
                    self.set(name, t);
                }
            }
            IRNode::Assign { name, value } => {
                self.expr(value);
                let t = self.of(value);
                self.set(name, t);
            }
            IRNode::Store { dst, value } => {
                self.expr(value);
                self.expr(dst);
                let t = self.of(value);
                match dst {
                    // *a = v: a points to v's type
                    Expr::Unary { op: Token::Star, expr: address } => self.points_to(address, t),
                    // base[i] = v (or base + i): base points to v's type
                    Expr::Binary { left, op, .. } if matches!(op, Token::Plus | Token::Minus) => self.points_to(left, t),
                    other => self.points_to(other, t),
                }
            }
            IRNode::Print { args } => {
                for a in args {
                    if let PrintArg::Expr(e) = a {
                        self.expr(e);
                    }
                }
            }
            IRNode::If { cond, then_branch, else_branch } => {
                self.expr(cond);
                for s in then_branch.iter().chain(else_branch.iter().flatten()) {
                    self.stmt(func, s);
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    self.expr(cond);
                }
                for s in body.iter().chain(step) {
                    self.stmt(func, s);
                }
            }
            IRNode::Call { name, args } => self.call(name, args),
            IRNode::Return(Some(e)) => {
                self.expr(e);
                let t = self.of(e);
                self.set_return(func, t);
            }
            IRNode::Return(None) | IRNode::Function { .. } | IRNode::Break(_) | IRNode::Continue(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{Lexer, Parser};

    fn infer(src: &str) -> Types {
        let mut p = Parser::new(Lexer::new(src));
        let ir = p.parse_program().expect("test program parses");
        Types::infer(&ir, &p.ptr_vars)
    }

    impl Types {
        fn resolved_var(&self, name: &str) -> Ty {
            self.var(name).resolved()
        }
    }

    fn ptr(t: Ty) -> Ty {
        Ty::Ptr(Box::new(t))
    }

    #[test]
    fn pointers_and_what_they_point_to() {
        let t = infer(
            "fn flip(**pp) { (*pp)[0] = -(*pp)[0]; }
             fn make(n) -> int { let p; p = malloc(n * 4); return p; }
             fn main() {
                 let x = 1, px, a, pa, q, n, s = \"hi\";
                 px = &x;
                 a = make(3);
                 a[0] = 5;
                 pa = &a;
                 flip(pa);
                 q = &(*pa)[1];
                 n = *q + 1;
             }",
        );
        assert_eq!(t.resolved_var("main_x_var"), Ty::Int);
        assert_eq!(t.resolved_var("main_px_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("main_a_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("main_pa_var"), ptr(ptr(Ty::Int)));
        assert_eq!(t.resolved_var("flip_pp_var"), ptr(ptr(Ty::Int)));
        assert_eq!(t.resolved_var("main_q_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("main_n_var"), Ty::Int);
        assert_eq!(t.resolved_var("main_s_var"), ptr(Ty::Int));
        assert!(t.of(&Expr::Call { name: "make".into(), args: vec![] }).is_ptr());
    }

    #[test]
    fn pointer_types_flow_through_calls_and_copies() {
        let t = infer(
            "fn inc_all(arr, count) { let i = 0, p = arr; while (i < count) { *p = *p + 1; p = p + 1; i = i + 1; } }
             fn main() { let a = malloc(40); inc_all(a, 10); }",
        );
        assert_eq!(t.resolved_var("inc_all_arr_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("inc_all_p_var"), ptr(Ty::Int));
        assert_eq!(t.resolved_var("inc_all_count_var"), Ty::Int);
    }

    #[test]
    fn arrays_of_pointers() {
        let t = infer("fn main() { let rows = malloc(16), r; rows[0] = malloc(8); r = rows[0]; r[1] = 7; }");
        assert_eq!(t.resolved_var("main_rows_var"), ptr(ptr(Ty::Int)));
        assert_eq!(t.resolved_var("main_r_var"), ptr(Ty::Int));
    }
}
