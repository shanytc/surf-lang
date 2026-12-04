//! 32-bit x86 code generator (windows-x86, linux-x86), shared by the MASM, NASM and FASM backends.
//!
//! It walks the IR and decides which instructions to emit; everything assembler- and
//! OS-specific (operand syntax, directives, symbol names, object format) goes through
//! `Dialect`, so every backend gets each feature and fix at the same time.
//!
//! Floats use the x87 FPU (MASM32's assembler has no SSE2), set to 53-bit precision so results
//! match the 64-bit targets' SSE2 and C's doubles: a float expression leaves its value in st(0),
//! and every other float waits on the CPU stack, so the FPU stack is empty at every call, as C
//! requires. Floats are returned in st(0), as C does. Operands come from memory, so no x87
//! register is ever named (MASM and NASM write those differently).

use crate::backend::common::{self, Functions, Shown, VarKind};
use crate::backend::dialect::Dialect;
use crate::frontend::runtime;
use crate::frontend::types::{c_double_function, Ty, Types};
use crate::frontend::{Expr, IRNode, Literal, PrintArg, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;
use std::collections::{BTreeSet, HashMap};

/// The FPU control word Sulfur programs run with: round to nearest, 53-bit (double) precision,
/// exceptions masked (Windows' default; Linux starts with 64-bit precision).
const FPU_CONTROL: u32 = 0x27F;

#[derive(Debug, Clone)]
struct Slot {
    offset: i32, // relative to EBP: params are positive, locals negative
    kind: VarKind,
    /// a global variable's symbol (its place is in the data section, not the frame)
    global: Option<String>,
}

impl Slot {
    fn local(offset: i32, kind: VarKind) -> Slot {
        Slot { offset, kind, global: None }
    }

    /// memory operand for this slot, e.g. `[ebp-4]`; `extra` addresses inside the slot
    fn at(&self, extra: i32) -> String {
        if let Some(symbol) = &self.global {
            return if extra == 0 { format!("[{symbol}]") } else { format!("[{symbol}+{extra}]") };
        }
        let off = self.offset + extra;
        if off < 0 { format!("[ebp-{}]", -off) } else { format!("[ebp+{}]", off) }
    }
}

/// Stack frame layout of one function.
///
/// ```text
/// [ebp+12]  param 1 (a float takes 8 bytes)
/// [ebp+8]   param 0
/// [ebp+4]   return address
/// [ebp]     saved ebp
/// [ebp-4]   saved ebx (callee-saved in every 32-bit C ABI; the code uses it as a scratch register)
/// [ebp-8]   local 0 (a `float` takes 8 bytes)
/// ...
/// ```
/// The frame is padded so the stack is 16-byte aligned in the body, as 32-bit Linux requires at
/// every call (Windows only needs 4).
struct Frame {
    slots: HashMap<String, Slot>,
    size: u32,
    /// `f32` parameters, which arrive as doubles and are made 4-byte on entry
    singles: Vec<Slot>,
}

impl Frame {
    fn new(func_name: &str, params: &[(String, Type)], body: &[IRNode], types: &Types, globals: &[common::Global]) -> Frame {
        let mut slots: HashMap<String, Slot> = globals
            .iter()
            .map(|g| (g.name.clone(), Slot { offset: 0, kind: g.kind, global: Some(g.symbol.clone()) }))
            .collect();
        let mut singles = Vec::new();

        // cdecl: caller pushes args right-to-left, so param i lives above param i - 1
        let mut offset = 8;
        for (param, ty) in params {
            let name = format!("{func_name}_{param}{VAR_NAME_EXTENSION}");
            let slot = Slot::local(offset, VarKind::of(ty, None));
            let ty = types.var(&name).resolved();
            if ty == Ty::F32 {
                singles.push(slot.clone());
            }
            offset += if ty.is_float() { 8 } else { 4 };
            slots.insert(name, slot);
        }

        // every `let` anywhere in the body gets its own slot below the saved ebx
        let mut size: u32 = 4;
        for (name, kind, area) in common::locals(body) {
            let float = kind == VarKind::Float || types.var(&name).resolved() == Ty::Float;
            // an area (a struct's bytes) takes whole 4-byte slots
            size += match area {
                Some(bytes) => (bytes.max(1) as u32).div_ceil(4) * 4,
                None if float => 8,
                None => 4,
            };
            slots.insert(name, Slot::local(-(size as i32), kind));
        }

        Frame { slots, size, singles }
    }

    fn slot(&self, name: &str) -> Slot {
        self.slots
            .get(name)
            .unwrap_or_else(|| panic!("Variable '{}' not found in declarations", name))
            .clone()
    }
}

/// Generate a complete assembly file in `dialect`; returns (source, libraries to link).
pub fn generate(
    nodes:     &[IRNode],
    functions: &Functions,
    dialect:   Dialect,
) -> (String, Vec<String>) {
    let types = Types::infer(nodes);

    // code first: codegen interns every literal it uses, so the data section is complete afterwards
    let mut cg = CodeGen {
        d: dialect,
        functions,
        types: &types,
        literals: Vec::new(),
        literal_ids: HashMap::new(),
        labels: 0,
        out: String::new(),
        depth: 0,
        loops: Vec::new(),
        returns: Type::Void,
        returns_ty: Ty::Void,
        runtime: BTreeSet::new(),
        c_functions: Vec::new(),
        globals: common::globals(nodes, dialect),
    };

    // the program's functions, then the runtime functions they use, which may use others
    let mut emitted: Vec<&IRNode> = Vec::new();
    for n in nodes {
        if let IRNode::Function { name, params, return_type, body } = n
            && !runtime::is_runtime(name)
        {
            cg.function(name, params, return_type, body);
            emitted.push(n);
        }
    }
    let mut done = BTreeSet::new();
    while let Some(wanted) = cg.runtime.iter().find(|f| !done.contains(*f)).cloned() {
        done.insert(wanted.clone());
        let node = common::function_named(nodes, &wanted);
        if let IRNode::Function { name, params, return_type, body } = node {
            cg.function(name, params, return_type, body);
        }
        emitted.push(node);
    }
    let console = common::main_sets_utf8(dialect.target) && functions.contains_key("main");
    if console {
        cg.restore_console();
    }

    let (mut externs, mut libraries) = common::externs_and_libraries(&emitted, functions, dialect);
    for f in &cg.c_functions {
        common::add_extern(f, dialect.target, &mut externs, &mut libraries);
    }
    let globals: Vec<String> = if console { vec![dialect.function_symbol(common::CODE_PAGE_GLOBAL)] } else { Vec::new() };
    let mut asm = dialect.file_header(&externs, &libraries);
    asm.push_str(&common::data_section(dialect, &cg.literals, &globals, &cg.globals));
    asm.push_str(dialect.code_section());
    asm.push_str(&cg.out);
    asm.push_str(&dialect.file_footer(&externs));
    (asm, libraries)
}

struct CodeGen<'a> {
    d: Dialect,
    functions: &'a Functions,
    types: &'a Types,
    /// `db` operands of each literal; literal `i` is labelled `lit{i}`
    literals: Vec<String>,
    literal_ids: HashMap<String, usize>,
    labels: usize,
    out: String,
    /// bytes pushed since the frame was set up (the body starts 16-byte aligned)
    depth: u32,
    /// the loops around the current statement, innermost last: (`continue` label, `break` label)
    loops: Vec<(String, String)>,
    /// the current function's return type, as written and as worked out
    returns: Type,
    returns_ty: Ty,
    /// runtime functions called so far (see `frontend::runtime`)
    runtime: BTreeSet<String>,
    /// C functions the generated code calls by itself (`fmod` for `%` on floats)
    c_functions: Vec<String>,
    /// the program's global variables
    globals: Vec<common::Global>,
}

impl CodeGen<'_> {
    /// Emit one instruction line.
    fn emit(&mut self, instr: &str) {
        self.out.push_str("    ");
        self.out.push_str(instr);
        self.out.push('\n');
    }

    fn place_label(&mut self, label: &str) {
        self.out.push_str(label);
        self.out.push_str(":\n");
    }

    fn new_label(&mut self) -> String {
        let label = format!("label_{}", self.labels);
        self.labels += 1;
        label
    }

    /// Label of a data literal with these `db` operands (deduplicated).
    fn literal(&mut self, operands: &str) -> String {
        let next = self.literals.len();
        let id = *self.literal_ids.entry(operands.to_string()).or_insert(next);
        if id == next {
            self.literals.push(operands.to_string());
        }
        format!("lit{id}")
    }

    fn string_literal(&mut self, s: &str) -> String {
        self.literal(&common::encode_string(s))
    }

    /// Symbol to `call`: a Sulfur function or a C runtime function.
    fn call_target(&self, name: &str) -> String {
        if self.functions.contains_key(name) {
            self.d.function_symbol(name)
        } else {
            self.d.extern_symbol(common::c_function(name, self.d.target))
        }
    }

    /// The type of variable `name`.
    fn var_ty(&self, name: &str, frame: &Frame) -> Ty {
        match frame.slot(name).kind {
            VarKind::Float => Ty::Float,
            VarKind::Str => Ty::Str,
            VarKind::Int => self.types.var(name).resolved(),
        }
    }

    fn function(&mut self, name: &str, params: &[(String, Type)], return_type: &Type, body: &[IRNode]) {
        let d = self.d;
        let symbol = d.function_symbol(name);
        self.out.push_str(&d.function_start(&symbol));
        self.emit("push ebp");
        self.emit("mov ebp, esp");
        self.emit("push ebx");

        // params are read in place; reserve room for locals, padded so that
        // return address + ebp + ebx + locals is a multiple of 16
        let frame = Frame::new(name, params, body, self.types, &self.globals);
        self.returns = return_type.clone();
        self.returns_ty = self.types.returns(name).resolved();
        let locals = frame.size - 4;
        let reserve = locals + (4 + 16 - locals % 16) % 16;
        self.emit(&format!("sub esp, {reserve}"));
        self.depth = 0;
        for slot in &frame.singles {
            self.emit(&format!("fld {}", d.qword(&slot.at(0))));
            self.emit(&format!("fstp {}", d.dword(&slot.at(0))));
        }

        if name == "main" {
            // doubles, rounded to nearest, whatever the system's default
            self.emit("sub esp, 4");
            self.emit(&format!("mov {}, {FPU_CONTROL}", d.dword("[esp]")));
            self.emit(&format!("fldcw {}", d.word("[esp]")));
            self.emit("add esp, 4");
        }
        if name == "main" && common::main_sets_utf8(d.target) {
            // the console reads what's printed as UTF-8 until the program ends (see
            // common::UTF8_CODE_PAGE)
            let saved = d.dword(&format!("[{}]", d.function_symbol(common::CODE_PAGE_GLOBAL)));
            self.emit(&format!("call {}", d.extern_symbol(common::GET_CODE_PAGE)));
            self.emit(&format!("mov {saved}, eax"));
            self.winapi_call(common::SET_CODE_PAGE, &common::UTF8_CODE_PAGE.to_string());
            let pad = self.align_call(4);
            self.emit(&format!("push {}", d.address_of(&d.function_symbol(common::RESTORE_CONSOLE))));
            self.emit(&format!("call {}", d.extern_symbol("atexit")));
            self.emit(&format!("add esp, {}", 4 + pad));
            self.depth -= pad;
        }

        // every `return` jumps to the epilogue
        let tail = self.new_label();
        for stmt in body {
            self.stmt(stmt, &frame, &tail);
        }

        // drop a final `jmp tail`: the epilogue follows immediately
        let needle = format!("    jmp {tail}\n");
        if self.out.ends_with(&needle) {
            self.out.truncate(self.out.len() - needle.len());
        }

        self.place_label(&tail);
        // a void function returns 0
        if matches!(return_type, Type::Void) {
            self.emit("xor eax, eax");
        }
        if name == "main" && common::main_calls_exit(d.target) {
            // exit(eax): see main_calls_exit
            self.align_call(4);
            self.emit("push eax");
            self.emit(&format!("call {}", d.extern_symbol("exit")));
            self.out.push_str(&d.function_end(&symbol));
            return;
        }
        let saved_ebx = d.dword("[ebp-4]");
        self.emit(&format!("mov ebx, {saved_ebx}"));
        self.emit("mov esp, ebp");
        self.emit("pop ebp");
        self.emit("ret");
        self.out.push_str(&d.function_end(&symbol));
    }

    /// The function `main` registers with `atexit` on Windows: writes out what was printed while
    /// the console reads UTF-8, then gives the console back its code page.
    fn restore_console(&mut self) {
        let d = self.d;
        let symbol = d.function_symbol(common::RESTORE_CONSOLE);
        let saved = d.dword(&format!("[{}]", d.function_symbol(common::CODE_PAGE_GLOBAL)));
        self.out.push_str(&d.function_start(&symbol));
        self.emit("push ebp");
        self.emit("mov ebp, esp");
        self.emit("push 0");
        self.emit(&format!("call {}", d.extern_symbol("fflush")));
        self.emit("add esp, 4");
        self.emit(&format!("push {saved}"));
        self.emit(&format!("call {}", d.extern_symbol(common::SET_CODE_PAGE))); // removes its argument
        self.emit("mov esp, ebp");
        self.emit("pop ebp");
        self.emit("ret");
        self.out.push_str(&d.function_end(&symbol));
    }

    /// Call the Windows function `symbol` with one 4-byte argument; it removes the argument itself
    /// (stdcall).
    fn winapi_call(&mut self, symbol: &str, arg: &str) {
        let pad = self.align_call(4);
        self.emit(&format!("push {arg}"));
        self.emit(&format!("call {}", self.d.extern_symbol(symbol)));
        if pad > 0 {
            self.emit(&format!("add esp, {pad}"));
        }
        self.depth -= pad;
    }

    /// `eax = ebx ± eax * size`: a pointer plus an index scaled by the size of its elements
    fn ptr_add(&mut self, op: &Token, size: i64) {
        self.emit(&format!("imul eax, {size}"));
        match op {
            Token::Plus => self.emit("add eax, ebx"),
            Token::Minus => {
                self.emit("sub ebx, eax");
                self.emit("mov eax, ebx");
            }
            _ => unreachable!(),
        }
    }

    /// eax = the address `left ± right` (for `*(left ± right)` and `left[right]`): the pointer
    /// plus the index scaled by its element size. A base whose type isn't known points to ints.
    /// Returns the type stored there.
    fn index_address(&mut self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) -> Ty {
        let (lt, rt) = (self.types.of(left), self.types.of(right));
        self.operands(left, right, frame); // ebx = left, eax = right
        if *op == Token::Plus && rt.is_ptr() && !lt.is_ptr() {
            // index + pointer
            self.emit(&format!("imul ebx, {}", element_size(&rt)));
            self.emit("add eax, ebx");
            rt.pointee()
        } else {
            self.ptr_add(op, element_size(&lt));
            lt.pointee()
        }
    }

    /// eax = the address `*expr` refers to; returns the type stored there.
    fn address_of_deref(&mut self, expr: &Expr, frame: &Frame) -> Ty {
        match expr {
            // *(ptr ± idx): scaled address, no dereference
            Expr::Binary { left, op, right } if matches!(op, Token::Plus | Token::Minus) => self.index_address(left, op, right, frame),
            // *ptr: the pointer itself
            _ => {
                self.expr(expr, frame);
                self.types.of(expr).pointee()
            }
        }
    }

    /// eax = variable `name`, an int, character, byte or pointer: bytes are read at their size,
    /// so a store through a pointer to the variable (which writes only one byte) is seen whole.
    fn load_var(&mut self, name: &str, frame: &Frame) {
        let d = self.d;
        let slot = frame.slot(name);
        match self.var_ty(name, frame) {
            Ty::U8 => self.emit(&format!("movzx eax, {}", d.byte(&slot.at(0)))),
            Ty::I8 => self.emit(&format!("movsx eax, {}", d.byte(&slot.at(0)))),
            // ints/pointers hold their value; string vars hold the literal's address
            _ => self.emit(&format!("mov eax, {}", d.dword(&slot.at(0)))),
        }
    }

    /// Make eax a value of type `ty`: a byte keeps only its low 8 bits.
    fn narrow(&mut self, ty: &Type) {
        match ty {
            Type::U8 => self.emit("movzx eax, al"),
            Type::I8 => self.emit("movsx eax, al"),
            _ => {}
        }
    }

    /// `left` into ebx and `right` into eax
    fn operands(&mut self, left: &Expr, right: &Expr, frame: &Frame) {
        self.expr(left, frame);
        self.emit("push eax");
        self.depth += 4;
        self.expr(right, frame);
        self.emit("pop ebx");
        self.depth -= 4;
    }

    /// Before pushing `bytes` of arguments: pad the stack so it is 16-byte aligned at the call.
    /// Returns the padding, to be removed with the arguments.
    fn align_call(&mut self, bytes: u32) -> u32 {
        let pad = (16 - (self.depth + bytes) % 16) % 16;
        if pad > 0 {
            self.emit(&format!("sub esp, {pad}"));
            self.depth += pad;
        }
        pad
    }

    // ------------------------------------------------------------------ floats

    /// Move st(0) to the CPU stack (8 bytes).
    fn push_float(&mut self) {
        self.emit("sub esp, 8");
        self.emit(&format!("fstp {}", self.d.qword("[esp]")));
        self.depth += 8;
    }

    /// Drop `bytes` from the CPU stack.
    fn drop_stack(&mut self, bytes: u32) {
        self.emit(&format!("add esp, {bytes}"));
        self.depth -= bytes;
    }

    /// Round st(0) to an `f32`'s precision.
    fn round_single(&mut self) {
        let d = self.d;
        self.emit("sub esp, 4");
        self.emit(&format!("fstp {}", d.dword("[esp]")));
        self.emit(&format!("fld {}", d.dword("[esp]")));
        self.emit("add esp, 4");
    }

    /// st(0) = the float of type `ty` at memory operand `at`.
    fn load_float(&mut self, ty: &Ty, at: &str) {
        let mem = if *ty == Ty::F32 { self.d.dword(at) } else { self.d.qword(at) };
        self.emit(&format!("fld {mem}"));
    }

    /// Move st(0) into a float of type `ty` at memory operand `at`.
    fn store_float(&mut self, ty: &Ty, at: &str) {
        let mem = if *ty == Ty::F32 { self.d.dword(at) } else { self.d.qword(at) };
        self.emit(&format!("fstp {mem}"));
    }

    /// Evaluate the float `expr` into st(0) (an int is converted).
    fn float(&mut self, expr: &Expr, frame: &Frame) {
        let d = self.d;
        let ty = self.types.of(expr).resolved();
        if !ty.is_float() {
            self.expr(expr, frame);
            self.emit("push eax");
            self.emit(&format!("fild {}", d.dword("[esp]")));
            self.emit("add esp, 4");
            return;
        }
        match expr {
            Expr::Literal(Literal::Float(f)) => {
                let bits = f.to_bits();
                self.emit(&format!("push {}", (bits >> 32) as u32));
                self.emit(&format!("push {}", bits as u32));
                self.emit(&format!("fld {}", d.qword("[esp]")));
                self.emit("add esp, 8");
            }
            Expr::Variable(name) => {
                let ty = self.var_ty(name, frame);
                self.load_float(&ty, &frame.slot(name).at(0));
            }
            Expr::Unary { op: Token::Minus, expr } => {
                self.float(expr, frame);
                self.emit("fchs");
            }
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => self.float_binary(left, op, right, Some(at), frame),
                other => self.float(other, frame),
            },
            Expr::Binary { left, op, right } => self.float_binary(left, op, right, None, frame),
            Expr::Ternary { cond, then, otherwise } => {
                let (other, end) = (self.new_label(), self.new_label());
                self.truth(cond, frame);
                self.emit("cmp eax, 0");
                self.emit(&format!("je {other}"));
                self.float(then, frame);
                self.emit(&format!("jmp {end}"));
                self.place_label(&other);
                self.float(otherwise, frame);
                self.place_label(&end);
            }
            Expr::Call { name, args } => self.call(name, args, frame),
            Expr::Cast { expr, ty } => {
                self.float(expr, frame);
                if *ty == Type::F32 {
                    self.round_single();
                }
            }
            Expr::Unary { op: Token::Star, expr } => {
                let loaded = self.address_of_deref(expr, frame);
                self.load_float(&loaded, "[eax]");
            }
            _ => panic!("Unsupported float expression for x86 generation: {:?}", expr),
        }
    }

    /// Both sides as doubles on the CPU stack: `[esp+8]` = left, `[esp]` = right.
    fn float_operands(&mut self, left: &Expr, right: &Expr, frame: &Frame) {
        self.float(left, frame);
        self.push_float();
        self.float(right, frame);
        self.push_float();
    }

    /// st(0) = `left op right` for `+ - * / %` with a float side (or `/`, which divides exactly).
    /// `at` is where a division is written, for the error when it divides by zero.
    fn float_binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&String>, frame: &Frame) {
        let d = self.d;
        self.float_operands(left, right, frame);
        let (l, r) = (d.qword("[esp+8]"), d.qword("[esp]"));
        if let (Some(at), Token::Slash | Token::Percent) = (at, op) {
            // 0.0 (or -0.0) on the right; NaN is no zero
            let fine = self.new_label();
            self.emit("fldz");
            self.emit(&format!("fcomp {r}"));
            self.emit("fnstsw ax");
            self.emit("sahf");
            self.emit(&format!("jne {fine}"));
            self.emit(&format!("jp {fine}"));
            self.division_by_zero(at);
            self.place_label(&fine);
        }
        match op {
            Token::Plus | Token::Minus | Token::Star | Token::Slash => {
                let instr = match op {
                    Token::Plus => "fadd",
                    Token::Minus => "fsub",
                    Token::Star => "fmul",
                    _ => "fdiv",
                };
                self.emit(&format!("fld {l}"));
                self.emit(&format!("{instr} {r}"));
            }
            Token::Percent => {
                // C's fmod(left, right): the remainder has the sign of the left side
                let pad = self.align_call(16);
                self.emit("sub esp, 16");
                self.depth += 16;
                let (from_l, from_r) = (d.qword(&format!("[esp+{}]", 24 + pad)), d.qword(&format!("[esp+{}]", 16 + pad)));
                self.emit(&format!("fld {from_r}"));
                self.emit(&format!("fstp {}", d.qword("[esp+8]")));
                self.emit(&format!("fld {from_l}"));
                self.emit(&format!("fstp {}", d.qword("[esp]")));
                if !self.c_functions.iter().any(|f| f == "fmod") {
                    self.c_functions.push("fmod".to_string());
                }
                self.emit(&format!("call {}", d.extern_symbol("fmod")));
                self.drop_stack(16 + pad);
            }
            _ => unreachable!("not a float operator: {op:?}"),
        }
        self.drop_stack(16);
        if self.types.of(&Expr::Binary { left: Box::new(left.clone()), op: op.clone(), right: Box::new(right.clone()) }) == Ty::F32 {
            self.round_single();
        }
    }

    /// eax = 1 if the comparison `op` holds between the doubles at `[esp+8]` (left) and `[esp]`
    /// (right), else 0. Comparisons with NaN are false, except `!=`.
    fn compare_floats(&mut self, op: &Token) {
        let d = self.d;
        let (l, r) = (d.qword("[esp+8]"), d.qword("[esp]"));
        // fcomp + sahf set CF/ZF like an unsigned compare of st(0) with the operand, and all of
        // CF, ZF, PF for NaN
        let (first, second, set) = match op {
            Token::Less => (&r, &l, "seta"),
            Token::LessEqual => (&r, &l, "setae"),
            Token::Greater => (&l, &r, "seta"),
            Token::GreaterEqual => (&l, &r, "setae"),
            Token::EqualEqual => (&l, &r, "sete"),
            _ => (&l, &r, "setne"),
        };
        self.emit(&format!("fld {first}"));
        self.emit(&format!("fcomp {second}"));
        self.emit("fnstsw ax");
        self.emit("sahf");
        self.emit("mov eax, 0");
        self.emit("mov ecx, 0");
        self.emit(&format!("{set} al"));
        match op {
            Token::EqualEqual => {
                self.emit("setnp cl");
                self.emit("and eax, ecx");
            }
            Token::BangEqual => {
                self.emit("setp cl");
                self.emit("or eax, ecx");
            }
            _ => {}
        }
    }

    /// eax = 1 if `cond` holds, else 0 (or the int itself, which counts as true unless 0). A float
    /// holds unless it's 0.0 (NaN holds, as in C and Python).
    fn truth(&mut self, cond: &Expr, frame: &Frame) {
        if self.types.of(cond).resolved().is_float() {
            self.float(cond, frame);
            self.push_float();
            self.emit("fldz");
            self.emit(&format!("fcomp {}", self.d.qword("[esp]")));
            self.emit("fnstsw ax");
            self.emit("sahf");
            self.emit("mov eax, 0");
            self.emit("mov ecx, 0");
            self.emit("setne al");
            self.emit("setp cl");
            self.emit("or eax, ecx");
            self.drop_stack(8);
        } else {
            self.expr(cond, frame);
        }
    }

    /// Stop the program with `error: division by zero at <at>` (see `runtime::DIVISION_BY_ZERO`).
    fn division_by_zero(&mut self, at: &str) {
        let message = self.string_literal(&format!("error: division by zero at {at}\\n"));
        let pad = self.align_call(4);
        self.emit(&format!("push {}", self.d.address_of(&message)));
        self.runtime.insert(runtime::DIVISION_BY_ZERO.to_string());
        self.emit(&format!("call {}", self.d.function_symbol(runtime::DIVISION_BY_ZERO)));
        self.emit(&format!("add esp, {}", 4 + pad));
        self.depth -= pad;
    }

    // ------------------------------------------------------------------ ints, control flow

    /// `left && right` / `left || right`: `right` is only evaluated when `left` doesn't decide.
    fn logical(&mut self, left: &Expr, op: &Token, right: &Expr, frame: &Frame) {
        let (decided, end) = (self.new_label(), self.new_label());
        let and = *op == Token::AndAnd;
        // && stops at the first false operand, || at the first true one
        let jump = if and { "je" } else { "jne" };
        self.truth(left, frame);
        self.emit("cmp eax, 0");
        self.emit(&format!("{jump} {decided}"));
        self.truth(right, frame);
        self.emit("cmp eax, 0");
        self.emit(&format!("{jump} {decided}"));
        self.emit(&format!("mov eax, {}", u8::from(and)));
        self.emit(&format!("jmp {end}"));
        self.place_label(&decided);
        self.emit(&format!("mov eax, {}", u8::from(!and)));
        self.place_label(&end);
    }

    /// `a < b < c`: each comparison in turn; the first that fails makes the result 0. Compared as
    /// floats if any operand is one.
    fn chain(&mut self, operands: &[Expr], ops: &[Token], frame: &Frame) {
        let d = self.d;
        let (fail, end) = (self.new_label(), self.new_label());
        if operands.iter().any(|e| self.types.of(e).resolved().is_float()) {
            // the current left side waits on the stack
            self.float(&operands[0], frame);
            self.push_float();
            for (i, op) in ops.iter().enumerate() {
                self.float(&operands[i + 1], frame);
                self.push_float();
                self.compare_floats(op);
                // the right side becomes the next comparison's left
                self.emit(&format!("fld {}", d.qword("[esp]")));
                self.emit(&format!("fstp {}", d.qword("[esp+8]")));
                self.drop_stack(8);
                if i + 1 < ops.len() {
                    self.emit("cmp eax, 0");
                    self.emit(&format!("je {fail}"));
                } else {
                    self.emit(&format!("jmp {end}"));
                }
            }
            self.place_label(&fail);
            self.emit("xor eax, eax");
            self.place_label(&end);
            self.drop_stack(8);
            return;
        }
        self.expr(&operands[0], frame);
        for (i, op) in ops.iter().enumerate() {
            self.emit("push eax");
            self.depth += 4;
            self.expr(&operands[i + 1], frame);
            self.emit("pop ebx");
            self.depth -= 4;
            self.emit("cmp ebx, eax");
            if i + 1 < ops.len() {
                // eax keeps this operand: it's the left side of the next comparison
                self.emit(&format!("{} {fail}", common::jump_unless(op)));
            } else {
                self.emit("mov eax, 0");
                self.emit(common::set_if(op));
                self.emit(&format!("jmp {end}"));
            }
        }
        self.place_label(&fail);
        self.emit("xor eax, eax");
        self.place_label(&end);
    }

    /// Push the arguments right to left and call `name`; an int result is in eax, a float in
    /// st(0). Each argument goes as the callee takes it: as a Sulfur function's parameter is typed,
    /// as a C math function's prototype says (an int becomes a double), else by its own type.
    /// Doubles take 8 bytes (an `f32` parameter too; the callee makes it 4-byte).
    fn call(&mut self, name: &str, args: &[Expr], frame: &Frame) {
        // a function the runtime stands in for (see runtime::replacement), or a built-in that
        // depends on its arguments' type (abs, min, max)
        let user = self.functions.contains_key(name) && !runtime::is_runtime(name);
        let name = match runtime::stand_in(name, self.d.target) {
            Some(stand_in) if !user => stand_in,
            _ if runtime::typed_builtin(name) && !user => {
                let call = Expr::Call { name: name.to_string(), args: args.to_vec() };
                runtime::typed_builtin_for(name, self.types.of(&call).resolved().is_float())
            }
            _ => name,
        };
        let params = self.types.param_types(name);
        let signature = c_double_function(name);
        let floats: Vec<bool> = args
            .iter()
            .enumerate()
            .map(|(i, arg)| match (&params, signature) {
                (Some(params), _) => params.get(i).is_some_and(Ty::is_float),
                (None, Some(signature)) => signature.as_bytes().get(i) == Some(&b'd'),
                _ => self.types.of(arg).resolved().is_float(),
            })
            .collect();
        let bytes: u32 = floats.iter().map(|&f| if f { 8 } else { 4 }).sum();
        let pad = self.align_call(bytes);
        for (arg, &float) in args.iter().zip(&floats).rev() {
            if float {
                self.float(arg, frame);
                self.push_float();
            } else {
                self.expr(arg, frame);
                self.emit("push eax");
                self.depth += 4;
            }
        }
        if runtime::is_runtime(name) {
            self.runtime.insert(name.to_string());
        }
        let target = self.call_target(name);
        self.emit(&format!("call {target}"));
        // Windows functions remove their own arguments (stdcall)
        let removed = if common::library_for(name) == "kernel32.lib" && !self.functions.contains_key(name) { bytes } else { 0 };
        if bytes + pad - removed > 0 {
            self.emit(&format!("add esp, {}", bytes + pad - removed));
        }
        self.depth -= bytes + pad;
    }

    fn stmt(&mut self, stmt: &IRNode, frame: &Frame, tail: &str) {
        let d = self.d;
        match stmt {
            IRNode::If { cond, then_branch, else_branch } => {
                let else_label = self.new_label();
                let end_label = self.new_label();

                self.truth(cond, frame);
                self.emit("cmp eax, 0");
                self.emit(&format!("je {else_label}"));

                for inner in then_branch {
                    self.stmt(inner, frame, tail);
                }
                self.emit(&format!("jmp {end_label}"));

                self.place_label(&else_label);
                if let Some(else_branch) = else_branch {
                    for inner in else_branch {
                        self.stmt(inner, frame, tail);
                    }
                }
                self.place_label(&end_label);
            }

            IRNode::Loop { cond, body, step } => {
                let top = self.new_label();
                let next = self.new_label();
                let exit = self.new_label();
                self.place_label(&top);
                if let Some(cond) = cond {
                    self.truth(cond, frame);
                    self.emit("cmp eax, 0");
                    self.emit(&format!("je {exit}"));
                }
                // `continue` goes to `next`, `break` to `exit`; `tail` is the function's return
                // label (a `return` in the body leaves the function). The step can `break` too
                // (`do ... while` tests its condition there).
                self.loops.push((next.clone(), exit.clone()));
                for inner in body {
                    self.stmt(inner, frame, tail);
                }
                self.place_label(&next);
                for inner in step {
                    self.stmt(inner, frame, tail);
                }
                self.loops.pop();
                self.emit(&format!("jmp {top}"));
                self.place_label(&exit);
            }

            IRNode::Break(depth) => {
                let exit = self.loops[self.loops.len() - 1 - depth].1.clone();
                self.emit(&format!("jmp {exit}"));
            }

            IRNode::Continue(depth) => {
                let next = self.loops[self.loops.len() - 1 - depth].0.clone();
                self.emit(&format!("jmp {next}"));
            }

            // (re)initialise locals every time the `let` executes
            IRNode::VarDecl(locals) => {
                // (an area, a struct's bytes, is set by the code `lower` makes)
                for local in locals.iter().filter(|l| !matches!(l.ty, Type::Array(..))) {
                    let slot = frame.slot(&local.name);
                    let ty = self.var_ty(&local.name, frame);
                    // a number for a float variable becomes a float
                    let number = match &local.init {
                        Some(Literal::Int(i)) => Some(*i as f64),
                        Some(Literal::Char(c)) => Some(f64::from(*c)),
                        Some(Literal::Float(f)) => Some(*f),
                        _ => None,
                    };
                    match (&local.init, number) {
                        (_, Some(f)) if ty == Ty::F32 => {
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(0)), (f as f32).to_bits()));
                        }
                        (_, Some(f)) if ty.is_float() || slot.kind == VarKind::Float => {
                            let bits = f.to_bits();
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(0)), bits as u32));
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(4)), (bits >> 32) as u32));
                        }
                        (Some(Literal::Int(i)), _) => self.emit(&format!("mov {}, {i}", d.dword(&slot.at(0)))),
                        (Some(Literal::Char(c)), _) => self.emit(&format!("mov {}, {c}", d.dword(&slot.at(0)))),
                        (Some(Literal::String(s)), _) => {
                            let lbl = self.string_literal(s);
                            self.emit(&format!("mov {}, {}", d.dword(&slot.at(0)), d.address_of(&lbl)));
                        }
                        // no value: 0 (0.0 too)
                        _ => {
                            self.emit(&format!("mov {}, 0", d.dword(&slot.at(0))));
                            if ty == Ty::Float || slot.kind == VarKind::Float {
                                self.emit(&format!("mov {}, 0", d.dword(&slot.at(4))));
                            }
                        }
                    }
                }
            }

            IRNode::Assign { name, value } => {
                let ty = self.var_ty(name, frame);
                let at = frame.slot(name).at(0);
                if ty.is_float() {
                    self.float(value, frame);
                    self.store_float(&ty, &at);
                } else {
                    self.expr(value, frame);
                    self.emit(&format!("mov {}, eax", d.dword(&at)));
                }
            }

            // (`lower` makes these calls)
            IRNode::Eval(e) => self.expr(e, frame),

            IRNode::Print { args, newline } => self.print(args, *newline, frame),

            IRNode::Store { dst, value } => {
                // what's stored: `*p = v`, or `p[i] = v` arriving as the address p + i
                let stored = match dst {
                    Expr::Unary { op: Token::Star, expr } => self.types.of(expr).pointee().resolved(),
                    _ => self.types.of(dst).pointee().resolved(),
                };
                if stored.is_float() {
                    // the value waits on the stack while the address is worked out
                    self.float(value, frame);
                    self.push_float();
                } else {
                    // the value waits on the stack while the address is worked out (that can
                    // call a function: `a[f()] = v`, an array's index check)
                    self.expr(value, frame);
                    self.emit("push eax");
                    self.depth += 4;
                }

                // address -> eax
                let stored = match dst {
                    Expr::Unary { op: Token::Star, expr: inner } => self.address_of_deref(inner, frame),
                    _ => self.address_of_deref(dst, frame),
                };
                if !stored.is_float() {
                    self.emit("pop edx");
                    self.depth -= 4;
                }
                if stored.is_float() {
                    self.emit(&format!("fld {}", d.qword("[esp]")));
                    self.store_float(&stored, "[eax]");
                    self.drop_stack(8);
                } else if stored.is_byte() {
                    self.emit(&format!("mov {}, dl", d.byte("[eax]")));
                } else {
                    self.emit(&format!("mov {}, edx", d.dword("[eax]")));
                }
            }

            IRNode::Call { name, args } => {
                self.call(name, args, frame);
                if self.types.returns(name).resolved().is_float() {
                    // the unused result leaves the FPU
                    self.push_float();
                    self.drop_stack(8);
                }
            }

            IRNode::Return(value) => {
                match value {
                    Some(expr) if self.returns_ty.is_float() => {
                        self.float(expr, frame);
                        if self.returns_ty == Ty::F32 {
                            self.round_single();
                        }
                    }
                    Some(expr) => {
                        self.expr(expr, frame);
                        let returns = self.returns.clone();
                        self.narrow(&returns);
                    }
                    None => self.emit("xor eax, eax"),
                }
                self.emit(&format!("jmp {tail}"));
            }

            IRNode::Function { .. } => {}
        }
    }

    fn print(&mut self, args: &[PrintArg], newline: bool, frame: &Frame) {
        let d = self.d;

        // a leading string literal is the format; the rest are pushed in reverse order
        let template = match args.first() {
            Some(PrintArg::Literal(Literal::String(t))) => Some(t.as_str()),
            _ => None,
        };
        let values: Vec<Expr> = args[usize::from(template.is_some())..]
            .iter()
            .map(|a| match a {
                PrintArg::Literal(l) => Expr::Literal(l.clone()),
                PrintArg::Variable(v) => Expr::Variable(v.clone()),
                PrintArg::Expr(e) => e.clone(),
            })
            .collect();
        let types: Vec<Ty> = values
            .iter()
            .map(|v| match v {
                Expr::Variable(name) => self.var_ty(name, frame),
                v => self.types.of(v).resolved(),
            })
            .collect();
        let (shown, format) = common::print_plan(template, &types, newline);

        // characters and floats are printed as text: stack for each one's text, below the values
        let room = |how: &Shown| how.text_room();
        let total: u32 = shown.iter().map(room).sum();
        if total > 0 {
            self.emit(&format!("sub esp, {total}"));
            self.depth += total;
        }
        let buffers = self.depth; // the depth at which the first buffer is at [esp]
        let mut next_buffer = total;

        // align for the call: the format and every value, 4 bytes each
        let bytes: u32 = 4 + 4 * shown.len() as u32;
        let pad = self.align_call(bytes);

        for ((value, how), ty) in values.iter().zip(&shown).zip(&types).rev() {
            next_buffer -= room(how);
            let buffer = |cg: &Self| format!("[esp+{}]", cg.depth - buffers + next_buffer);
            match how {
                Shown::FloatText { conversion, precision, flags, width } => {
                    // __sf_float_text(value, single, conversion, precision, flags, width, buffer):
                    // 8 + 6 * 4 bytes, pushed last to first
                    let inner_pad = self.align_call(32);
                    let at = buffer(self);
                    self.emit(&format!("lea eax, {at}"));
                    self.emit("push eax");
                    for arg in [*width, *flags, *precision, i32::from(*conversion), i32::from(*ty == Ty::F32)] {
                        self.emit(&format!("push {arg}"));
                    }
                    self.depth += 24;
                    self.float(value, frame);
                    self.push_float();
                    self.runtime.insert(runtime::FLOAT_TEXT.to_string());
                    self.emit(&format!("call {}", d.function_symbol(runtime::FLOAT_TEXT)));
                    self.drop_stack(32 + inner_pad);
                }
                Shown::Char => {
                    self.expr(value, frame);
                    let at = buffer(self);
                    self.emit(&format!("lea ecx, {at}"));
                    let labels = [(); 5].map(|_| self.new_label());
                    for line in common::utf8_encode("eax", "al", "ecx", "edx", "dl", |m| d.byte(m), labels) {
                        match line.strip_suffix(':') {
                            Some(label) => self.place_label(label),
                            None => self.emit(&line),
                        }
                    }
                    self.emit("mov eax, ecx");
                }
                Shown::Text | Shown::Number => self.expr(value, frame),
            }
            self.emit("push eax");
            self.depth += 4;
        }

        let fmt_lbl = self.string_literal(&format);
        self.emit(&format!("push {}", d.address_of(&fmt_lbl)));
        self.depth += 4;
        let printf = d.extern_symbol("printf");
        self.emit(&format!("call {printf}"));
        self.drop_stack(bytes + pad);
        if total > 0 {
            self.drop_stack(total);
        }
    }

    /// Evaluate `expr` into eax. A float is truncated to an int (`int(x)`, `x as int`).
    fn expr(&mut self, expr: &Expr, frame: &Frame) {
        let d = self.d;
        if self.types.of(expr).resolved().is_float() {
            // truncate: round toward zero for this one store
            self.float(expr, frame);
            self.emit("sub esp, 8");
            self.emit(&format!("fnstcw {}", d.word("[esp]")));
            self.emit(&format!("mov ax, {}", d.word("[esp]")));
            self.emit("or ax, 3072");
            self.emit(&format!("mov {}, ax", d.word("[esp+2]")));
            self.emit(&format!("fldcw {}", d.word("[esp+2]")));
            self.emit(&format!("fistp {}", d.dword("[esp+4]")));
            self.emit(&format!("fldcw {}", d.word("[esp]")));
            self.emit(&format!("mov eax, {}", d.dword("[esp+4]")));
            self.emit("add esp, 8");
            return;
        }
        match expr {
            Expr::Literal(Literal::Int(i)) => self.emit(&format!("mov eax, {i}")),
            Expr::Literal(Literal::Char(c)) => self.emit(&format!("mov eax, {c}")),
            Expr::Literal(Literal::String(s)) => {
                let lbl = self.string_literal(s);
                self.emit(&format!("mov eax, {}", d.address_of(&lbl)));
            }
            Expr::Variable(name) => self.load_var(name, frame),
            Expr::Cast { expr, ty } => {
                self.expr(expr, frame);
                self.narrow(ty);
            }
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => self.binary(left, op, right, Some(at), frame),
                other => self.expr(other, frame),
            },
            Expr::Unary { op: Token::Minus, expr } => {
                self.expr(expr, frame);
                self.emit("neg eax");
            }
            Expr::Unary { op: Token::Bang, expr } => {
                self.truth(expr, frame);
                self.emit("cmp eax, 0");
                self.emit("mov eax, 0");
                self.emit("sete al");
            }
            Expr::Unary { op: Token::Tilde, expr } => {
                self.expr(expr, frame);
                self.emit("not eax");
            }
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } => self.logical(left, op, right, frame),
            Expr::Ternary { cond, then, otherwise } => {
                let (other, end) = (self.new_label(), self.new_label());
                self.truth(cond, frame);
                self.emit("cmp eax, 0");
                self.emit(&format!("je {other}"));
                self.expr(then, frame);
                self.emit(&format!("jmp {end}"));
                self.place_label(&other);
                self.expr(otherwise, frame);
                self.place_label(&end);
            }
            Expr::Chain { operands, ops } => self.chain(operands, ops, frame),
            Expr::Binary { left, op, right } => self.binary(left, op, right, None, frame),
            Expr::Unary { op: Token::Star, expr } => match self.address_of_deref(expr, frame) {
                Ty::U8 => self.emit(&format!("movzx eax, {}", d.byte("[eax]"))),
                Ty::I8 => self.emit(&format!("movsx eax, {}", d.byte("[eax]"))),
                _ => self.emit(&format!("mov eax, {}", d.dword("[eax]"))),
            },
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                // &variable
                Expr::Variable(var_name) => self.emit(&format!("lea eax, {}", frame.slot(var_name).at(0))),
                // &*ptr and &*(ptr ± idx): the address itself
                Expr::Unary { op: Token::Star, expr: inner } => {
                    self.address_of_deref(inner, frame);
                }
                _ => panic!("Unsupported unary & expression: {:?}", expr),
            },
            // cdecl: push args right-to-left, caller cleans up; the result is in eax
            Expr::Call { name, args } => self.call(name, args, frame),
            Expr::Sizeof(t) => self.emit(&format!("mov eax, {}", common::type_size(t, 4))),
            _ => panic!("Unsupported expression type for x86 generation: {:?}", expr),
        }
    }

    /// eax = `left op right` on ints and pointers; comparisons with a float side compare floats.
    /// `at` is where a division is written, for the error when it divides by zero.
    fn binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&String>, frame: &Frame) {
        let (lt, rt) = (self.types.of(left).resolved(), self.types.of(right).resolved());
        if lt.is_float() || rt.is_float() {
            self.float_operands(left, right, frame);
            self.compare_floats(op);
            self.drop_stack(16);
            return;
        }
        self.operands(left, right, frame); // ebx = left, eax = right

        // pointer ± int: scale the int by the size of what the pointer points to
        if matches!(op, Token::Plus | Token::Minus) && lt.is_ptr() && !rt.is_ptr() {
            self.emit(&format!("imul eax, {}", element_size(&lt)));
        } else if *op == Token::Plus && rt.is_ptr() && !lt.is_ptr() {
            self.emit(&format!("imul ebx, {}", element_size(&rt)));
        }

        match op {
            Token::Plus => self.emit("add eax, ebx"),
            Token::Minus => {
                self.emit("sub ebx, eax");
                self.emit("mov eax, ebx");
                if lt.is_ptr() && rt.is_ptr() && element_size(&lt) > 1 {
                    // pointer - pointer: the number of elements between them (an exact multiple
                    // of the size: shift, then multiply by the inverse of the odd part)
                    let (shift, inverse) = common::exact_division(element_size(&lt));
                    if shift > 0 {
                        self.emit(&format!("sar eax, {shift}"));
                    }
                    if inverse != 1 {
                        self.emit(&format!("imul eax, eax, {}", inverse as u32 as i32));
                    }
                }
            }
            Token::Star => self.emit("imul eax, ebx"),
            Token::IntDiv | Token::Percent => {
                let (normal, done) = (self.new_label(), self.new_label());
                self.emit("mov ecx, eax"); // divisor
                if let Some(at) = at {
                    let fine = self.new_label();
                    self.emit("test ecx, ecx");
                    self.emit(&format!("jnz {fine}"));
                    self.division_by_zero(at);
                    self.place_label(&fine);
                }
                // dividing by -1 negates (wrapping, as in Java and Go: idiv would trap on the
                // smallest int)
                self.emit("cmp ecx, -1");
                self.emit(&format!("jne {normal}"));
                if *op == Token::Percent {
                    self.emit("xor eax, eax");
                } else {
                    self.emit("mov eax, ebx");
                    self.emit("neg eax");
                }
                self.emit(&format!("jmp {done}"));
                self.place_label(&normal);
                self.emit("mov eax, ebx"); // dividend
                self.emit("cdq"); // sign-extend into edx
                self.emit("idiv ecx"); // eax = quotient (toward zero), edx = remainder
                if *op == Token::Percent {
                    self.emit("mov eax, edx");
                }
                self.place_label(&done);
            }
            Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual => {
                self.emit("cmp ebx, eax");
                self.emit("mov eax, 0");
                self.emit(common::set_if(op));
            }
            Token::Ampersand => self.emit("and eax, ebx"),
            Token::Pipe => self.emit("or eax, ebx"),
            Token::Caret => self.emit("xor eax, ebx"),
            Token::Shl | Token::Shr => {
                self.emit("mov ecx, eax"); // the count
                self.emit("mov eax, ebx");
                self.emit(if *op == Token::Shl { "shl eax, cl" } else { "sar eax, cl" });
            }
            _ => unreachable!("Unsupported operator generation: {:?}", op),
        }
    }
}

/// Bytes per element of what a pointer of type `t` points to: 8 for `float`s, 4 for ints,
/// characters, `f32`s and (32-bit) pointers, 1 for bytes (and a string's).
fn element_size(t: &Ty) -> i64 {
    match t.pointee() {
        p @ Ty::Array(..) => common::ty_size(&p, 4),
        Ty::Float => 8,
        p if p.is_byte() => 1,
        _ => 4,
    }
}
