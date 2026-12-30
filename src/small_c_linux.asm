; The part of C's library that Surf's programs for 64-bit Linux use, for those that use no other and start no threads
; (see small_c.rs): nothing is loaded beside the program then, neither libc.so nor what loads that, which take 1 MB of
; memory and most of the time a short program takes. It asks the system itself. What's printed is the same, to the byte.
;
; Each piece starts with a line `;; what it has: the pieces it needs`; a program gets those it needs.
; (rdi, rsi, rdx, rcx, r8, r9 have what a function is given; rbx, rbp, r12 to r15 are the caller's; the system keeps all
; but rax, rcx and r11.)

;; start:
option casemap:none
extrn main:proc

;; state:
.data?
align 16
__sf_c_buffer db 8272 dup(?)
__sf_c_at db 8 dup(?)
__sf_c_person db 8 dup(?)

;; ends:
.data?
align 8
__sf_c_ends db 8 dup(?)
__sf_c_end db 256 dup(?)

;; around:
.data?
align 8
__sf_c_around db 8 dup(?)

;; words:
.const
__sf_c_null db "(null)",0

;; heap_state:
; what malloc knows (each piece of the heap is 64 KB, for blocks of one size: see `malloc`)
.data?
align 16
; the piece each size's next block is from, and the others of that size with room, a list
__sf_m_now db 848 dup(?)
__sf_m_more db 848 dup(?)
; where the heap starts, how many bytes of it are in use, how many the system gave; the pieces nothing is in, a list
__sf_m_low db 8 dup(?)
__sf_m_used db 8 dup(?)
__sf_m_given db 8 dup(?)
__sf_m_empty db 8 dup(?)
; the blocks of the system's own given back and kept: where, and how big; how much they are, how much is in use, the most
; there was of both at any time
__sf_m_kept db 512 dup(?)
__sf_m_kept_all db 8 dup(?)
__sf_m_live db 8 dup(?)
__sf_m_most db 8 dup(?)

;; code:

surf_text segment align(64) alias(".text$mn") 'CODE'

;; entry: entry_main exit
; where the system starts the program: how many arguments there are, then their addresses, a 0, those of what's around, a 0
_start proc
    xor ebp, ebp
    mov rdi, qword ptr [rsp]
    lea rsi, [rsp+8]
    lea rdx, [rsi+rdi*8+8]
;; entry_around: around
    mov qword ptr [__sf_c_around], rdx
;; entry_main:
    call main
    mov edi, eax
    call exit
_start endp

;; exit: exit_done
exit proc
    push rbx
    mov ebx, edi
;; exit_ends: ends
__sf_c_next_end:
    mov eax, dword ptr [__sf_c_ends]
    dec eax
    js __sf_c_no_end
    mov dword ptr [__sf_c_ends], eax
    lea rdx, [__sf_c_end]
    call qword ptr [rdx+rax*8]
    jmp __sf_c_next_end
__sf_c_no_end:
;; exit_flush: fflush
    call fflush
;; exit_done:
    mov edi, ebx
    mov eax, 231
    syscall
    ud2
exit endp

;; atexit: ends
; (as many as C says there's room for at least)
atexit proc
    mov eax, dword ptr [__sf_c_ends]
    cmp eax, 32
    jae __sf_c_full
    lea rdx, [__sf_c_end]
    mov qword ptr [rdx+rax*8], rdi
    inc dword ptr [__sf_c_ends]
    xor eax, eax
__sf_c_full:
    ret
atexit endp

;; fflush: state __sf_c_room
fflush proc
    mov rdi, qword ptr [__sf_c_at]
    test rdi, rdi
    jz __sf_c_nothing
    push rbp
    call __sf_c_room
    mov qword ptr [__sf_c_at], rdi
    pop rbp
__sf_c_nothing:
    xor eax, eax
    ret
fflush endp

;; __sf_c_room: state __sf_c_out
; writes out what the buffer has, up to rdi: rdi is its start then, and rbp as much more as it's less
__sf_c_room proc
    push rsi
    lea rsi, [__sf_c_buffer]
    mov rdx, rdi
    sub rdx, rsi
    add rbp, rdx
    push rsi
    call __sf_c_out
    pop rdi
    pop rsi
    ret
__sf_c_room endp

;; __sf_c_out:
; writes out the rdx bytes at rsi (where the system won't have them, what's left is dropped)
__sf_c_out proc
    jmp __sf_c_left
__sf_c_more:
    mov edi, 1
    mov eax, edi
    syscall
    ; (a signal came first: again)
    cmp rax, -4
    je __sf_c_more
    test rax, rax
    jle __sf_c_done
    add rsi, rax
    sub rdx, rax
__sf_c_left:
    test rdx, rdx
    jnz __sf_c_more
__sf_c_done:
    ret
__sf_c_out endp

;; __sf_c_open: state
; rdi: where the next byte goes. The first time: whether a person sees it there (whether it's a terminal)
__sf_c_open proc
    mov rdi, qword ptr [__sf_c_at]
    test rdi, rdi
    jnz __sf_c_opened
    push rsi
    mov edi, 1
    mov esi, 21505
    lea rdx, [__sf_c_buffer]
    mov eax, 16
    syscall
    test eax, eax
    sete byte ptr [__sf_c_person]
    lea rdi, [__sf_c_buffer]
    pop rsi
__sf_c_opened:
    ret
__sf_c_open endp

;; __sf_c_close: state __sf_c_room
; keeps what's in the buffer up to rdi, or writes it where a person looks on, or it's full
__sf_c_close proc
    lea rax, [__sf_c_buffer+8192]
    cmp rdi, rax
    jae __sf_c_write
    cmp byte ptr [__sf_c_person], 0
    je __sf_c_keep
__sf_c_write:
    call __sf_c_room
__sf_c_keep:
    mov qword ptr [__sf_c_at], rdi
    ret
__sf_c_close endp

;; __sf_c_text: state __sf_c_room __sf_c_out
; the text at r13 up to r14 goes to rdi: copied, or written out by itself if it's long. r12 is where the buffer is full
__sf_c_text proc
    mov rcx, r14
    sub rcx, r13
    lea rax, [rdi+rcx]
    cmp rax, r12
    jae __sf_c_long
__sf_c_copied:
    push rsi
    mov rsi, r13
    rep movsb
    pop rsi
    ret
__sf_c_long:
    push rcx
    call __sf_c_room
    pop rcx
    cmp rcx, 8192
    jb __sf_c_copied
    push rsi
    push rdi
    add rbp, rcx
    mov rsi, r13
    mov rdx, rcx
    call __sf_c_out
    pop rdi
    pop rsi
    ret
__sf_c_text endp

;; puts: strlen __sf_c_open __sf_c_close __sf_c_text
puts proc
    push rbp
    push r12
    push r13
    push r14
    mov r13, rdi
    call strlen
    lea r14, [r13+rax]
    call __sf_c_open
    lea r12, [__sf_c_buffer+8192]
    call __sf_c_text
    mov byte ptr [rdi], 10
    inc rdi
    call __sf_c_close
    mov eax, 1
    pop r14
    pop r13
    pop r12
    pop rbp
    ret
puts endp

;; putchar: __sf_c_open __sf_c_close
putchar proc
    push rbx
    push rbp
    movzx ebx, dil
    call __sf_c_open
    mov byte ptr [rdi], bl
    inc rdi
    call __sf_c_close
    mov eax, ebx
    pop rbp
    pop rbx
    ret
putchar endp

;; printf: __sf_c_format __sf_c_open __sf_c_close
; (its values are put together with those its caller put on the stack: one after another)
printf proc
    pop rax
    push r9
    push r8
    push rcx
    push rdx
    push rsi
    push rax
    push rbx
    push rbp
    push r12
    lea rbx, [rsp+32]
    mov rsi, rdi
    call __sf_c_open
    lea r12, [__sf_c_buffer+8192]
    mov rbp, rdi
    neg rbp
    call __sf_c_format
    call __sf_c_close
    lea eax, [rdi+rbp]
    pop r12
    pop rbp
    pop rbx
    ret 40
printf endp

;; sprintf: __sf_c_format
; (text that's never too long for where it goes)
sprintf proc
    pop rax
    push r9
    push r8
    push rcx
    push rdx
    push rax
    push rbx
    push rbp
    push r12
    lea rbx, [rsp+32]
    or r12, -1
    mov rbp, rdi
    neg rbp
    call __sf_c_format
    mov byte ptr [rdi], 0
    lea eax, [rdi+rbp]
    pop r12
    pop rbp
    pop rbx
    ret 32
sprintf endp

;; __sf_c_format: words __sf_c_room __sf_c_text strlen format_text_end format_int format_end
; (the plain one knows %d, %s and %%, the long one %lld too: the whole one is for programs with others)
; rsi: the format; rbx: the next value; rdi: where the next byte goes, up to r12; rdi + rbp: how many characters
; so far; r13 up to r14: a value's text; r15: how many spaces come after it
__sf_c_format proc
    push r13
    push r14
    push r15
    sub rsp, 104
__sf_p_next:
    movzx eax, byte ptr [rsi]
    inc rsi
    cmp al, 37
    je __sf_p_value
    test al, al
    jz __sf_p_end
__sf_p_put:
    mov byte ptr [rdi], al
    inc rdi
    cmp rdi, r12
    jb __sf_p_next
    call __sf_c_room
    jmp __sf_p_next
__sf_p_end:
    add rsp, 104
    pop r15
    pop r14
    pop r13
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
    push rdi
    mov rdi, r13
    call strlen
    pop rdi
    lea r14, [r13+rax]
    xor r15d, r15d
__sf_p_text:
    call __sf_c_text
;; format_whole_after:
__sf_p_after:
    test r15d, r15d
    jle __sf_p_next
    mov al, 32
    call __sf_p_fill
;; format_text_end:
    jmp __sf_p_next

;; format_int:
    ; %d: digits from the last, 3435973837 / 2^35 being a tenth
__sf_p_int:
    mov eax, dword ptr [rbx]
    add rbx, 8
    test eax, eax
    jns __sf_p_plus
    mov byte ptr [rdi], 45
    inc rdi
    neg eax
__sf_p_plus:
    lea r14, [rsp+64]
    mov r13, r14
    mov r9d, 3435973837
__sf_p_digit:
    mov edx, eax
    imul rdx, r9
    shr rdx, 35
    lea ecx, [rdx+rdx*4]
    add ecx, ecx
    sub eax, ecx
    add al, 48
    dec r13
    mov byte ptr [r13], al
    mov eax, edx
    test eax, eax
    jnz __sf_p_digit
__sf_p_each_digit:
    mov al, byte ptr [r13]
    mov byte ptr [rdi], al
    inc r13
    inc rdi
    cmp r13, r14
    jb __sf_p_each_digit
    cmp rdi, r12
    jb __sf_p_next
    call __sf_c_room
    jmp __sf_p_next

;; format_plain_spec:
__sf_p_spec:
    jmp __sf_p_put

;; format_long_spec:
    ; %lld: as %d, 14757395258967641293 / 2^67 being a tenth
__sf_p_spec:
    cmp al, 108
    jne __sf_p_put
    add rsi, 2
    mov rax, qword ptr [rbx]
    add rbx, 8
    test rax, rax
    jns __sf_p_long
    mov byte ptr [rdi], 45
    inc rdi
    neg rax
__sf_p_long:
    lea r14, [rsp+64]
    mov r13, r14
    mov r9, 14757395258967641293
__sf_p_long_digit:
    mov rcx, rax
    mul r9
    shr rdx, 3
    lea eax, [rdx+rdx*4]
    add eax, eax
    sub ecx, eax
    add cl, 48
    dec r13
    mov byte ptr [r13], cl
    mov rax, rdx
    test rax, rax
    jnz __sf_p_long_digit
    jmp __sf_p_each_digit

;; format_whole_spec: format_whole_after format_whole_fill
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

    ; l, ll, z, j, t: 64 bits; h 16; hh 8
__sf_p_size:
    cmp al, 104
    jne __sf_p_size_l
    bts r8d, 22
    jnc __sf_p_size_next
    bts r8d, 23
    jmp __sf_p_size_next
__sf_p_size_l:
    cmp al, 108
    je __sf_p_size_64
    cmp al, 122
    je __sf_p_size_64
    cmp al, 106
    je __sf_p_size_64
    cmp al, 116
    jne __sf_p_kind
__sf_p_size_64:
    bts r8d, 21
__sf_p_size_next:
    movzx eax, byte ptr [rsi]
    inc rsi
    jmp __sf_p_size

    ; what it's shown as: r11d what comes before the digits, ecx the base
__sf_p_kind:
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
    mov ecx, 8
    cmp al, 111
    je __sf_p_unsigned
    ; (one that isn't any: itself, but the format's end)
    test al, al
    jnz __sf_p_put
    jmp __sf_p_end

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

    ; the digits of rax, from the last: r13 the first's place, r15 the number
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
    btr r8d, 16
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
    or eax, -1
    bt r8d, 20
    jnc __sf_p_measured
    mov eax, r10d
__sf_p_measured:
    test r13, r13
    jnz __sf_p_some_text
    ; (none of "(null)" where not all of it may be)
    lea r13, [__sf_c_null]
    cmp eax, 6
    jae __sf_p_some_text
    xor eax, eax
__sf_p_some_text:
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
    mov byte ptr [rdi], al
    inc rdi
    cmp rdi, r12
    jb __sf_p_after
    call __sf_c_room
    jmp __sf_p_after

;; format_end:
__sf_c_format endp

;; format_whole_fill:
; the spaces before a value that isn't on the left of its place
__sf_p_before proc
    bt r8d, 13
    jc __sf_p_nothing
    mov al, 32
    jmp __sf_p_fill
__sf_p_nothing:
    ret
__sf_p_before endp

; r15d times the character al; r15d is 0 then, or as it was where it's less
__sf_p_fill proc
    push rax
    test r15d, r15d
    jle __sf_p_filled
__sf_p_fill_next:
    mov al, byte ptr [rsp]
    mov byte ptr [rdi], al
    inc rdi
    cmp rdi, r12
    jb __sf_p_fill_more
    call __sf_c_room
__sf_p_fill_more:
    dec r15d
    jnz __sf_p_fill_next
__sf_p_filled:
    pop rax
    ret
__sf_p_fill endp

;; strlen:
; 16 bytes at a time, from where 16 start: none past the text's page is read
align 16
strlen proc
    mov rax, rdi
    mov ecx, edi
    and rax, -16
    and ecx, 15
    pxor xmm0, xmm0
    movdqa xmm1, xmmword ptr [rax]
    pcmpeqb xmm1, xmm0
    pmovmskb edx, xmm1
    shr edx, cl
    test edx, edx
    jz __sf_l_next
    bsf eax, edx
    ret
__sf_l_next:
    add rax, 16
    movdqa xmm1, xmmword ptr [rax]
    pcmpeqb xmm1, xmm0
    pmovmskb edx, xmm1
    test edx, edx
    jz __sf_l_next
    bsf edx, edx
    sub rax, rdi
    add rax, rdx
    ret
strlen endp

;; memmove: memcpy
align 16
memmove proc
    cmp rdx, 128
    jbe memcpy
    mov rax, rdi
    sub rax, rsi
    cmp rax, rdx
    jae __sf_y_apart
    ; to further on, over what's still to be read: from the end, 64 bytes at a time
    mov rax, rdi
    movups xmm4, xmmword ptr [rsi]
    movups xmm5, xmmword ptr [rsi+16]
    movups xmm6, xmmword ptr [rsi+32]
    movups xmm7, xmmword ptr [rsi+48]
    lea rcx, [rdi+rdx]
    lea rsi, [rsi+rdx]
__sf_y_back:
    movups xmm0, xmmword ptr [rsi-16]
    movups xmm1, xmmword ptr [rsi-32]
    movups xmm2, xmmword ptr [rsi-48]
    movups xmm3, xmmword ptr [rsi-64]
    movups xmmword ptr [rcx-16], xmm0
    movups xmmword ptr [rcx-32], xmm1
    movups xmmword ptr [rcx-48], xmm2
    movups xmmword ptr [rcx-64], xmm3
    sub rsi, 64
    sub rcx, 64
    sub rdx, 64
    cmp rdx, 64
    ja __sf_y_back
    movups xmmword ptr [rax], xmm4
    movups xmmword ptr [rax+16], xmm5
    movups xmmword ptr [rax+32], xmm6
    movups xmmword ptr [rax+48], xmm7
    ret
__sf_y_apart:
    ; (where it goes is less than 64 bytes before where it is: no `rep movsb`, which goes byte by byte then)
    neg rax
    cmp rax, 64
    jae memcpy
    mov rax, rdi
    jmp __sf_y_forward
memmove endp

;; memcpy:
; (all is read before any is written, up to 128 bytes: they may lie over each other)
align 16
memcpy proc
    mov rax, rdi
    cmp rdx, 16
    jb __sf_y_short
    cmp rdx, 32
    ja __sf_y_over_32
    movups xmm0, xmmword ptr [rsi]
    movups xmm1, xmmword ptr [rsi+rdx-16]
    movups xmmword ptr [rdi], xmm0
    movups xmmword ptr [rdi+rdx-16], xmm1
    ret
__sf_y_short:
    cmp edx, 8
    jb __sf_y_under_8
    mov rcx, qword ptr [rsi]
    mov rsi, qword ptr [rsi+rdx-8]
    mov qword ptr [rdi], rcx
    mov qword ptr [rdi+rdx-8], rsi
    ret
__sf_y_under_8:
    cmp edx, 4
    jb __sf_y_under_4
    mov ecx, dword ptr [rsi]
    mov esi, dword ptr [rsi+rdx-4]
    mov dword ptr [rdi], ecx
    mov dword ptr [rdi+rdx-4], esi
    ret
__sf_y_under_4:
    test edx, edx
    jz __sf_y_done
    movzx ecx, byte ptr [rsi]
    cmp edx, 1
    je __sf_y_one
    movzx r8d, word ptr [rsi+rdx-2]
    mov word ptr [rdi+rdx-2], r8w
__sf_y_one:
    mov byte ptr [rdi], cl
__sf_y_done:
    ret
__sf_y_over_32:
    movups xmm4, xmmword ptr [rsi+rdx-16]
    movups xmm5, xmmword ptr [rsi+rdx-32]
    cmp rdx, 64
    ja __sf_y_over_64
    movups xmm0, xmmword ptr [rsi]
    movups xmm1, xmmword ptr [rsi+16]
    movups xmmword ptr [rdi], xmm0
    movups xmmword ptr [rdi+16], xmm1
    movups xmmword ptr [rdi+rdx-16], xmm4
    movups xmmword ptr [rdi+rdx-32], xmm5
    ret
__sf_y_over_64:
    movups xmm6, xmmword ptr [rsi+rdx-48]
    movups xmm7, xmmword ptr [rsi+rdx-64]
    cmp rdx, 128
    ja __sf_y_over_128
    movups xmm0, xmmword ptr [rsi]
    movups xmm1, xmmword ptr [rsi+16]
    movups xmm2, xmmword ptr [rsi+32]
    movups xmm3, xmmword ptr [rsi+48]
    movups xmmword ptr [rdi], xmm0
    movups xmmword ptr [rdi+16], xmm1
    movups xmmword ptr [rdi+32], xmm2
    movups xmmword ptr [rdi+48], xmm3
    movups xmmword ptr [rdi+rdx-16], xmm4
    movups xmmword ptr [rdi+rdx-32], xmm5
    movups xmmword ptr [rdi+rdx-48], xmm6
    movups xmmword ptr [rdi+rdx-64], xmm7
    ret
__sf_y_over_128:
    cmp rdx, 2048
    jae __sf_y_long
__sf_y_forward:
    ; the last 64 bytes, then from the start, 64 at a time
    movups xmm4, xmmword ptr [rsi+rdx-16]
    movups xmm5, xmmword ptr [rsi+rdx-32]
    movups xmm6, xmmword ptr [rsi+rdx-48]
    movups xmm7, xmmword ptr [rsi+rdx-64]
    lea r8, [rdi+rdx-64]
__sf_y_next:
    movups xmm0, xmmword ptr [rsi]
    movups xmm1, xmmword ptr [rsi+16]
    movups xmm2, xmmword ptr [rsi+32]
    movups xmm3, xmmword ptr [rsi+48]
    movups xmmword ptr [rdi], xmm0
    movups xmmword ptr [rdi+16], xmm1
    movups xmmword ptr [rdi+32], xmm2
    movups xmmword ptr [rdi+48], xmm3
    add rsi, 64
    add rdi, 64
    cmp rdi, r8
    jb __sf_y_next
    movups xmmword ptr [r8+48], xmm4
    movups xmmword ptr [r8+32], xmm5
    movups xmmword ptr [r8+16], xmm6
    movups xmmword ptr [r8], xmm7
    ret
__sf_y_long:
    mov rcx, rdx
    rep movsb
    ret
memcpy endp

;; memset:
align 16
memset proc
    mov rax, rdi
    movzx esi, sil
    mov rcx, 72340172838076673
    imul rsi, rcx
    cmp rdx, 16
    jb __sf_z_short
    movq xmm0, rsi
    punpcklqdq xmm0, xmm0
    cmp rdx, 1024
    jae __sf_z_long
    movups xmmword ptr [rdi+rdx-16], xmm0
    lea rcx, [rdi+rdx-16]
__sf_z_next:
    movups xmmword ptr [rdi], xmm0
    add rdi, 16
    cmp rdi, rcx
    jb __sf_z_next
    ret
__sf_z_long:
    ; (from where 64 bytes start: that's the fastest)
    movups xmmword ptr [rdi], xmm0
    movups xmmword ptr [rdi+16], xmm0
    movups xmmword ptr [rdi+32], xmm0
    movups xmmword ptr [rdi+48], xmm0
    lea rcx, [rdi+rdx]
    add rdi, 64
    and rdi, -64
    sub rcx, rdi
    mov r8, rax
    mov eax, esi
    rep stosb
    mov rax, r8
    ret
__sf_z_short:
    cmp edx, 8
    jb __sf_z_under_8
    mov qword ptr [rdi], rsi
    mov qword ptr [rdi+rdx-8], rsi
    ret
__sf_z_under_8:
    cmp edx, 4
    jb __sf_z_under_4
    mov dword ptr [rdi], esi
    mov dword ptr [rdi+rdx-4], esi
    ret
__sf_z_under_4:
    test edx, edx
    jz __sf_z_done
    mov byte ptr [rdi], sil
    cmp edx, 1
    je __sf_z_done
    mov word ptr [rdi+rdx-2], si
__sf_z_done:
    ret
memset endp

;; memcmp:
align 16
memcmp proc
    cmp rdx, 16
    jb __sf_k_short
    lea r8, [rdx-16]
    xor ecx, ecx
__sf_k_next:
    movdqu xmm0, xmmword ptr [rdi+rcx]
    movdqu xmm1, xmmword ptr [rsi+rcx]
    pcmpeqb xmm0, xmm1
    pmovmskb eax, xmm0
    xor eax, 65535
    jnz __sf_k_here
    add rcx, 16
    cmp rcx, r8
    jb __sf_k_next
    ; the last 16
    mov rcx, r8
    movdqu xmm0, xmmword ptr [rdi+rcx]
    movdqu xmm1, xmmword ptr [rsi+rcx]
    pcmpeqb xmm0, xmm1
    pmovmskb eax, xmm0
    xor eax, 65535
    jnz __sf_k_here
    ret
__sf_k_here:
    bsf eax, eax
    add rcx, rax
    movzx eax, byte ptr [rdi+rcx]
    movzx edx, byte ptr [rsi+rcx]
    sub eax, edx
    ret
__sf_k_short:
    xor ecx, ecx
    cmp edx, 8
    jb __sf_k_bytes
    mov rax, qword ptr [rdi]
    cmp rax, qword ptr [rsi]
    jne __sf_k_bytes
    mov ecx, 8
__sf_k_bytes:
    cmp ecx, edx
    jae __sf_k_same
    movzx eax, byte ptr [rdi+rcx]
    movzx r8d, byte ptr [rsi+rcx]
    inc ecx
    sub eax, r8d
    jz __sf_k_bytes
    ret
__sf_k_same:
    xor eax, eax
    ret
memcmp endp

;; strcmp:
strcmp proc
    movzx eax, byte ptr [rdi]
    movzx edx, byte ptr [rsi]
    inc rdi
    inc rsi
    cmp eax, edx
    jne __sf_s_other
    test eax, eax
    jnz strcmp
__sf_s_other:
    sub eax, edx
    ret
strcmp endp

;; strncmp:
strncmp proc
    xor eax, eax
    test rdx, rdx
    jz __sf_o_done
    movzx eax, byte ptr [rdi]
    movzx ecx, byte ptr [rsi]
    inc rdi
    inc rsi
    dec rdx
    sub eax, ecx
    jnz __sf_o_done
    test ecx, ecx
    jnz strncmp
__sf_o_done:
    ret
strncmp endp

;; strchr:
strchr proc
    movzx esi, sil
__sf_h_next:
    movzx eax, byte ptr [rdi]
    cmp eax, esi
    je __sf_h_here
    inc rdi
    test eax, eax
    jnz __sf_h_next
    ret
__sf_h_here:
    mov rax, rdi
    ret
strchr endp

;; strcat: strlen strcpy
strcat proc
    push rdi
    push rsi
    call strlen
    pop rsi
    mov rdi, qword ptr [rsp]
    add rdi, rax
    push rax
    call strcpy
    pop rax
    pop rax
    ret
strcat endp

;; strcpy: strlen memcpy
strcpy proc
    push rdi
    push rsi
    mov rdi, rsi
    call strlen
    pop rsi
    pop rdi
    lea rdx, [rax+1]
    jmp memcpy
strcpy endp

;; abs:
abs proc
    mov eax, edi
    neg eax
    cmovs eax, edi
    ret
abs endp

;; labs:
labs proc
    mov rax, rdi
    neg rax
    cmovs rax, rdi
    ret
labs endp

;; atoi:
atoi proc
    xor eax, eax
__sf_n_space:
    movzx ecx, byte ptr [rdi]
    inc rdi
    cmp ecx, 32
    je __sf_n_space
    lea edx, [rcx-9]
    cmp edx, 5
    jb __sf_n_space
    mov esi, ecx
    cmp ecx, 45
    je __sf_n_signed
    cmp ecx, 43
    jne __sf_n_digit
__sf_n_signed:
    movzx ecx, byte ptr [rdi]
    inc rdi
__sf_n_digit:
    sub ecx, 48
    cmp ecx, 9
    ja __sf_n_read
    lea rax, [rax+rax*4]
    lea rax, [rcx+rax*2]
    movzx ecx, byte ptr [rdi]
    inc rdi
    jmp __sf_n_digit
__sf_n_read:
    cmp esi, 45
    jne __sf_n_done
    neg eax
__sf_n_done:
    ret
atoi endp

;; getenv: around entry_around
getenv proc
    mov rdx, qword ptr [__sf_c_around]
__sf_e_next:
    mov rax, qword ptr [rdx]
    add rdx, 8
    test rax, rax
    jz __sf_e_done
    mov rsi, rdi
__sf_e_same:
    movzx ecx, byte ptr [rsi]
    movzx r8d, byte ptr [rax]
    inc rsi
    inc rax
    test ecx, ecx
    jz __sf_e_whole
    cmp ecx, r8d
    je __sf_e_same
    jmp __sf_e_next
__sf_e_whole:
    cmp r8d, 61
    jne __sf_e_next
__sf_e_done:
    ret
getenv endp

;; floor:
; (one with no digits after the point, too big for an int, or no number: itself; the sign stays, a 0's too)
floor proc
    cvttsd2si rax, xmm0
    cmp rax, 1
    jo __sf_f_itself
    xorps xmm1, xmm1
    cvtsi2sd xmm1, rax
    ucomisd xmm1, xmm0
    jbe __sf_f_not_over
    dec rax
    xorps xmm1, xmm1
    cvtsi2sd xmm1, rax
__sf_f_not_over:
    movq rdx, xmm0
    shr rdx, 63
    shl rdx, 63
    movq xmm0, rdx
    orps xmm0, xmm1
__sf_f_itself:
    ret
floor endp

;; ceil:
ceil proc
    cvttsd2si rax, xmm0
    cmp rax, 1
    jo __sf_i_itself
    xorps xmm1, xmm1
    cvtsi2sd xmm1, rax
    ucomisd xmm0, xmm1
    jbe __sf_i_not_under
    inc rax
    xorps xmm1, xmm1
    cvtsi2sd xmm1, rax
__sf_i_not_under:
    movq rdx, xmm0
    shr rdx, 63
    shl rdx, 63
    movq xmm0, rdx
    orps xmm0, xmm1
__sf_i_itself:
    ret
ceil endp

;; time:
time proc
    mov eax, 201
    syscall
    ret
time endp

;; __sf_c_told:
; what the system said, as C's functions say it: -1 where it's an error's number
__sf_c_told proc
    syscall
    cmp rax, -4095
    jb __sf_c_well
    or rax, -1
__sf_c_well:
    ret
__sf_c_told endp

;; clock_gettime: __sf_c_told
clock_gettime proc
    mov eax, 228
    jmp __sf_c_told
clock_gettime endp

;; write: __sf_c_told
write proc
    mov eax, 1
    jmp __sf_c_told
write endp

;; read: __sf_c_told
read proc
    xor eax, eax
    jmp __sf_c_told
read endp

;; madvise: __sf_c_told
madvise proc
    mov eax, 28
    jmp __sf_c_told
madvise endp

;; usleep: __sf_c_told
; (seconds, and the rest of them in thousandths of a millionth)
usleep proc
    mov eax, edi
    xor edx, edx
    mov ecx, 1000000
    div ecx
    imul edx, edx, 1000
    sub rsp, 24
    mov qword ptr [rsp], rax
    mov qword ptr [rsp+8], rdx
    mov rdi, rsp
    xor esi, esi
    mov eax, 35
    call __sf_c_told
    add rsp, 24
    ret
usleep endp

;; signal: sigaction
; (what comes back from it is what the signal did before; a call it interrupts goes on)
signal proc
    sub rsp, 312
    mov qword ptr [rsp], rsi
    mov qword ptr [rsp+8], 0
    mov dword ptr [rsp+136], 268435456
    mov rsi, rsp
    lea rdx, [rsp+152]
    call sigaction
    test eax, eax
    js __sf_g_not
    mov rax, qword ptr [rsp+152]
    add rsp, 312
    ret
__sf_g_not:
    or rax, -1
    add rsp, 312
    ret
signal endp

;; sigaction: __sf_c_told
; (C's has the function, 128 bytes of signals held back meanwhile, the flags and what's run after it; the system's the
; function, the flags, what's run after it, 8 bytes of signals)
sigaction proc
    sub rsp, 72
    mov r9, rdx
    test rsi, rsi
    jz __sf_g_none
    mov rax, qword ptr [rsi]
    mov qword ptr [rsp], rax
    mov eax, dword ptr [rsi+136]
    bts eax, 26
    mov qword ptr [rsp+8], rax
    lea rax, [__sf_g_back]
    mov qword ptr [rsp+16], rax
    mov rax, qword ptr [rsi+8]
    mov qword ptr [rsp+24], rax
    mov rsi, rsp
__sf_g_none:
    test rdx, rdx
    jz __sf_g_ask
    lea rdx, [rsp+32]
__sf_g_ask:
    mov r10d, 8
    mov eax, 13
    call __sf_c_told
    test r9, r9
    jz __sf_g_done
    test eax, eax
    js __sf_g_done
    mov rcx, qword ptr [rsp+32]
    mov qword ptr [r9], rcx
    mov rcx, qword ptr [rsp+40]
    mov dword ptr [r9+136], ecx
    mov rcx, qword ptr [rsp+56]
    mov qword ptr [r9+8], rcx
__sf_g_done:
    add rsp, 72
    ret
sigaction endp
; what a signal's function returns to: on with what it came in the middle of
__sf_g_back proc
    mov eax, 15
    syscall
__sf_g_back endp

;; malloc: heap_state heap
; Blocks of up to 32 KB are in pieces of 64 KB of the program's heap, each for blocks of one size: every 16 bytes up to
; 1 KB, then 8 sizes for each twice as much (there's no more than a ninth of a block unused). A block has nothing before
; it: its piece's start, which its address says, has what's known of it. A piece nothing is left in is any size's again.
; At a piece's start: a list of the blocks given back in it [0]; the next and the last of those of its size with room
; [8, 16]; where the blocks never had start, and where the last one does [24, 32]; how many are in use [40]; whether
; it's in a list, or the one in use [44]; its blocks' size and its size's number [48, 52].
align 16
malloc proc
    cmp rdi, 1024
    ja __sf_m_not_small
    lea eax, [rdi+15]
    shr eax, 4
__sf_m_of_size:
    lea rcx, [__sf_m_now]
    mov rdx, qword ptr [rcx+rax*8]
    test rdx, rdx
    jz __sf_m_piece
    mov rcx, qword ptr [rdx]
    test rcx, rcx
    jz __sf_m_piece
    mov rsi, qword ptr [rcx]
    mov qword ptr [rdx], rsi
    inc dword ptr [rdx+40]
    mov rax, rcx
    ret
__sf_m_not_small:
    cmp rdi, 32768
    ja __sf_m_system
    ; which 8th of twice as much as the last power of 2
    lea rax, [rdi-1]
    bsr rcx, rax
    sub ecx, 3
    shr rax, cl
    lea eax, [rax+rcx*8]
    ; (8 for 1024 + 1, where rcx is 7: number 65)
    add eax, 1
    jmp __sf_m_of_size
malloc endp

;; heap: heap_new
; size number eax's piece (rdx) has no block given back: more of those never had, or another piece
__sf_m_piece proc
    test rdx, rdx
    jz __sf_m_other
__sf_m_cut:
    ; up to a page of them put in its list
    mov rcx, qword ptr [rdx+24]
    mov r8, qword ptr [rdx+32]
    cmp rcx, r8
    ja __sf_m_full
    mov r9d, dword ptr [rdx+48]
    lea r10, [rcx+4000]
    cmp r10, r8
    cmova r10, r8
    ; (the first is the caller's)
    mov rdi, rcx
    lea r11, [rcx+r9]
    cmp r11, r10
    ja __sf_m_only
    mov qword ptr [rdx], r11
__sf_m_link:
    mov rcx, r11
    add r11, r9
    cmp r11, r10
    ja __sf_m_linked
    mov qword ptr [rcx], r11
    jmp __sf_m_link
__sf_m_linked:
    mov qword ptr [rcx], 0
__sf_m_only:
    mov qword ptr [rdx+24], r11
    inc dword ptr [rdx+40]
    mov rax, rdi
    ret
__sf_m_full:
    mov dword ptr [rdx+44], 0
    lea rcx, [__sf_m_now]
    mov qword ptr [rcx+rax*8], 0
__sf_m_other:
    ; one of those with room
    lea rcx, [__sf_m_more]
    mov rdx, qword ptr [rcx+rax*8]
    test rdx, rdx
    jz __sf_m_fresh
    mov rsi, qword ptr [rdx+8]
    mov qword ptr [rcx+rax*8], rsi
    test rsi, rsi
    jz __sf_m_last
    mov qword ptr [rsi+16], 0
__sf_m_last:
    lea rcx, [__sf_m_now]
    mov qword ptr [rcx+rax*8], rdx
    mov rcx, qword ptr [rdx]
    mov rsi, qword ptr [rcx]
    mov qword ptr [rdx], rsi
    inc dword ptr [rdx+40]
    mov rax, rcx
    ret
__sf_m_fresh:
    call __sf_m_new
    test rdx, rdx
    jz __sf_m_none
    lea rcx, [__sf_m_now]
    mov qword ptr [rcx+rax*8], rdx
    ; its blocks' size: 16 times the number up to 64, then (8 + the rest) << (7 + the eighth)
    mov ecx, eax
    mov esi, eax
    shl esi, 4
    jnz __sf_m_some
    mov esi, 16
__sf_m_some:
    cmp eax, 64
    jbe __sf_m_sized
    lea ecx, [rax-65]
    mov esi, ecx
    and esi, 7
    shr ecx, 3
    add esi, 9
    add ecx, 7
    shl esi, cl
__sf_m_sized:
    mov dword ptr [rdx+48], esi
    mov dword ptr [rdx+52], eax
    mov dword ptr [rdx+40], 0
    mov dword ptr [rdx+44], 1
    mov qword ptr [rdx], 0
    lea rcx, [rdx+64]
    mov qword ptr [rdx+24], rcx
    lea rcx, [rdx+65536]
    sub rcx, rsi
    mov qword ptr [rdx+32], rcx
    jmp __sf_m_cut
__sf_m_none:
    xor eax, eax
    ret
__sf_m_piece endp

;; heap_new: heap_system
; rdx: a piece of the heap (0 where the system has no more), eax as it was
__sf_m_new proc
    mov rdx, qword ptr [__sf_m_empty]
    test rdx, rdx
    jz __sf_m_wider
    mov rcx, qword ptr [rdx+8]
    mov qword ptr [__sf_m_empty], rcx
    ret
__sf_m_wider:
    mov rdx, qword ptr [__sf_m_used]
    cmp rdx, qword ptr [__sf_m_given]
    jb __sf_m_room
    push rax
    ; (the blocks kept go back before the heap takes more)
    cmp qword ptr [__sf_m_kept_all], 0
    je __sf_m_none_kept
    call __sf_m_let_go
    mov rdx, qword ptr [__sf_m_used]
__sf_m_none_kept:
    mov rdi, qword ptr [__sf_m_low]
    test rdi, rdi
    jnz __sf_m_wider_by
    ; (where the program's data ends, on 64 KB)
    mov eax, 12
    syscall
    add rax, 65535
    and rax, -65536
    mov qword ptr [__sf_m_low], rax
    mov rdi, rax
    xor edx, edx
__sf_m_wider_by:
    ; an eighth more of it, 128 KB at least
    mov rcx, rdx
    shr rcx, 3
    add rcx, 131072
    and rcx, -65536
    add rdi, rdx
    add rdi, rcx
    push rdi
    mov eax, 12
    syscall
    pop rdi
    cmp rax, rdi
    jne __sf_m_no_wider
    sub rdi, qword ptr [__sf_m_low]
    mov qword ptr [__sf_m_given], rdi
    pop rax
    mov rdx, qword ptr [__sf_m_used]
__sf_m_room:
    add qword ptr [__sf_m_used], 65536
    add rdx, qword ptr [__sf_m_low]
    ret
__sf_m_no_wider:
    pop rax
    xor edx, edx
    ret
__sf_m_new endp

;; heap_system:
; a block of rdi bytes, more than 32 KB, is the system's own: whole pages, with how many bytes they are 64 before it (so what's
; read 32 or 64 bytes at a time is never on two lines of the cache)
__sf_m_system proc
    mov rax, rdi
    shr rax, 47
    jnz __sf_m_refused
    add rdi, 4159
    and rdi, -4096
    ; the smallest of those kept that's as big: its first part, if it's more than an eighth bigger, and the rest is kept
    lea rdx, [__sf_m_kept]
    or r8, -1
    xor r9d, r9d
    mov ecx, 32
__sf_m_look:
    mov rsi, qword ptr [rdx+8]
    cmp rsi, rdi
    jb __sf_m_look_on
    cmp rsi, r8
    jae __sf_m_look_on
    mov r8, rsi
    mov r9, rdx
__sf_m_look_on:
    add rdx, 16
    dec ecx
    jnz __sf_m_look
    test r9, r9
    jz __sf_m_ask
    mov rax, qword ptr [r9]
    mov rcx, r8
    sub rcx, rdi
    mov rsi, rdi
    shr rsi, 3
    cmp rcx, rsi
    ja __sf_m_split
    mov rdi, r8
    xor ecx, ecx
__sf_m_split:
    lea rsi, [rax+rdi]
    test rcx, rcx
    cmovz rsi, rcx
    mov qword ptr [r9], rsi
    mov qword ptr [r9+8], rcx
    mov qword ptr [rax], rdi
    sub qword ptr [__sf_m_kept_all], rdi
    add qword ptr [__sf_m_live], rdi
    add rax, 64
    ret
__sf_m_ask:
    ; (those kept go back first where they'd make it more than the program had at any time)
    push rdi
    mov rax, qword ptr [__sf_m_live]
    add rax, rdi
    mov rdx, rax
    add rdx, qword ptr [__sf_m_kept_all]
    cmp rdx, qword ptr [__sf_m_most]
    jbe __sf_m_map
    cmp rax, qword ptr [__sf_m_most]
    jbe __sf_m_not_most
    mov qword ptr [__sf_m_most], rax
__sf_m_not_most:
    call __sf_m_let_go
__sf_m_map:
    mov rsi, qword ptr [rsp]
    xor edi, edi
    mov edx, 3
    mov r10d, 34
    or r8, -1
    xor r9d, r9d
    mov eax, 9
    syscall
    pop rdi
    cmp rax, -4095
    jae __sf_m_refused
    mov qword ptr [rax], rdi
    add qword ptr [__sf_m_live], rdi
    add rax, 64
    ret
__sf_m_refused:
    xor eax, eax
    ret
__sf_m_system endp

; the blocks kept are the system's again, and the pages of the pieces nothing is in, but each one's first
__sf_m_let_go proc
    push rbx
    push rbp
    lea rbx, [__sf_m_kept]
    mov ebp, 32
__sf_m_go_next:
    mov rdi, qword ptr [rbx]
    test rdi, rdi
    jz __sf_m_gone
    mov rsi, qword ptr [rbx+8]
    mov eax, 11
    syscall
    mov qword ptr [rbx], 0
    mov qword ptr [rbx+8], 0
__sf_m_gone:
    add rbx, 16
    dec ebp
    jnz __sf_m_go_next
    mov qword ptr [__sf_m_kept_all], 0
    mov rbx, qword ptr [__sf_m_empty]
    jmp __sf_m_go_piece
__sf_m_go_pages:
    ; (those after one that went before went as well)
    cmp dword ptr [rbx+44], 2
    je __sf_m_went
    mov dword ptr [rbx+44], 2
    lea rdi, [rbx+4096]
    mov esi, 61440
    mov edx, 4
    mov eax, 28
    syscall
    mov rbx, qword ptr [rbx+8]
__sf_m_go_piece:
    test rbx, rbx
    jnz __sf_m_go_pages
__sf_m_went:
    pop rbp
    pop rbx
    ret
__sf_m_let_go endp

;; calloc: malloc memset
; (a size past 64 bits is one there's no room for; pages the system just gave are 0 already)
calloc proc
    mov rax, rdi
    mul rsi
    jo __sf_c_no_room
    push rbx
    mov rbx, rax
    mov rdi, rax
    cmp rax, 32768
    ja __sf_c_big
    call malloc
    jmp __sf_c_clear
__sf_c_big:
    ; (r9: where it was kept, 0 if the system just gave it)
    call __sf_m_system
    test r9, r9
    jz __sf_c_cleared
__sf_c_clear:
    test rax, rax
    jz __sf_c_cleared
    mov rdi, rax
    xor esi, esi
    mov rdx, rbx
    pop rbx
    jmp memset
__sf_c_cleared:
    pop rbx
    ret
__sf_c_no_room:
    xor eax, eax
    ret
calloc endp

;; free: malloc
align 16
free proc
    mov rax, rdi
    sub rax, qword ptr [__sf_m_low]
    cmp rax, qword ptr [__sf_m_used]
    jae __sf_m_free_system
    mov rdx, rdi
    and rdx, -65536
    mov rax, qword ptr [rdx]
    mov qword ptr [rdi], rax
    mov qword ptr [rdx], rdi
    dec dword ptr [rdx+40]
    jz __sf_m_free_last
    cmp dword ptr [rdx+44], 0
    je __sf_m_free_first
    ret
__sf_m_free_first:
    ; its piece was full, and in no list: it's one with room now
    mov dword ptr [rdx+44], 1
    mov eax, dword ptr [rdx+52]
    lea rcx, [__sf_m_more]
    mov rsi, qword ptr [rcx+rax*8]
    mov qword ptr [rdx+8], rsi
    mov qword ptr [rdx+16], 0
    mov qword ptr [rcx+rax*8], rdx
    test rsi, rsi
    jz __sf_m_free_done
    mov qword ptr [rsi+16], rdx
__sf_m_free_done:
    ret
__sf_m_free_last:
    ; nothing is left in its piece: it's any size's, but the one its size's next block is from
    mov eax, dword ptr [rdx+52]
    lea rcx, [__sf_m_now]
    cmp rdx, qword ptr [rcx+rax*8]
    je __sf_m_free_done
    cmp dword ptr [rdx+44], 0
    je __sf_m_unlisted
    mov rsi, qword ptr [rdx+8]
    mov rdi, qword ptr [rdx+16]
    test rsi, rsi
    jz __sf_m_no_next
    mov qword ptr [rsi+16], rdi
__sf_m_no_next:
    test rdi, rdi
    jz __sf_m_no_last
    mov qword ptr [rdi+8], rsi
    jmp __sf_m_unlisted
__sf_m_no_last:
    lea rcx, [__sf_m_more]
    mov qword ptr [rcx+rax*8], rsi
__sf_m_unlisted:
    mov rax, qword ptr [__sf_m_empty]
    mov qword ptr [rdx+8], rax
    mov qword ptr [__sf_m_empty], rdx
    ret
__sf_m_free_system:
    test rdi, rdi
    jz __sf_m_free_done
    ; one of the system's own: kept for the next (but one of more than 32 MB, or with no room for it among those kept),
    ; together with those kept right before and after it
    sub rdi, 64
    mov rsi, qword ptr [rdi]
    sub qword ptr [__sf_m_live], rsi
    cmp rsi, 33554432
    ja __sf_m_unmap
    lea rdx, [__sf_m_kept]
    mov r10, rsi
    xor r9d, r9d
    mov ecx, 32
__sf_m_place:
    mov rax, qword ptr [rdx]
    test rax, rax
    jz __sf_m_vacant
    mov r8, qword ptr [rdx+8]
    lea r11, [rax+r8]
    cmp r11, rdi
    je __sf_m_before
    lea r11, [rdi+rsi]
    cmp r11, rax
    jne __sf_m_place_on
    jmp __sf_m_join
__sf_m_before:
    mov rdi, rax
__sf_m_join:
    add rsi, r8
    mov qword ptr [rdx], 0
    mov qword ptr [rdx+8], 0
__sf_m_vacant:
    mov r9, rdx
__sf_m_place_on:
    add rdx, 16
    dec ecx
    jnz __sf_m_place
    test r9, r9
    jz __sf_m_unmap
    mov qword ptr [r9], rdi
    mov qword ptr [r9+8], rsi
    add qword ptr [__sf_m_kept_all], r10
    ret
__sf_m_unmap:
    mov eax, 11
    syscall
    ret
free endp

;; realloc: malloc free memcpy
realloc proc
    test rdi, rdi
    jz __sf_r_new
    test rsi, rsi
    jz __sf_r_none
    mov rax, rdi
    sub rax, qword ptr [__sf_m_low]
    cmp rax, qword ptr [__sf_m_used]
    jae __sf_r_system
    ; the same block, where it's big enough and not more than twice what's asked for
    mov rdx, rdi
    and rdx, -65536
    mov edx, dword ptr [rdx+48]
    cmp rsi, rdx
    ja __sf_r_move
    lea rax, [rsi+rsi+16]
    cmp rax, rdx
    jb __sf_r_less
    mov rax, rdi
    ret
__sf_r_new:
    mov rdi, rsi
    jmp malloc
__sf_r_none:
    sub rsp, 8
    call free
    xor eax, eax
    add rsp, 8
    ret
__sf_r_less:
    mov rdx, rsi
__sf_r_move:
    ; another block, with the first rdx bytes of this one
    push rbx
    push rbp
    push rdx
    mov rbx, rdi
    mov rdi, rsi
    call malloc
    pop rdx
    test rax, rax
    jz __sf_r_moved
    mov rbp, rax
    mov rdi, rax
    mov rsi, rbx
    call memcpy
    mov rdi, rbx
    call free
    mov rax, rbp
__sf_r_moved:
    pop rbp
    pop rbx
    ret
__sf_r_system:
    mov rdx, qword ptr [rdi-64]
    cmp rsi, 32768
    jbe __sf_r_less
    mov rax, rsi
    shr rax, 47
    jnz __sf_r_refused
    ; as many pages as it takes: the system moves them, not what's in them
    add rsi, 4159
    and rsi, -4096
    cmp rsi, rdx
    je __sf_r_same
    push rdi
    push rdx
    push rsi
    mov rax, qword ptr [__sf_m_live]
    sub rax, rdx
    add rax, rsi
    mov rcx, rax
    add rcx, qword ptr [__sf_m_kept_all]
    cmp rcx, qword ptr [__sf_m_most]
    jbe __sf_r_remap
    cmp rax, qword ptr [__sf_m_most]
    jbe __sf_r_not_most
    mov qword ptr [__sf_m_most], rax
__sf_r_not_most:
    call __sf_m_let_go
__sf_r_remap:
    mov rdx, qword ptr [rsp]
    mov rsi, qword ptr [rsp+8]
    mov rdi, qword ptr [rsp+16]
    sub rdi, 64
    mov r10d, 1
    mov eax, 25
    syscall
    pop rsi
    pop rdx
    pop rdi
    cmp rax, -4095
    jae __sf_r_not_moved
    mov qword ptr [rax], rsi
    sub rsi, rdx
    add qword ptr [__sf_m_live], rsi
    add rax, 64
    ret
__sf_r_same:
    mov rax, rdi
    ret
__sf_r_not_moved:
    ; (one the system has in parts it treats in different ways: copied)
    sub rsi, 64
    sub rdx, 64
    cmp rdx, rsi
    cmova rdx, rsi
    jmp __sf_r_move
__sf_r_refused:
    xor eax, eax
    ret
realloc endp

;; end:

surf_text ends
end
