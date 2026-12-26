option casemap:none

public main
extrn puts:proc

.data
lit0 db "a", 0

surf_text segment align(64) alias(".text$mn") 'CODE'
main proc
    push rbx
    xor ebx, ebx
    align 64
label_1:
    inc ebx
    cmp ebx, 100
    jl label_1
    align 32
label_2:
    dec ebx
    jne label_2
    align 16
label_3:
    lea rcx, [lit0]
    call puts
    inc ebx
    cmp ebx, 3
    jl label_3
    je label_1
    align 64
label_4:
    pop rbx
    ret
main endp
surf_text ends
end
