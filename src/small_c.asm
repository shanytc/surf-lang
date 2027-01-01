; The part of C's library that Surf's programs for 64-bit Windows use, for those that use no other (see small_c.rs):
; they don't load msvcrt.dll then, which takes 0.4 MB and as many milliseconds in every program. What's printed is the
; same, to the byte.
;
; Each piece starts with a line `;; what it has: the pieces it needs`; a program gets those it needs.

;; start:
option casemap:none

;; state:
.data?
align 8
__sf_c_heap db 8 dup(?)
__sf_c_out db 8 dup(?)
__sf_c_at db 8 dup(?)
__sf_c_written db 8 dup(?)
__sf_c_console db 8 dup(?)
__sf_c_ends db 8 dup(?)
__sf_c_end db 256 dup(?)
__sf_c_buffer db 8208 dup(?)

; (with threads: held from where a function starts to use what's above to where it's done)
;; lock:
__sf_c_lock db 8 dup(?)

;; words:
.const
__sf_c_null db "(null)",0

;; words_puts:
.const
__sf_c_line db "%s",10,0

;; code:

surf_text segment align(64) alias(".text$mn") 'CODE'

;; malloc: __sf_c_allocate
malloc proc
    mov r8, rcx
    xor edx, edx
    jmp __sf_c_allocate
malloc endp

;; calloc: __sf_c_allocate
; (a size past 64 bits is one there's no room for)
calloc proc
    mov rax, rcx
    mul rdx
    mov r8, rax
    jno __sf_c_fits
    or r8, -1
__sf_c_fits:
    mov edx, 8
    jmp __sf_c_allocate
calloc endp

;; realloc: __sf_c_allocate free
realloc proc
    test rcx, rcx
    jz __sf_c_new
    test rdx, rdx
    jz __sf_c_none
    mov r9, rdx
    mov r8, rcx
    xor edx, edx
    mov rcx, qword ptr [__sf_c_heap]
    jmp HeapReAlloc
__sf_c_new:
    mov r8, rdx
    xor edx, edx
    jmp __sf_c_allocate
__sf_c_none:
    sub rsp, 40
    call free
    xor eax, eax
    add rsp, 40
    ret
realloc endp

;; _msize: state
_msize proc
    mov r8, rcx
    xor edx, edx
    mov rcx, qword ptr [__sf_c_heap]
    jmp HeapSize
_msize endp

;; free: state
free proc
    test rcx, rcx
    jz __sf_c_freed
    mov r8, rcx
    xor edx, edx
    mov rcx, qword ptr [__sf_c_heap]
    jmp HeapFree
__sf_c_freed:
    ret
free endp

;; __sf_c_allocate: state
; r8 bytes of the process's heap, zeroed where edx is 8
__sf_c_allocate proc
    mov rcx, qword ptr [__sf_c_heap]
    test rcx, rcx
    jz __sf_c_first
    jmp HeapAlloc
__sf_c_first:
    push rdx
    push r8
    sub rsp, 40
    call GetProcessHeap
    mov qword ptr [__sf_c_heap], rax
    mov rcx, rax
    add rsp, 40
    pop r8
    pop rdx
    jmp HeapAlloc
__sf_c_allocate endp

;; atexit: state
; (as many as C says there's room for at least)
atexit proc
    mov eax, dword ptr [__sf_c_ends]
    cmp eax, 32
    jae __sf_c_full
    lea rdx, [__sf_c_end]
    mov qword ptr [rdx+rax*8], rcx
    inc dword ptr [__sf_c_ends]
    xor eax, eax
__sf_c_full:
    ret
atexit endp

;; exit:
exit proc
    push rbx
    sub rsp, 32
    mov ebx, ecx
;; exit_ends:
__sf_c_next_end:
    mov eax, dword ptr [__sf_c_ends]
    dec eax
    js __sf_c_no_end
    mov dword ptr [__sf_c_ends], eax
    lea rdx, [__sf_c_end]
    mov rax, qword ptr [rdx+rax*8]
    call rax
    jmp __sf_c_next_end
__sf_c_no_end:
;; exit_flush:
    call fflush
;; exit_done:
    mov ecx, ebx
    call ExitProcess
exit endp

;; fflush: __sf_c_room fflush_out fflush_end
fflush proc
    push rdi
    push rbp
    sub rsp, 40
;; fflush_lock:
    lea rcx, [__sf_c_lock]
    call AcquireSRWLockExclusive
;; fflush_out:
    mov rdi, qword ptr [__sf_c_at]
    test rdi, rdi
    jz __sf_c_nothing
    call __sf_c_room
    mov qword ptr [__sf_c_at], rdi
__sf_c_nothing:
;; fflush_unlock:
    lea rcx, [__sf_c_lock]
    call ReleaseSRWLockExclusive
;; fflush_end:
    xor eax, eax
    add rsp, 40
    pop rbp
    pop rdi
    ret
fflush endp

;; __sf_c_room: state
; writes out what the buffer has, up to rdi: rdi is its start then, and rbp as much more as it's less
__sf_c_room proc
    lea rdx, [__sf_c_buffer]
    mov r8, rdi
    sub r8, rdx
    jz __sf_c_empty
    add rbp, r8
    mov rdi, rdx
    sub rsp, 56
    mov rcx, qword ptr [__sf_c_out]
    lea r9, [__sf_c_written]
    mov qword ptr [rsp+32], 0
    call WriteFile
    add rsp, 56
__sf_c_empty:
    ret
__sf_c_room endp

;; puts: printf words_puts
puts proc
    mov rdx, rcx
    lea rcx, [__sf_c_line]
    jmp printf
puts endp

;; time:
; (Windows counts in tenths of a millionth of a second, from 1601)
time proc
    push rbx
    sub rsp, 48
    mov rbx, rcx
    lea rcx, [rsp+40]
    call GetSystemTimeAsFileTime
    mov rax, qword ptr [rsp+40]
    mov rcx, -116444736000000000
    add rax, rcx
    xor edx, edx
    mov ecx, 10000000
    div rcx
    test rbx, rbx
    je __sf_c_time_told
    mov qword ptr [rbx], rax
__sf_c_time_told:
    add rsp, 48
    pop rbx
    ret
time endp

;; putchar: __sf_c_open __sf_c_close
putchar proc
    push rbx
    push rdi
    push rbp
    sub rsp, 32
    movzx ebx, cl
    call __sf_c_open
    cmp bl, 10
    jne __sf_c_not_line
    mov byte ptr [rdi], 13
    inc rdi
__sf_c_not_line:
    mov byte ptr [rdi], bl
    inc rdi
    call __sf_c_close
    mov eax, ebx
    add rsp, 32
    pop rbp
    pop rdi
    pop rbx
    ret
putchar endp

;; __sf_c_open: state open_out
; rdi: where the next byte goes. The first time: where that is, and whether a person sees it there
__sf_c_open proc
;; open_lock:
    sub rsp, 40
    lea rcx, [__sf_c_lock]
    call AcquireSRWLockExclusive
    add rsp, 40
;; open_out:
    mov rdi, qword ptr [__sf_c_at]
    test rdi, rdi
    jnz __sf_c_opened
    sub rsp, 40
    mov ecx, -11
    call GetStdHandle
    mov qword ptr [__sf_c_out], rax
    mov rcx, rax
    lea rdx, [__sf_c_written]
    call GetConsoleMode
    mov dword ptr [__sf_c_console], eax
    lea rdi, [__sf_c_buffer]
    add rsp, 40
__sf_c_opened:
    ret
__sf_c_open endp

;; __sf_c_close: __sf_c_room close_end
; keeps what's in the buffer up to rdi, or writes it where a person looks on, or it's full
__sf_c_close proc
    sub rsp, 40
    lea rax, [__sf_c_buffer+8192]
    cmp rdi, rax
    jae __sf_c_write
    cmp dword ptr [__sf_c_console], 0
    je __sf_c_keep
__sf_c_write:
    call __sf_c_room
__sf_c_keep:
    mov qword ptr [__sf_c_at], rdi
;; close_unlock:
    lea rcx, [__sf_c_lock]
    call ReleaseSRWLockExclusive
;; close_end:
    add rsp, 40
    ret
__sf_c_close endp

;; printf: __sf_c_open __sf_c_close __sf_c_room words printf_int printf_end
; (the plain one knows %d, %s and %%: the whole one is for programs with others, and the system's, which has Windows make
; what they say, for the shorter code)
; rsi: the format; rbx: the next value; rdi: where the next byte goes, up to r12; rdi + rbp: how many characters
; so far; r13 up to r14: a value's text; r15: how many spaces come after it
printf proc
    mov qword ptr [rsp+16], rdx
    mov qword ptr [rsp+24], r8
    mov qword ptr [rsp+32], r9
    push rbx
    push rsi
    push rdi
    push rbp
    push r12
    push r13
    push r14
    push r15
    sub rsp, 104
    lea rbx, [rsp+184]
    mov rsi, rcx
    lea r12, [__sf_c_buffer+8192]
    call __sf_c_open
    mov rbp, rdi
    neg rbp
__sf_p_next:
    movzx eax, byte ptr [rsi]
    inc rsi
    cmp al, 37
    ja __sf_p_put
    je __sf_p_value
    cmp al, 10
    je __sf_p_line
    test al, al
    jz __sf_p_end
__sf_p_put:
    mov byte ptr [rdi], al
    inc rdi
    cmp rdi, r12
    jb __sf_p_next
    call __sf_c_room
    jmp __sf_p_next
__sf_p_line:
    ; (a line ends with two characters in Windows' files, and counts as one)
    mov word ptr [rdi], 2573
    add rdi, 2
    dec rbp
    cmp rdi, r12
    jb __sf_p_next
    call __sf_c_room
    jmp __sf_p_next

__sf_p_end:
    call __sf_c_close
    lea eax, [rdi+rbp]
    add rsp, 104
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rdi
    pop rsi
    pop rbx
    ret

    ; a value: the usual ones first
__sf_p_value:
    movzx eax, byte ptr [rsi]
    inc rsi
    cmp al, 100
    je __sf_p_int
    cmp al, 115
    jne __sf_p_spec
    mov r13, qword ptr [rbx]
    add rbx, 8
    test r13, r13
    jnz __sf_p_plain_text
    lea r13, [__sf_c_null]
__sf_p_plain_text:
    or r14, -1
    xor r15d, r15d

    ; the text at r13, up to r14 or a 0
__sf_p_text:
;; printf_whole_limit:
    cmp r13, r14
    jae __sf_p_after
;; printf_text:
    movzx eax, byte ptr [r13]
    inc r13
    cmp al, 10
    jbe __sf_p_rare
__sf_p_text_put:
    mov byte ptr [rdi], al
    inc rdi
__sf_p_text_room:
    cmp rdi, r12
    jb __sf_p_text
    call __sf_c_room
    jmp __sf_p_text
__sf_p_rare:
    jne __sf_p_not_line
    mov word ptr [rdi], 2573
    add rdi, 2
    dec rbp
    jmp __sf_p_text_room
__sf_p_not_line:
    test al, al
    jnz __sf_p_text_put
;; printf_plain_after:
    jmp __sf_p_next
;; printf_whole_after:
__sf_p_after:
    test r15d, r15d
    jle __sf_p_next
    mov al, 32
    call __sf_p_fill
    jmp __sf_p_next

;; printf_int:
    ; %d: digits from the last, 3435973837 / 2^35 being a tenth, then all of them at once
    ; (there's room past the buffer's end for it)
__sf_p_int:
    mov eax, dword ptr [rbx]
    add rbx, 8
    test eax, eax
    jns __sf_p_plus
    mov byte ptr [rdi], 45
    inc rdi
    neg eax
__sf_p_plus:
    lea r8, [rsp+64]
    mov r9d, 3435973837
__sf_p_digit:
    mov edx, eax
    imul rdx, r9
    shr rdx, 35
    lea ecx, [rdx+rdx*4]
    add ecx, ecx
    sub eax, ecx
    add al, 48
    dec r8
    mov byte ptr [r8], al
    mov eax, edx
    test eax, eax
    jnz __sf_p_digit
    mov rax, qword ptr [r8]
    movzx ecx, word ptr [r8+8]
    lea rdx, [rsp+64]
    sub rdx, r8
    mov qword ptr [rdi], rax
    mov word ptr [rdi+8], cx
    add rdi, rdx
    cmp rdi, r12
    jb __sf_p_next
    call __sf_c_room
    jmp __sf_p_next

;; printf_plain_spec:
__sf_p_spec:
    jmp __sf_p_put

;; printf_system_spec: malloc free
    ; any other: what's left of the format is made by Windows' own, in a block as big as it says that takes
__sf_p_spec:
    sub rsi, 2
    xor ecx, ecx
    xor edx, edx
    mov r8, rsi
    mov r9, rbx
    call _vsnprintf
    test eax, eax
    jle __sf_p_end
    mov r14d, eax
    lea ecx, [rax+1]
    call malloc
    test rax, rax
    jz __sf_p_end
    mov r13, rax
    mov rcx, rax
    lea edx, [r14+1]
    mov r8, rsi
    mov r9, rbx
    call _vsnprintf
    mov rsi, r13
    add r14, r13
__sf_p_rest:
    mov al, byte ptr [rsi]
    inc rsi
    cmp al, 10
    jne __sf_p_rest_put
    mov byte ptr [rdi], 13
    inc rdi
    dec rbp
__sf_p_rest_put:
    mov byte ptr [rdi], al
    inc rdi
    cmp rdi, r12
    jb __sf_p_rest_room
    call __sf_c_room
__sf_p_rest_room:
    cmp rsi, r14
    jb __sf_p_rest
    mov rcx, r13
    call free
    jmp __sf_p_end

;; printf_whole_spec:
    ; any other: r8d its flags (each at its character's place after the space), 20 set where it has a precision,
    ; 21 where its value has 64 bits, 22 where 16, 23 where 8; r9d its width, r10d its precision
__sf_p_spec:
    xor r8d, r8d
    xor r9d, r9d
    xor r10d, r10d
    mov edx, 75785
__sf_p_flag:
    lea ecx, [rax-32]
    cmp ecx, 16
    ja __sf_p_width
    bt edx, ecx
    jnc __sf_p_width
    bts r8d, ecx
    movzx eax, byte ptr [rsi]
    inc rsi
    jmp __sf_p_flag
__sf_p_width:
    cmp al, 42
    jne __sf_p_width_digit
    mov r9d, dword ptr [rbx]
    add rbx, 8
    movzx eax, byte ptr [rsi]
    inc rsi
    test r9d, r9d
    jns __sf_p_precision
    neg r9d
    bts r8d, 13
    jmp __sf_p_precision
__sf_p_width_digit:
    lea ecx, [rax-48]
    cmp ecx, 9
    ja __sf_p_precision
    lea r9d, [r9+r9*4]
    lea r9d, [rcx+r9*2]
    movzx eax, byte ptr [rsi]
    inc rsi
    jmp __sf_p_width_digit
__sf_p_precision:
    cmp al, 46
    jne __sf_p_size
    bts r8d, 20
    movzx eax, byte ptr [rsi]
    inc rsi
    cmp al, 42
    jne __sf_p_precision_digit
    mov r10d, dword ptr [rbx]
    add rbx, 8
    movzx eax, byte ptr [rsi]
    inc rsi
    test r10d, r10d
    jns __sf_p_size
    btr r8d, 20
    jmp __sf_p_size
__sf_p_precision_digit:
    lea ecx, [rax-48]
    cmp ecx, 9
    ja __sf_p_size
    lea r10d, [r10+r10*4]
    lea r10d, [rcx+r10*2]
    movzx eax, byte ptr [rsi]
    inc rsi
    jmp __sf_p_precision_digit

    ; ll, I64, z, j, t: 64 bits; h 16; hh 8; l and I32 32
__sf_p_size:
    cmp al, 108
    jne __sf_p_size_h
    cmp byte ptr [rsi], 108
    jne __sf_p_size_next
    inc rsi
__sf_p_size_64:
    bts r8d, 21
__sf_p_size_next:
    movzx eax, byte ptr [rsi]
    inc rsi
    jmp __sf_p_size
__sf_p_size_h:
    cmp al, 104
    jne __sf_p_size_i
    bts r8d, 22
    jnc __sf_p_size_next
    bts r8d, 23
    jmp __sf_p_size_next
__sf_p_size_i:
    cmp al, 73
    jne __sf_p_size_z
    cmp word ptr [rsi], 12851
    je __sf_p_size_32
    cmp word ptr [rsi], 13366
    jne __sf_p_size_64
    add rsi, 2
    jmp __sf_p_size_64
__sf_p_size_32:
    add rsi, 2
    jmp __sf_p_size_next
__sf_p_size_z:
    cmp al, 122
    je __sf_p_size_64
    cmp al, 106
    je __sf_p_size_64
    cmp al, 116
    je __sf_p_size_64

    ; what it's shown as: r11d what comes before the digits, ecx the base
    xor r11d, r11d
    mov ecx, 10
    cmp al, 100
    je __sf_p_signed
    cmp al, 105
    je __sf_p_signed
    cmp al, 117
    je __sf_p_unsigned
    cmp al, 115
    je __sf_p_spec_text
    cmp al, 99
    je __sf_p_char
    mov ecx, 16
    cmp al, 120
    je __sf_p_unsigned
    cmp al, 88
    je __sf_p_unsigned
    cmp al, 112
    je __sf_p_pointer
    mov ecx, 8
    cmp al, 111
    je __sf_p_unsigned
    ; (one that isn't any: itself, but the format's end)
    test al, al
    jnz __sf_p_put
    jmp __sf_p_end

    ; %p: 16 digits, large ones
__sf_p_pointer:
    mov al, 88
    bts r8d, 21
    bts r8d, 20
    mov r10d, 16

__sf_p_unsigned:
    mov r14d, eax
    mov rax, qword ptr [rbx]
    add rbx, 8
    bt r8d, 21
    jc __sf_p_digits
    mov eax, eax
    bt r8d, 22
    jnc __sf_p_digits
    movzx eax, ax
    bt r8d, 23
    jnc __sf_p_digits
    movzx eax, al
    jmp __sf_p_digits

__sf_p_signed:
    mov r14d, eax
    mov rax, qword ptr [rbx]
    add rbx, 8
    bt r8d, 21
    jc __sf_p_sign
    movsxd rax, eax
    bt r8d, 22
    jnc __sf_p_sign
    movsx rax, ax
    bt r8d, 23
    jnc __sf_p_sign
    movsx rax, al
__sf_p_sign:
    test rax, rax
    js __sf_p_minus
    bt r8d, 0
    jnc __sf_p_no_space
    mov r11d, 32
__sf_p_no_space:
    bt r8d, 11
    jnc __sf_p_digits
    mov r11d, 43
    jmp __sf_p_digits
__sf_p_minus:
    neg rax
    mov r11d, 45

    ; the digits of rax, from the last: r13 the first's place, r15d how many
__sf_p_digits:
    lea r13, [rsp+96]
    mov r15, rax
    test rax, rax
    jnz __sf_p_each
    ; (no digits for a 0 of precision 0)
    bt r8d, 20
    jnc __sf_p_each
    test r10d, r10d
    jz __sf_p_digits_done
__sf_p_each:
    xor edx, edx
    div rcx
    cmp edx, 10
    jb __sf_p_decimal
    ; (a is 39 past the character after 9 in x, and A 7 in X)
    lea edx, [rdx+r14-81]
__sf_p_decimal:
    add edx, 48
    dec r13
    mov byte ptr [r13], dl
    test rax, rax
    jnz __sf_p_each
__sf_p_digits_done:
    ; # is 0x before a number of base 16 but 0, and a 0 before one of base 8
    bt r8d, 3
    jnc __sf_p_prefixed
    cmp ecx, 16
    jb __sf_p_octal
    test r15, r15
    jz __sf_p_prefixed
    mov r11d, r14d
    shl r11d, 8
    add r11d, 48
    jmp __sf_p_prefixed
__sf_p_octal:
    cmp ecx, 8
    jne __sf_p_prefixed
    cmp byte ptr [r13], 48
    je __sf_p_prefixed
    dec r13
    mov byte ptr [r13], 48
__sf_p_prefixed:
    lea r14, [rsp+96]
    mov eax, r14d
    sub eax, r13d
    ; zeros before the digits: r10d
    sub r10d, eax
    jns __sf_p_zeros
    xor r10d, r10d
__sf_p_zeros:
    ; spaces: r15d
    mov r15d, r9d
    sub r15d, eax
    sub r15d, r10d
    xor eax, eax
    cmp eax, r11d
    sbb r15d, eax
    mov ecx, 255
    cmp ecx, r11d
    sbb r15d, eax
    ; (0 fills up to the width with zeros, but where it's on the left, or has a precision)
    bt r8d, 20
    jnc __sf_p_unmeasured
    btr r8d, 16
__sf_p_unmeasured:
    test r8d, 8192
    jnz __sf_p_field
    bt r8d, 16
    jnc __sf_p_field
    test r15d, r15d
    jle __sf_p_field
    add r10d, r15d
    xor r15d, r15d
__sf_p_field:
    mov dword ptr [rsp+32], r10d
    mov dword ptr [rsp+36], r11d
    call __sf_p_before
    mov eax, dword ptr [rsp+36]
__sf_p_prefix:
    test eax, eax
    jz __sf_p_no_prefix
    mov byte ptr [rdi], al
    inc rdi
    shr eax, 8
    jmp __sf_p_prefix
__sf_p_no_prefix:
    xchg r15d, dword ptr [rsp+32]
    mov al, 48
    call __sf_p_fill
    mov r15d, dword ptr [rsp+32]
    jmp __sf_p_text

    ; %-20.5s
__sf_p_spec_text:
    mov r13, qword ptr [rbx]
    add rbx, 8
    test r13, r13
    jnz __sf_p_some_text
    lea r13, [__sf_c_null]
__sf_p_some_text:
    mov eax, r10d
    bt r8d, 20
    jc __sf_p_measured
    or eax, -1
__sf_p_measured:
    mov r14, r13
    jmp __sf_p_measure
__sf_p_measure_next:
    cmp byte ptr [r14], 0
    je __sf_p_text_end
    inc r14
    dec eax
__sf_p_measure:
    test eax, eax
    jnz __sf_p_measure_next
__sf_p_text_end:
    mov r15d, r9d
    mov eax, r14d
    sub eax, r13d
    sub r15d, eax
    call __sf_p_before
    jmp __sf_p_text

    ; %c: any character, a 0 too
__sf_p_char:
    mov eax, dword ptr [rbx]
    add rbx, 8
    lea r15d, [r9-1]
    mov byte ptr [rsp+40], al
    call __sf_p_before
    movzx eax, byte ptr [rsp+40]
    cmp al, 10
    jne __sf_p_char_put
    mov byte ptr [rdi], 13
    inc rdi
    dec rbp
__sf_p_char_put:
    mov byte ptr [rdi], al
    inc rdi
    cmp rdi, r12
    jb __sf_p_after
    call __sf_c_room
    jmp __sf_p_after

;; printf_end:
printf endp

;; printf_whole_fill:
; what comes before a value that isn't on the left of its place: spaces, or zeros (with 0, texts too in Windows'
; C library)
__sf_p_before proc
    bt r8d, 13
    jc __sf_p_nothing
    mov al, 32
    bt r8d, 16
    jnc __sf_p_fill
    mov al, 48
    jmp __sf_p_fill
__sf_p_nothing:
    ret
__sf_p_before endp

; r15d times the character al; r15d is 0 then, or as it was where it's less
__sf_p_fill proc
    push rax
    sub rsp, 32
    test r15d, r15d
    jle __sf_p_filled
__sf_p_fill_next:
    mov al, byte ptr [rsp+32]
    mov byte ptr [rdi], al
    inc rdi
    cmp rdi, r12
    jb __sf_p_fill_more
    call __sf_c_room
__sf_p_fill_more:
    dec r15d
    jnz __sf_p_fill_next
__sf_p_filled:
    add rsp, 32
    pop rax
    ret
__sf_p_fill endp

;; end:

surf_text ends
end
