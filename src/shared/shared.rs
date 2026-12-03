use crate::frontend::Type;

pub const VAR_NAME_EXTENSION: &str = "_var";

pub fn size_of_type(t: &Type) -> i64 {
    match t {
        Type::Int    => 4,
        Type::Float  => 8,
        Type::Char | Type::F32 => 4,
        Type::I8 | Type::U8 => 1,
        Type::String => 4,   // pointer size—adjust if you prefer
        Type::Void | Type::Infer | Type::Auto => 0, // rejected by the parser
        Type::Pointer(_) => 4, // 32-bit targets; 64-bit code uses the target's pointer size
    }
}
