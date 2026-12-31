use crate::frontend::names::Name;
use super::{ast::{Expr, Literal, PrintArg, Type}};

/// A variable declared by a [`IRNode::VarDecl`].
#[derive(Debug, Clone, Hash)]
pub struct Local {
    pub name: Name,
    pub ty: Type,
    pub init: Option<Literal>,
    /// a global that starts with constants (`const int DX[] = {0, 1, 0, -1};`, `int limit = 10;`,
    /// `let NAMES = ["bubble", "heap"];`): what it holds first, which the program holds as data
    /// instead of setting it when it starts
    pub data: Option<Data>,
}

/// What a global that starts with constants holds at first (see `Local::data`).
#[derive(Debug, Clone, PartialEq, Hash)]
pub enum Data {
    /// its first bytes (the rest are 0)
    Bytes(Vec<u8>),
    /// addresses, each as wide as a pointer: of a global (by its name) and a number of bytes past
    /// its start, or with no name, the number itself (a short string's value); the rest are 0
    Addresses(Vec<(Name, i64)>),
}
#[derive(Debug, Clone, Hash)]
pub enum IRNode {
    Function {
        name: Name,
        params: Vec<(Name, Type)>,     // e.g [("x", Type::Int), ("y", Type::Float)]
        return_type: Type,              // e.g Type::Int
        body: Vec<IRNode>
    },
    /// `let` (or `int x`, `auto x`, ...): each variable's IR name, its type as written
    /// ([`Type::Infer`] if none) and its constant initial value (0 if none; values computed at
    /// run time are assigned by the [`IRNode::Assign`]s that follow).
    VarDecl(Vec<Local>),
    Assign { name: Name, value: Expr },
    /// `print(...)`; the line is ended unless `newline` is false (`lower` prints an array's
    /// elements one at a time)
    Print { args: Vec<PrintArg>, newline: bool },
    /// Every loop (`while`, each kind of `for`, `loop`, `do ... while`): while `cond` holds (or
    /// forever), run `body`, then `step`. `continue` jumps to `step`.
    Loop {
        cond: Option<Expr>,
        body: Vec<IRNode>,
        step: Vec<IRNode>,
    },
    /// Leave a loop: 0 is the innermost one around the `break`, 1 the one around that, ...
    Break(usize),
    /// Go on with the next round of a loop (counted like `Break`).
    Continue(usize),
    If {
        cond: Expr,
        then_branch: Vec<IRNode>,
        else_branch: Option<Vec<IRNode>>,
    },
    Call { // function call
        name: Name, // function name
        args: Vec<Expr>, // arguments to the function
    },
    Return(Option<Expr>),
    /// An expression whose value isn't used: a method call as a statement (`p.move_by(1, 2);`).
    /// `lower` turns these into calls.
    Eval(Expr),
    Store {
        dst: Expr,   // address (*dst = value)
        value: Expr, // rhs value
    }
}