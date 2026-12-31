//! A lowered function as bytes, and read back from them: what `ready` keeps of the libraries' functions whose own bodies
//! a program needs (see `Function::placed`). Its names come first, each once; then the function, each part after a number
//! that says what it is.

use crate::frontend::names::Name;
use crate::fast::HashMap;
use crate::frontend::{Expr, IRNode, Literal, Local, Token, Type};

/// The operators there are once a program is lowered.
const OPERATORS: [Token; 22] = [
    Token::Plus,
    Token::Minus,
    Token::Star,
    Token::Slash,
    Token::Percent,
    Token::IntDiv,
    Token::Power,
    Token::Ampersand,
    Token::Pipe,
    Token::Caret,
    Token::Shl,
    Token::Shr,
    Token::Bang,
    Token::Tilde,
    Token::Less,
    Token::LessEqual,
    Token::Greater,
    Token::GreaterEqual,
    Token::EqualEqual,
    Token::BangEqual,
    Token::AndAnd,
    Token::OrOr,
];

/// The types that are a word.
const WORDS: [Type; 18] = [
    Type::Int,
    Type::Float,
    Type::F32,
    Type::String,
    Type::Char,
    Type::I8,
    Type::U8,
    Type::Bool,
    Type::I16,
    Type::U16,
    Type::U32,
    Type::I64,
    Type::U64,
    Type::I128,
    Type::U128,
    Type::Void,
    Type::Infer,
    Type::Auto,
];

/// `node`, a function, as bytes; or what's in it that lowering is to leave nowhere.
pub fn write(node: &IRNode) -> Result<Vec<u8>, String> {
    let mut to = Writer::default();
    to.node(node)?;
    let mut out = Writer::default();
    out.number(to.names.len() as u64);
    for name in &to.names {
        out.number(name.len() as u64);
        out.out.extend(name.as_bytes());
    }
    out.out.extend(to.out);
    Ok(out.out)
}

/// The function written as `bytes`.
pub fn read(bytes: &'static [u8]) -> IRNode {
    let mut from = Reader { left: bytes, names: Vec::new() };
    let names = from.number();
    from.names = (0..names)
        .map(|_| {
            let length = from.number() as usize;
            let (name, left) = from.left.split_at(length);
            from.left = left;
            std::str::from_utf8(name).expect("a name in a saved function")
        })
        .collect();
    from.node()
}

#[derive(Default)]
struct Writer {
    out: Vec<u8>,
    names: Vec<Name>,
    places: HashMap<Name, usize>,
}

type Done = Result<(), String>;

impl Writer {
    /// (seven bits a byte, the last one's highest bit 0)
    fn number(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.out.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.out.push(n as u8);
    }

    fn name(&mut self, name: &str) {
        let next = self.places.len();
        let place = *self.places.entry(name.into()).or_insert(next);
        if place == next {
            self.names.push(name.into());
        }
        self.number(place as u64);
    }

    fn all<T>(&mut self, all: &[T], mut each: impl FnMut(&mut Self, &T) -> Done) -> Done {
        self.number(all.len() as u64);
        all.iter().try_for_each(|one| each(self, one))
    }

    fn maybe<T>(&mut self, one: Option<&T>, each: impl FnOnce(&mut Self, &T) -> Done) -> Done {
        self.out.push(u8::from(one.is_some()));
        one.map_or(Ok(()), |one| each(self, one))
    }

    fn operator(&mut self, op: &Token) -> Done {
        self.out.push(OPERATORS.iter().position(|o| o == op).ok_or_else(|| format!("{op:?}"))? as u8);
        Ok(())
    }

    fn ty(&mut self, ty: &Type) -> Done {
        if let Some(word) = WORDS.iter().position(|w| w == ty) {
            self.out.push(word as u8);
            return Ok(());
        }
        let mut one = |which: usize, inner: &Type| {
            self.out.push((WORDS.len() + which) as u8);
            self.ty(inner)
        };
        match ty {
            Type::Pointer(inner) => one(0, inner),
            Type::Array(inner, n) => {
                one(1, inner)?;
                self.number(*n as u64);
                Ok(())
            }
            other => Err(format!("{other:?}")),
        }
    }

    fn literal(&mut self, literal: &Literal) {
        match literal {
            Literal::Int(n) => {
                self.out.push(0);
                self.number((*n << 1 ^ *n >> 63) as u64);
            }
            Literal::Float(x) => {
                self.out.push(1);
                self.out.extend(x.to_bits().to_le_bytes());
            }
            Literal::String(text) => {
                self.out.push(2);
                self.name(text);
            }
            Literal::Char(c) => {
                self.out.push(3);
                self.number(u64::from(*c));
            }
        }
    }

    fn expr(&mut self, e: &Expr) -> Done {
        match e {
            Expr::Literal(literal) => self.literal(literal),
            Expr::Variable(name) => {
                self.out.push(4);
                self.name(name);
            }
            Expr::Binary { left, op, right } => {
                self.out.push(5);
                self.operator(op)?;
                self.expr(left)?;
                self.expr(right)?;
            }
            Expr::Unary { op, expr } => {
                self.out.push(6);
                self.operator(op)?;
                self.expr(expr)?;
            }
            Expr::Call { name, args } => {
                self.out.push(7);
                self.name(name);
                self.all(args, Self::expr)?;
            }
            Expr::Sizeof(ty) => {
                self.out.push(8);
                self.ty(ty)?;
            }
            Expr::At { expr, at } => {
                self.out.push(9);
                self.name(at);
                self.expr(expr)?;
            }
            Expr::Cast { expr, ty } => {
                self.out.push(10);
                self.ty(ty)?;
                self.expr(expr)?;
            }
            Expr::Bounds { index, at } => {
                self.out.push(11);
                self.name(at);
                self.expr(index)?;
            }
            Expr::Ternary { cond, then, otherwise } => {
                self.out.push(12);
                self.expr(cond)?;
                self.expr(then)?;
                self.expr(otherwise)?;
            }
            other => return Err(format!("{other:?}")),
        }
        Ok(())
    }

    fn nodes(&mut self, nodes: &[IRNode]) -> Done {
        self.all(nodes, Self::node)
    }

    fn node(&mut self, node: &IRNode) -> Done {
        match node {
            IRNode::Function { name, params, return_type, body } => {
                self.out.push(0);
                self.name(name);
                self.all(params, |to, (param, ty)| {
                    to.name(param);
                    to.ty(ty)
                })?;
                self.ty(return_type)?;
                self.nodes(body)
            }
            IRNode::VarDecl(locals) => {
                self.out.push(1);
                self.all(locals, |to, local| {
                    if local.data.is_some() {
                        return Err(format!("{local:?}"));
                    }
                    to.name(&local.name);
                    to.ty(&local.ty)?;
                    to.maybe(local.init.as_ref(), |to, init| {
                        to.literal(init);
                        Ok(())
                    })
                })
            }
            IRNode::Assign { name, value } => {
                self.out.push(2);
                self.name(name);
                self.expr(value)
            }
            IRNode::Loop { cond, body, step } => {
                self.out.push(3);
                self.maybe(cond.as_ref(), Self::expr)?;
                self.nodes(body)?;
                self.nodes(step)
            }
            IRNode::Break(n) => {
                self.out.push(4);
                self.number(*n as u64);
                Ok(())
            }
            IRNode::Continue(n) => {
                self.out.push(5);
                self.number(*n as u64);
                Ok(())
            }
            IRNode::If { cond, then_branch, else_branch } => {
                self.out.push(6);
                self.expr(cond)?;
                self.nodes(then_branch)?;
                self.maybe(else_branch.as_ref(), |to, other| to.nodes(other))
            }
            IRNode::Call { name, args } => {
                self.out.push(7);
                self.name(name);
                self.all(args, Self::expr)
            }
            IRNode::Return(value) => {
                self.out.push(8);
                self.maybe(value.as_ref(), Self::expr)
            }
            IRNode::Eval(e) => {
                self.out.push(9);
                self.expr(e)
            }
            IRNode::Store { dst, value } => {
                self.out.push(10);
                self.expr(dst)?;
                self.expr(value)
            }
            other @ IRNode::Print { .. } => Err(format!("{other:?}")),
        }
    }
}

struct Reader {
    left: &'static [u8],
    names: Vec<&'static str>,
}

impl Reader {
    fn byte(&mut self) -> usize {
        let (byte, left) = self.left.split_first().expect("more of a saved function");
        self.left = left;
        usize::from(*byte)
    }

    fn number(&mut self) -> u64 {
        let (mut n, mut at) = (0, 0);
        loop {
            let byte = self.byte() as u64;
            n |= (byte & 0x7f) << at;
            if byte < 0x80 {
                return n;
            }
            at += 7;
        }
    }

    fn name(&mut self) -> String {
        let place = self.number() as usize;
        self.names[place].to_string()
    }

    fn all<T>(&mut self, mut each: impl FnMut(&mut Self) -> T) -> Vec<T> {
        let count = self.number();
        (0..count).map(|_| each(self)).collect()
    }

    fn maybe<T>(&mut self, each: impl FnOnce(&mut Self) -> T) -> Option<T> {
        (self.byte() == 1).then(|| each(self))
    }

    fn operator(&mut self) -> Token {
        OPERATORS[self.byte()].clone()
    }

    fn ty(&mut self) -> Type {
        let which = self.byte();
        match which.checked_sub(WORDS.len()) {
            None => WORDS[which].clone(),
            Some(0) => Type::Pointer(Box::new(self.ty())),
            Some(1) => Type::Array(Box::new(self.ty()), self.number() as usize),
            Some(other) => unreachable!("type {other} of a saved function"),
        }
    }

    fn literal(&mut self, which: usize) -> Literal {
        match which {
            0 => {
                let n = self.number();
                Literal::Int((n >> 1) as i64 ^ -((n & 1) as i64))
            }
            1 => {
                let (bits, left) = self.left.split_first_chunk::<8>().expect("more of a saved function");
                self.left = left;
                Literal::Float(f64::from_bits(u64::from_le_bytes(*bits)))
            }
            2 => Literal::String(self.name().into()),
            _ => Literal::Char(self.number() as u32),
        }
    }

    fn expr(&mut self) -> Expr {
        match self.byte() {
            which @ 0..=3 => Expr::Literal(self.literal(which)),
            4 => Expr::Variable(self.name().into()),
            5 => {
                let op = self.operator();
                let left = self.expr().into();
                Expr::Binary { left, op, right: self.expr().into() }
            }
            6 => {
                let op = self.operator();
                Expr::Unary { op, expr: self.expr().into() }
            }
            7 => {
                let name = self.name();
                Expr::Call { name: name.into(), args: self.all(Self::expr) }
            }
            8 => Expr::Sizeof(self.ty()),
            9 => {
                let at = self.name();
                Expr::At { expr: self.expr().into(), at: at.into() }
            }
            10 => {
                let ty = self.ty();
                Expr::Cast { expr: self.expr().into(), ty }
            }
            11 => {
                let at = self.name();
                Expr::Bounds { index: self.expr().into(), at: at.into() }
            }
            12 => {
                let cond = self.expr().into();
                let then = self.expr().into();
                Expr::Ternary { cond, then, otherwise: self.expr().into() }
            }
            other => unreachable!("expression {other} of a saved function"),
        }
    }

    fn nodes(&mut self) -> Vec<IRNode> {
        self.all(Self::node)
    }

    fn node(&mut self) -> IRNode {
        match self.byte() {
            0 => {
                let name = self.name();
                let params = self.all(|from| (from.name().into(), from.ty()));
                let return_type = self.ty();
                IRNode::Function { name: name.into(), params, return_type, body: self.nodes() }
            }
            1 => IRNode::VarDecl(self.all(|from| {
                let (name, ty) = (from.name(), from.ty());
                let init = from.maybe(|from| {
                    let which = from.byte();
                    from.literal(which)
                });
                Local { name: name.into(), ty, init, data: None }
            })),
            2 => {
                let name = self.name();
                IRNode::Assign { name: name.into(), value: self.expr() }
            }
            3 => {
                let cond = self.maybe(Self::expr);
                let body = self.nodes();
                IRNode::Loop { cond, body, step: self.nodes() }
            }
            4 => IRNode::Break(self.number() as usize),
            5 => IRNode::Continue(self.number() as usize),
            6 => {
                let cond = self.expr();
                let then_branch = self.nodes();
                IRNode::If { cond, then_branch, else_branch: self.maybe(Self::nodes) }
            }
            7 => {
                let name = self.name();
                IRNode::Call { name: name.into(), args: self.all(Self::expr) }
            }
            8 => IRNode::Return(self.maybe(Self::expr)),
            9 => IRNode::Eval(self.expr()),
            10 => {
                let dst = self.expr();
                IRNode::Store { dst, value: self.expr() }
            }
            other => unreachable!("statement {other} of a saved function"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A function of every kind of statement and expression there is once a program is lowered comes back as it was.
    #[test]
    fn a_saved_function_comes_back_as_it_was() {
        let var = |name: &str| Expr::Variable(name.to_string());
        let int = |n: i64| Expr::Literal(Literal::Int(n));
        let mut body = vec![
            IRNode::VarDecl(vec![
                Local { name: "f_a_var".to_string(), ty: Type::Array(Box::new(Type::Pointer(Box::new(Type::U8))), 300), init: None, data: None },
                Local { name: "f_b_var".to_string(), ty: Type::Float, init: Some(Literal::Float(-0.0)), data: None },
            ]),
            IRNode::Loop {
                cond: Some(Expr::Binary { left: var("f_a_var").into(), op: Token::Less, right: int(i64::MIN).into() }),
                body: vec![IRNode::Continue(0), IRNode::Break(1)],
                step: vec![IRNode::Assign { name: "f_a_var".to_string(), value: Expr::Unary { op: Token::Tilde, expr: int(i64::MAX).into() } }],
            },
            IRNode::Loop { cond: None, body: Vec::new(), step: Vec::new() },
            IRNode::If { cond: Expr::Literal(Literal::Char(0x1f600)), then_branch: vec![IRNode::Return(None)], else_branch: Some(Vec::new()) },
            IRNode::Call { name: "g".to_string(), args: vec![Expr::Literal(Literal::String("a\0\"é".to_string())), Expr::Sizeof(Type::I128)] },
            IRNode::Eval(Expr::At { expr: Expr::Call { name: "h".to_string(), args: Vec::new() }.into(), at: "a.sf:1:2".to_string() }),
            IRNode::Store { dst: Expr::Cast { expr: var("f_a_var").into(), ty: Type::Pointer(Box::new(Type::I64)) }, value: Expr::Bounds { index: int(-1).into(), at: String::new() } },
            IRNode::Return(Some(Expr::Ternary { cond: int(0).into(), then: int(127).into(), otherwise: int(-129).into() })),
        ];
        body.extend(OPERATORS.iter().map(|op| IRNode::Eval(Expr::Binary { left: int(1).into(), op: op.clone(), right: int(2).into() })));
        body.push(IRNode::VarDecl(WORDS.iter().map(|ty| Local { name: format!("{ty:?}"), ty: ty.clone(), init: None, data: None }).collect()));
        let function = IRNode::Function { name: "f".to_string(), params: vec![("a".to_string(), Type::Bool)], return_type: Type::Void, body };
        let bytes: &'static [u8] = Box::leak(write(&function).expect("all of it can be written").into_boxed_slice());
        assert_eq!(format!("{:?}", read(bytes)), format!("{function:?}"));
        assert!(write(&IRNode::Print { args: Vec::new(), newline: true }).is_err());
    }
}
