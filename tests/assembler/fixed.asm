; What's only read, functions with other names, and Windows' functions called where the linker says their address is.
; It isn't a program: `tests/assembler.rs` assembles it.
option casemap:none

extrn __imp_WriteFile:qword
extrn there:byte
public fixed
public other

.data
written dd 1
.data?
align 8
room db 8 dup(?)
.const
fixed db "a text",0
align 8
numbers dq 5, 18446744073709551615
align 16
wide db 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16
    dd 1, 2, 3
.code
other label near
another label near
main_one proc
    lea rcx, [fixed]
    lea rdx, [there]
    movups xmm0, xmmword ptr [wide]
    mov eax, dword ptr [written]
    call qword ptr [__imp_WriteFile]
    call another
    jmp qword ptr [__imp_WriteFile]
main_one endp

second proc
    call other
    call main_one
    ret
second endp

end
