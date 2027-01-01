//! `memcpy`, `memmove` and `memset` of so few bytes that they're read and written where the program says so, not by a call.
//!
//! C has no other way to say "these bytes, as that number": a program's readers of files and packets are full of
//! `memcpy(&x, p, 4)`, and its structs start out as `memset(s, 0, sizeof *s)`.

use super::clib::OWN;
use super::types::*;
use super::value::*;
use super::{R, Reader};
use crate::frontend::lower::{COPY, ZERO};
use crate::frontend::{IRNode, Type};

/// The most bytes made this way.
const MOST: i64 = 64;

/// `memcpy` and `memcmp` for a number of bytes that isn't known here (`include/copies.c`), and whether a program uses it (`Reader::formatter`).
pub const COPIES: &str = include_str!("include/copies.c");
pub const USED: u8 = 16;

/// Whether function `name` is one of these.
pub fn is_one(name: &str) -> bool {
    matches!(name, "memcpy" | "memmove" | "memset")
}

impl Reader<'_> {
    /// What a call of `name` with `args` gives, if it's one of these with a size known now, and few enough; it's done then.
    pub fn few_bytes(&mut self, name: &str, args: &[E], returns: Ty, at: u32) -> R<Option<E>> {
        debug_assert!(!name.contains(OWN));
        let [to, with, E { v: V::Int(size), .. }] = args else { return Ok(None) };
        let size = *size;
        if !(1..=MOST).contains(&size) {
            return Ok(None);
        }
        let number = match size {
            1 => Some(UCHAR),
            2 => Some(USHORT),
            4 => Some(UINT),
            8 => Some(ULLONG),
            _ => None,
        };
        let fill = if name == "memset" { if let V::Int(byte) = with.v { Some(byte as u8) } else { return Ok(None) } } else { None };
        if number.is_none() && (name == "memmove" || fill.is_some_and(|byte| byte != 0)) {
            return Ok(None);
        }
        let held = |of: &mut Self, e: &E| {
            let a = of.held(e);
            if matches!(&a.base, Base::At(x, _) if calls(x)) { of.kept_address(a) } else { a }
        };
        let there = held(self, to);
        let from = if fill.is_none() { Some(held(self, with)) } else { None };
        // (a variable of as many bytes that's a whole number is read or written as what it is: it needs no place in memory)
        let whole = |of: &Self, a: &Addr| match &a.base {
            Base::Var(_, ty, false) if a.off == 0 => {
                let ty = of.types.plain(*ty);
                (matches!(ty, CHAR | SCHAR | UCHAR | SHORT | USHORT | INT | UINT | LONG | ULONG | LLONG | ULLONG) && of.types.size(ty) == Some(size)).then_some(ty)
            }
            _ => None,
        };
        if let Some(number) = number {
            let ty = whole(self, &there).or_else(|| whole(self, from.as_ref()?)).unwrap_or(number);
            let place = self.place(there.clone(), ty, at);
            let value = match (from, fill) {
                (Some(from), _) => self.place(from, ty, at),
                (None, byte) => {
                    let all = u64::from(byte.unwrap_or(0)) * (u64::MAX / 255);
                    let n = self.types.wrap(all as i64, ty);
                    self.e(V::Int(n), ty, at)
                }
            };
            self.write(&place, &value);
        } else {
            let of = area(size as usize);
            let to = self.address(&there, &of);
            let node = match from {
                Some(from) => {
                    let from = self.address(&from, &of);
                    IRNode::Call { name: COPY.into(), args: vec![to, cast(from, pointer(Type::Float)), int(size)] }
                }
                None => IRNode::Call { name: ZERO.into(), args: vec![cast(to, pointer(Type::Float)), int(size)] },
            };
            self.put(node);
        }
        Ok(Some(self.e(V::Ptr(there), returns, at)))
    }
}
