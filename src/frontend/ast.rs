use super::token::Token;

#[derive(Debug, Clone)]
pub enum Literal {
    Int(i64),
    Float(f64),
    String(String),
    /// `'a'`: a Unicode character, as its number (code point)
    Char(u32),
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
    /// A division (`/`, `div`, `~/`, `%`) and where it's written (`prog.sf:12:9`), for the error
    /// when it divides by zero while the program runs.
    At {
        expr: Box<Expr>,
        at: String,
    },
    /// `x as u8` (Rust), `(char)x` (C), `char(x)` (Go, Python), `chr(x)`, `ord(c)` (Python):
    /// the value as type `ty`
    Cast {
        expr: Box<Expr>,
        ty: Type,
    },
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
    /// a 4-byte float (`f32`, `Single`); `float` is 8 bytes
    F32,
    String,
    /// a Unicode character (Rust's `char`, Go's `rune`): 4 bytes
    Char,
    /// a signed byte, -128 to 127 (`i8`)
    I8,
    /// an unsigned byte, 0 to 255 (`u8`, `byte`)
    U8,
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
            Type::F32 => "f32".to_string(),
            Type::String => "string".to_string(),
            Type::Char => "char".to_string(),
            Type::I8 => "i8".to_string(),
            Type::U8 => "u8".to_string(),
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
