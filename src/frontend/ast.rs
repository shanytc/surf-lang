use super::token::Token;

#[derive(Debug, Clone)]
pub enum Literal {
    Int(i64),
    Float(f64),
    String(String),
}

#[derive(Debug, Clone)]
pub enum Expr {
    Literal(Literal),           //  5 or 3.14 or "abc"
    Variable(String),           //  x
    Binary {                    //  x + 4 or 7 + y or a + b
        left: Box<Expr>,
        op: Token,              // Token::Plus, Token::Minus, etc.
        right: Box<Expr>,
    },
    Unary {
        op: Token,              // Token::Star (pointers)
        expr: Box<Expr>,        // the expression to apply the unary operator to
    },
    Call {
        name: String,           // function name
        args: Vec<Expr>,        // arguments to the function
    },
    Sizeof(Type),               // e.g. sizeof(int)
    /// `cond ? then : otherwise` (C)
    Ternary {
        cond: Box<Expr>,
        then: Box<Expr>,
        otherwise: Box<Expr>,
    },
    /// `a < b <= c` (Python): true if every comparison holds. Each operand is evaluated once, left
    /// to right, stopping at the first comparison that fails.
    Chain {
        operands: Vec<Expr>,
        ops: Vec<Token>,
    },
}

#[derive(Debug)]
pub enum PrintArg {
    Literal(Literal),
    Variable(String),
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Int,
    Float,
    String,
    /// a function that returns nothing; `*void` is a pointer to anything (C's `void*`)
    Void,
    /// `*int` (Rust, Go) or `int*` (C)
    Pointer(Box<Type>),
    /// not written (`let x`, a parameter without a type) or `_` (Rust): worked out from how the
    /// value is used
    Infer,
    /// `auto x = ...` (C++): the type of the initial value, fixed from then on
    Auto,
}

impl Type {
    /// The type as Sulfur writes it: `int`, `*int`, `_`.
    pub fn name(&self) -> String {
        match self {
            Type::Int => "int".to_string(),
            Type::Float => "float".to_string(),
            Type::String => "string".to_string(),
            Type::Void => "void".to_string(),
            Type::Pointer(inner) => format!("*{}", inner.name()),
            Type::Infer => "_".to_string(),
            Type::Auto => "auto".to_string(),
        }
    }

    /// Whether some part of it is left to inference (`_`, `*_`, `auto`).
    pub fn has_holes(&self) -> bool {
        match self {
            Type::Infer | Type::Auto => true,
            Type::Pointer(inner) => inner.has_holes(),
            _ => false,
        }
    }
}
