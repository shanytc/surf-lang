use super::{ast::{Expr, Literal, PrintArg, Type}};
#[derive(Debug)]
pub enum IRNode {
    Function {
        name: String,
        params: Vec<(String, Type)>,     // e.g [("x", Type::Int), ("y", Type::Float)]
        return_type: Type,              // e.g Type::Int
        body: Vec<IRNode>
    },
    VarDecl(Vec<(String, Option<Literal>)>),
    Assign { name: String, value: Expr },
    Print { args: Vec<PrintArg> },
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
        name: String, // function name
        args: Vec<Expr>, // arguments to the function
    },
    Return(Option<Expr>),
    Store {
        dst: Expr,   // address (*dst = value)
        value: Expr, // rhs value
    }
}