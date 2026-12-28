; Every form of instruction in what Surf writes for its tests, examples and benchmarks, once (gathered from
; their listings), and data of each kind. It isn't a program: `tests/assembler.rs` assembles it.
option casemap:none

extrn outside:proc
public text

.data?
align 8
room db 40 dup(?)
.data
text db "a ""quoted"" text; with %d",10,0
align 8
numbers dq 5, -5, 18446744073709551615, text+2, __trap
    dd 1, -1, 4294967295
    dw 2, 0FFFFh
    db 1, 255
.code
first proc
    align 16
near_0:
    adc eax, 0
    adc eax, dword ptr [r10+rcx*4]
    adc ebx, 0
    adc r9d, 0
    adc rdx, 0
    add byte ptr [rax], 100
    add dword ptr [r13], eax
    add dword ptr [r8+rax*4], edx
    add dword ptr [r8+rdx*4], eax
    add dword ptr [rax], 10
    add dword ptr [rax], 294967296
    add dword ptr [rbp-304], 1
    add dword ptr [rbp], 100
    add dword ptr [rbx+220], r10d
    add dword ptr [rbx+4], esi
    add dword ptr [rbx-16], r9d
    add dword ptr [rcx+220], edi
    add dword ptr [rcx], edx
    add dword ptr [rdx+rax*4], r8d
    add dword ptr [rsi+4], 12
    add dword ptr [rsi+4], r12d
    add dword ptr [rsi-16], ebx
    add dword ptr [rsp+128], 50
    add dword ptr [rsp+280], eax
    add dword ptr [rsp+352], ecx
    add dword ptr [rsp+48], r9d
    add dword ptr [rsp+64], eax
    add dword ptr [rsp+64], edi
    add dword ptr [rsp+872], r12d
    add dword ptr [rsp+88], 8
    add dword ptr [rsp+rax*4+5264], eax
    add dword ptr [rsp+rdi*4+128], 10
    add dword ptr [rsp+rsi*4+72], eax
    add dword ptr [rsp], edx
    add dword ptr [second], 5
    add dword ptr [text], eax
    add eax, 1
    add eax, 12345
    add eax, 255
    add eax, dword ptr [r8+48]
    add eax, dword ptr [r8+r9*4]
    add eax, dword ptr [r8+rdx*4]
    add eax, dword ptr [r8]
    add eax, dword ptr [rbp+8]
    add eax, dword ptr [rbp+rcx*4]
    add eax, dword ptr [rbx+212]
    add eax, dword ptr [rbx+8]
    add eax, dword ptr [rbx+rcx*4]
    add eax, dword ptr [rcx]
    add eax, dword ptr [rdx+r8*4]
    add eax, dword ptr [rdx+rbx*8+4]
    add eax, dword ptr [rsp+480]
    add eax, dword ptr [rsp+48]
    add eax, dword ptr [rsp+rcx*4+144]
    add eax, dword ptr [rsp+rcx*4+80]
    add eax, dword ptr [rsp+rcx*4]
    add eax, dword ptr [numbers]
    add eax, dword ptr [room+132]
    add eax, dword ptr [outside+52]
    add eax, eax
    add eax, ecx
    add eax, r13d
    add ebp, eax
    add ebx, 1
    add ebx, dword ptr [r12+rax*4]
    add ebx, dword ptr [rcx+rax*8+4]
    add ebx, dword ptr [rcx+rax*8]
    add ebx, dword ptr [rsp+6028]
    add ebx, dword ptr [outside+20]
    add ebx, r8d
    add ecx, dword ptr [r14]
    add ecx, dword ptr [r8+rdx*4]
    add ecx, dword ptr [rbx+r12*4]
    add ecx, dword ptr [rsp+rax*4+320]
    add edi, 255
    add edi, dword ptr [rsp+80]
    add edx, 97
    add edx, dword ptr [r8+r9*4]
    add edx, dword ptr [rax]
    add edx, dword ptr [rbx+rcx*4+24]
    add edx, dword ptr [rcx+204]
    add edx, dword ptr [rcx+r8*4+4]
    add edx, dword ptr [rcx+r9*4]
    add edx, dword ptr [rcx+rax*4]
    add edx, dword ptr [rsp]
    add edx, dword ptr [text]
    add edx, dword ptr [numbers+128]
    add edx, ecx
    add esi, 1234567
    add esi, dword ptr [r14+12]
    add esi, dword ptr [rbp+rbx*4]
    add esi, dword ptr [rbx+4]
    add esi, dword ptr [rsp+rbp*4+32]
    add esi, dword ptr [rsp+rdi*4+40]
    add qword ptr [r14], 10
    add qword ptr [rbp], 10
    add qword ptr [rcx], 4
    add qword ptr [room], 1000000007
    add qword ptr [outside], rax
    add qword ptr [second], rcx
    add r10, qword ptr [r9]
    add r10d, dword ptr [rdx+rax*8+4]
    add r10d, r8d
    add r11, 128
    add r12, rdi
    add r12d, 12345
    add r12d, eax
    add r12d, ecx
    add r13, qword ptr [r12]
    add r13d, 3
    add r13d, dword ptr [rax]
    add r13d, dword ptr [rsp+rsi*4+432]
    add r14, qword ptr [rsi]
    add r14d, 1
    add r14d, dword ptr [rbp+8]
    add r14d, dword ptr [rsp+r15*4+40]
    add r14d, dword ptr [rsp+rsi*4+56]
    add r15, qword ptr [r13+rax*8]
    add r15, qword ptr [rdi+rax*8]
    add r15d, dword ptr [r10+r12*4]
    add r15d, dword ptr [rsi+r13*4]
    add r15d, dword ptr [rsp+40]
    add r15d, dword ptr [rsp+536]
    add r8, qword ptr [outside]
    add r8, qword ptr [rax+rcx*8+16384]
    add r8, qword ptr [rsp+176]
    add r8, r12
    add r8, rax
    add r8d, 255
    add r8d, dword ptr [r13]
    add r8d, dword ptr [rcx+204]
    add r8d, dword ptr [rcx+8]
    add r8d, dword ptr [room+100]
    add r9, 24
    add r9, qword ptr [rbp]
    add r9d, dword ptr [r10]
    add r9d, dword ptr [r8+8]
    add r9d, dword ptr [r8+rdx*4]
    add r9d, dword ptr [rbp+rcx*4]
    add r9d, dword ptr [rcx+rax*4]
    add r9d, dword ptr [rsi+r8*4]
    add r9d, dword ptr [numbers+152]
    add rax, 4
    add rax, qword ptr [r12]
    add rax, qword ptr [r14]
    add rax, qword ptr [rbp]
    add rax, qword ptr [rcx]
    add rax, qword ptr [rdi+24]
    add rax, qword ptr [rsi+16384]
    add rax, qword ptr [rsp+392]
    add rax, qword ptr [rsp+72]
    add rax, qword ptr [numbers]
    add rax, r8
    add rax, rcx
    add rbp, qword ptr [rsi]
    add rbx, qword ptr [rdi+rax*8]
    add rbx, r11
    add rbx, rax
    add rbx, rcx
    add rcx, qword ptr [r12]
    add rcx, qword ptr [r14]
    add rcx, qword ptr [rax+16384]
    add rcx, qword ptr [rbp]
    add rcx, qword ptr [rsp+320]
    add rcx, qword ptr [rsp+96]
    add rcx, qword ptr [rsp+rax*8+2128]
    add rdi, qword ptr [r12+rax*8]
    add rdi, qword ptr [rbx+16]
    add rdx, qword ptr [outside]
    add rdx, qword ptr [rax+rcx*8+16384]
    add rsi, qword ptr [r13+rdx*8]
    add rsi, qword ptr [r8+rdx*8]
    add rsp, 24
    add rsp, 376
    add word ptr [rcx+4], dx
    add word ptr [rsp+340], 2
    add word ptr [rsp+348], -25536
    addpd xmm0, xmmword ptr [rcx+rax*8+16]
    addpd xmm1, xmm1
    addpd xmm1, xmmword ptr [second]
    addpd xmm12, xmm4
    addpd xmm12, xmmword ptr [numbers]
    addpd xmm5, xmm13
    addpd xmm9, xmm12
    addsd xmm0, qword ptr [second]
    addsd xmm0, qword ptr [r10+r13*8]
    addsd xmm0, qword ptr [r13+r8*8]
    addsd xmm0, qword ptr [rbp+rcx*8]
    addsd xmm0, qword ptr [rcx+r8*8]
    addsd xmm0, qword ptr [rcx+rax*8-8]
    addsd xmm0, qword ptr [rsp+72]
    addsd xmm0, qword ptr [rsp+rax*8+48]
    addsd xmm0, qword ptr [rsp+rax*8]
    addsd xmm0, qword ptr [rsp]
    addsd xmm0, xmm8
    addsd xmm1, qword ptr [rax+rcx*8+8]
    addsd xmm1, qword ptr [rcx+16]
    addsd xmm1, qword ptr [rcx]
    addsd xmm11, qword ptr [rbx]
    addsd xmm12, xmm8
    addsd xmm14, qword ptr [rax+rcx*8+8]
    addsd xmm2, qword ptr [r8+rax*8]
    addsd xmm2, qword ptr [rax+rcx*8]
    addsd xmm2, qword ptr [rsi+8192]
    addsd xmm2, xmm1
    addsd xmm3, qword ptr [rsp+152]
    addsd xmm4, qword ptr [rax+rcx*8+8192]
    addsd xmm6, qword ptr [rsp+rcx*8+288]
    addsd xmm7, qword ptr [rsp+r8*8+1360]
    addsd xmm8, qword ptr [rax+rcx*8+8192]
    addsd xmm8, qword ptr [rsp+680]
    addsd xmm8, qword ptr [rsp+72]
    addsd xmm8, xmm4
    addsd xmm9, qword ptr [outside]
    addsd xmm9, qword ptr [rax+8192]
    addsd xmm9, qword ptr [rax+8]
    addsd xmm9, qword ptr [rbx+rax*8]
    and al, r11b
    and cl, r11b
    and dword ptr [r13], 0
    and dword ptr [r14+16], 0
    and dword ptr [r14], 0
    and dword ptr [r8+rdx*4], 0
    and dword ptr [rax], 0
    and dword ptr [rbp+776], 0
    and dword ptr [rbp+8], 0
    and dword ptr [rbx+204], 0
    and dword ptr [rcx+rax*8+4], 0
    and dword ptr [rdi+36], 0
    and dword ptr [rdi+rbx*4], 0
    and dword ptr [rsp+224], 0
    and dword ptr [rsp+40], 0
    and dword ptr [rsp+r14*4+96], 0
    and dword ptr [rsp+rax*4+424], 0
    and dword ptr [rsp+rax*4+48], 0
    and dword ptr [rsp+rax*4], 0
    and dword ptr [rsp], 0
    and dword ptr [room+4], 0
    and dword ptr [outside], 0
    and eax, 1
    and eax, 2047
    and eax, 255
    and eax, 3
    and eax, dword ptr [rsp+3368]
    and eax, dword ptr [rsp+96]
    and eax, ecx
    and eax, r12d
    and ebx, 3221422080
    and ecx, 255
    and ecx, dword ptr [r10+rax*4]
    and ecx, dword ptr [rsp+128]
    and ecx, dword ptr [rsp+56]
    and ecx, dword ptr [rsp+rax*4+192]
    and ecx, esi
    and ecx, r10d
    and edi, 3
    and edx, 1
    and edx, dword ptr [rcx]
    and edx, dword ptr [rsi+rax*4]
    and esi, 65535
    and esi, eax
    and qword ptr [r14+16], 0
    and qword ptr [r8+rbx*8], 0
    and qword ptr [r8], 0
    and qword ptr [rbp+768], 0
    and qword ptr [rbp+8], 0
    and qword ptr [rbp+rax*8], 0
    and qword ptr [rbx], 0
    and qword ptr [rcx+rax*8], 0
    and qword ptr [rdx+8], 0
    and qword ptr [rsi-12], 0
    and qword ptr [rsp+144], 0
    and qword ptr [rsp+168], 65535
    and qword ptr [rsp+48], 0
    and qword ptr [rsp+rax*8], 0
    and qword ptr [rsp], 0
    and qword ptr [numbers], 0
    and r10d, dword ptr [rcx+rax*4]
    and r12d, edi
    and r13d, 1
    and r15d, 1048575
    and r15d, dword ptr [rsp+664]
    and r15d, eax
    and r8, 2097151
    and r8, qword ptr [r13+rdx]
    and r8, rax
    and r8d, 255
    and r8d, 3
    and r8d, dword ptr [rsp+72]
    and r8d, r10d
    and r9, qword ptr [r10]
    and r9, qword ptr [r8+rax]
    and r9, rdx
    and rax, qword ptr [r13+rcx]
    and rax, qword ptr [r14+rcx]
    and rax, qword ptr [rdi+rcx]
    and rax, qword ptr [rsp+264]
    and rax, qword ptr [rsp+48]
    and rax, r14
    and rax, rdx
    and rcx, 1
    and rcx, qword ptr [rbp+rdx]
    and rcx, qword ptr [rbx]
    and rcx, qword ptr [rsp+256]
    and rcx, qword ptr [rsp+40]
    and rcx, r12
    and rcx, rax
    and rcx, rbx
    and rdx, 255
    and rdx, qword ptr [r15+rax]
    and rsi, 1048575
    and rsi, qword ptr [rbx+rdx]
    and rsp, -16
    and word ptr [rsp+136], 0
    and word ptr [rsp+52], 0
    andnps xmm15, xmm0
    andnps xmm15, xmm8
    andps xmm11, xmm0
    andps xmm12, xmm15
    andps xmm3, xmm1
    andps xmm3, xmmword ptr [text]
    andps xmm7, xmm15
    andps xmm8, xmmword ptr [room]
    bt eax, 31
    bt ebp, 1
    bt ebp, 15
    bt edi, edx
    bt edx, eax
    bt r15d, ecx
    bt r8d, 31
    bt r8d, r9d
    btc rax, 63
    bts eax, 31
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call qword ptr [rcx]
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    call outside
    call second
    cdq
    cmova r8, rsi
    cmova rax, rdx
    cmova rbx, rcx
    cmovae r12, rsi
    cmovb eax, edx
    cmovb eax, r8d
    cmovb ebp, ecx
    cmovb ebp, r9d
    cmovb r12d, r8d
    cmovb r8d, ecx
    cmovb rax, rdx
    cmovbe rax, rdx
    cmovbe rsi, rdi
    cmove eax, ecx
    cmove eax, r8d
    cmove ecx, eax
    cmove ecx, edx
    cmove edi, r15d
    cmove r10d, edx
    cmove r13, rax
    cmove r14, r8
    cmove r15d, eax
    cmove r8, rbp
    cmove r8d, r10d
    cmove rax, r13
    cmove rax, rcx
    cmove rcx, rbp
    cmove rdx, r15
    cmove rdx, rax
    cmovg eax, edx
    cmovg eax, r8d
    cmovg edi, r15d
    cmovg esi, eax
    cmovg esi, edx
    cmovg r13d, eax
    cmovg r13d, r12d
    cmovg r14, rcx
    cmovg r9d, edi
    cmovg rax, r13
    cmovg rax, rcx
    cmovg rbx, r12
    cmovg rdi, rsi
    cmovg rdx, rax
    cmovge eax, ecx
    cmovge eax, r8d
    cmovge ecx, r13d
    cmovge edi, eax
    cmovge edx, esi
    cmovge r10, rcx
    cmovge r12d, eax
    cmovge r8, r9
    cmovge r9d, ecx
    cmovge r9d, r12d
    cmovge rax, rcx
    cmovge rsi, rdi
    cmovl eax, ecx
    cmovl eax, r8d
    cmovl ebx, r8d
    cmovl ecx, eax
    cmovl esi, ebx
    cmovl r12d, ecx
    cmovl r13d, eax
    cmovl r9, rcx
    cmovl rax, r13
    cmovl rax, rsi
    cmovl rdi, rsi
    cmovle eax, ecx
    cmovle edi, eax
    cmovle esi, ecx
    cmovle esi, r15d
    cmovle r12d, esi
    cmovle r12d, r15d
    cmovle rax, r13
    cmovle rsi, rdi
    cmovne eax, ecx
    cmovne ecx, eax
    cmovne ecx, edx
    cmovne ecx, r9d
    cmovne r13d, eax
    cmovne r14, rbx
    cmovne r15, r12
    cmovne r8d, r9d
    cmovne r9d, edi
    cmovne rax, rdx
    cmovne rbx, rdx
    cmovne rcx, rax
    cmovns eax, esi
    cmovns ebp, edx
    cmovns edx, eax
    cmovns r13d, eax
    cmovns r13d, r8d
    cmovns r9d, ebx
    cmovs eax, r11d
    cmovs ecx, r11d
    cmovs r8d, r11d
    cmp byte ptr [r10+16], 0
    cmp byte ptr [r12+12], 0
    cmp byte ptr [r12+rax], 0
    cmp byte ptr [r12], 0
    cmp byte ptr [r14+rax], 0
    cmp byte ptr [r15+r14], 0
    cmp byte ptr [r8+rax], 1
    cmp byte ptr [r8+rdx-1], 32
    cmp byte ptr [r9], 0
    cmp byte ptr [rax+r13], 0
    cmp byte ptr [rbp+12], 0
    cmp byte ptr [rbp+r8], 0
    cmp byte ptr [rbp+rbx], 0
    cmp byte ptr [rbp-376], 0
    cmp byte ptr [rbp], 0
    cmp byte ptr [rbx+12], 0
    cmp byte ptr [rdi+r12], 0
    cmp byte ptr [rdi+r14], 0
    cmp byte ptr [rdi+rax+256], 0
    cmp byte ptr [rsi+rax], 1
    cmp byte ptr [rsi+rcx], 0
    cmp byte ptr [rsi+rdx-1], 48
    cmp byte ptr [rsi], 0
    cmp byte ptr [rsp+440], 0
    cmp byte ptr [rsp+r14+304], 0
    cmp byte ptr [rsp+r15+88], 0
    cmp byte ptr [rsp+r8+120], 1
    cmp byte ptr [rsp+rax+136], 0
    cmp byte ptr [rsp+rax+40], 1
    cmp byte ptr [rsp+rax+88], 0
    cmp byte ptr [rsp+rbp+336], 0
    cmp byte ptr [text], 0
    cmp byte ptr [numbers+1], 0
    cmp dword ptr [r10+rax*4], r8d
    cmp dword ptr [r10+rcx*4+1152], eax
    cmp dword ptr [r12+r13*4], edi
    cmp dword ptr [r12+r15*4], edi
    cmp dword ptr [r12+rax*4], 0
    cmp dword ptr [r12+rax*8], edx
    cmp dword ptr [r12], 0
    cmp dword ptr [r12], 1
    cmp dword ptr [r13+32], eax
    cmp dword ptr [r13+48], r15d
    cmp dword ptr [r13+rax*4], r8d
    cmp dword ptr [r13+rax*8], edx
    cmp dword ptr [r13-24], 1
    cmp dword ptr [r13], 0
    cmp dword ptr [r13], 1
    cmp dword ptr [r14+8], 3
    cmp dword ptr [r14+rax*4], 0
    cmp dword ptr [r14], 1
    cmp dword ptr [r14], 4
    cmp dword ptr [r15-24], 1
    cmp dword ptr [r8+4], edx
    cmp dword ptr [r8+4], r10d
    cmp dword ptr [r8+8], 1
    cmp dword ptr [r8+8], eax
    cmp dword ptr [r8+r9*4], 0
    cmp dword ptr [r8+rax*4], ecx
    cmp dword ptr [r8+rax*8+4], r9d
    cmp dword ptr [r8+rax*8], r9d
    cmp dword ptr [r8+rcx*8+4], ebp
    cmp dword ptr [r8+rcx*8], ebp
    cmp dword ptr [r8+rdx*4], eax
    cmp dword ptr [r8], eax
    cmp dword ptr [r8], edx
    cmp dword ptr [r8], r10d
    cmp dword ptr [r9+r8*8+4], r10d
    cmp dword ptr [r9+r8*8], r10d
    cmp dword ptr [rax+72], r12d
    cmp dword ptr [rax+8], 1
    cmp dword ptr [rax+r13*4], ecx
    cmp dword ptr [rax+r8+8], ecx
    cmp dword ptr [rax+r9+8], r8d
    cmp dword ptr [rax+rdx+8], r9d
    cmp dword ptr [rax-16], r8d
    cmp dword ptr [rax], -1073741795
    cmp dword ptr [rax], 1
    cmp dword ptr [rbp+36], 0
    cmp dword ptr [rbp+4], 1
    cmp dword ptr [rbp+4], 1042612833
    cmp dword ptr [rbp+4], esi
    cmp dword ptr [rbp+r15*4], edi
    cmp dword ptr [rbp+rax*4], 0
    cmp dword ptr [rbp+rax*4], ebx
    cmp dword ptr [rbp+rbx*4-184], -1
    cmp dword ptr [rbp+rdx*4-4], 0
    cmp dword ptr [rbp+rsi*4], eax
    cmp dword ptr [rbp-16], eax
    cmp dword ptr [rbp-304], 2
    cmp dword ptr [rbp-312], 1
    cmp dword ptr [rbp-5104], 3000
    cmp dword ptr [rbp-96], 0
    cmp dword ptr [rbp], 268435456
    cmp dword ptr [rbp], esi
    cmp dword ptr [rbx+2312], 0
    cmp dword ptr [rbx+48], esi
    cmp dword ptr [rbx+4], 0
    cmp dword ptr [rbx+4], 1042612833
    cmp dword ptr [rbx+r12*4], eax
    cmp dword ptr [rbx+r13*4-4], 0
    cmp dword ptr [rbx+r13*4], eax
    cmp dword ptr [rbx+rax*4-4], ecx
    cmp dword ptr [rbx+rax*4], edx
    cmp dword ptr [rbx+rdx*4], 0
    cmp dword ptr [rbx+rsi*4-4], eax
    cmp dword ptr [rbx-20], -1
    cmp dword ptr [rcx+768], 216
    cmp dword ptr [rcx+r8*4], 0
    cmp dword ptr [rcx+r9*4], ebx
    cmp dword ptr [rcx+r9*4], r8d
    cmp dword ptr [rcx+rax*4+1152], r8d
    cmp dword ptr [rcx+rax*4-4], r8d
    cmp dword ptr [rcx+rax*4], r8d
    cmp dword ptr [rcx+rax*8+4], edx
    cmp dword ptr [rcx+rax*8+4], r10d
    cmp dword ptr [rcx+rax*8], edx
    cmp dword ptr [rcx+rax*8], r9d
    cmp dword ptr [rcx+rdx*4], eax
    cmp dword ptr [rcx-16], eax
    cmp dword ptr [rcx], 100
    cmp dword ptr [rcx], eax
    cmp dword ptr [rcx], r8d
    cmp dword ptr [rdx], edi
    cmp dword ptr [rsi+8], eax
    cmp dword ptr [rsi+r10*4], eax
    cmp dword ptr [rsi+r13*4], r14d
    cmp dword ptr [rsi+rbx*4-4], 0
    cmp dword ptr [rsi-24], 1
    cmp dword ptr [rsp+104], 0
    cmp dword ptr [rsp+112], 1
    cmp dword ptr [rsp+136], ebx
    cmp dword ptr [rsp+220], eax
    cmp dword ptr [rsp+304], r8d
    cmp dword ptr [rsp+344], 16777216
    cmp dword ptr [rsp+408], 1
    cmp dword ptr [rsp+56], ebp
    cmp dword ptr [rsp+64], r14d
    cmp dword ptr [rsp+72], eax
    cmp dword ptr [rsp+80], 268435456
    cmp dword ptr [rsp+912], 0
    cmp dword ptr [rsp+r12*4+32], 0
    cmp dword ptr [rsp+r13*4+32], 0
    cmp dword ptr [rsp+r14*4+624], eax
    cmp dword ptr [rsp+rax*4+208], ecx
    cmp dword ptr [rsp+rax*4+224], 0
    cmp dword ptr [rsp+rax*4+40], 100
    cmp dword ptr [rsp+rax*4+40], ecx
    cmp dword ptr [rsp+rax*4+80], r14d
    cmp dword ptr [rsp+rax*4], ebx
    cmp dword ptr [rsp+rax*4], r9d
    cmp dword ptr [rsp+rcx*4+1296], eax
    cmp dword ptr [rsp+rcx*4+328], 2500
    cmp dword ptr [rsp+rdx*4+752], r8d
    cmp dword ptr [rsp+rsi*4+72], eax
    cmp dword ptr [rsp], ecx
    cmp dword ptr [rsp], r9d
    cmp dword ptr [numbers], 0
    cmp dword ptr [room], edi
    cmp dword ptr [outside+4], 50
    cmp eax, 1
    cmp eax, 2047
    cmp eax, 255
    cmp eax, 30
    cmp eax, dword ptr [r12+12]
    cmp eax, dword ptr [r12]
    cmp eax, dword ptr [r14+12]
    cmp eax, dword ptr [r14-4]
    cmp eax, dword ptr [r8+r10*4]
    cmp eax, dword ptr [r9+2304]
    cmp eax, dword ptr [rbp+12]
    cmp eax, dword ptr [rbp]
    cmp eax, dword ptr [rbx+960]
    cmp eax, dword ptr [rbx]
    cmp eax, dword ptr [rcx-4]
    cmp eax, dword ptr [rsi+12]
    cmp eax, dword ptr [rsp+528]
    cmp eax, dword ptr [numbers]
    cmp eax, dword ptr [room+160]
    cmp eax, eax
    cmp eax, edx
    cmp eax, r12d
    cmp ebp, dword ptr [r13+8]
    cmp ebp, dword ptr [rsi+rax*4]
    cmp ebp, dword ptr [rsi-4]
    cmp ebp, dword ptr [rsp+80]
    cmp ebp, dword ptr [rsp+rax*4+2640]
    cmp ebp, ebx
    cmp ebx, 3221422080
    cmp ebx, 40
    cmp ebx, dword ptr [r12]
    cmp ebx, dword ptr [rbp+32780]
    cmp ebx, dword ptr [rbp-80]
    cmp ebx, dword ptr [rbp]
    cmp ebx, dword ptr [rcx+8]
    cmp ebx, dword ptr [rcx+rax*4+4]
    cmp ebx, r12d
    cmp ecx, 255
    cmp ecx, 402657280
    cmp ecx, dword ptr [r12+r15*4+4]
    cmp ecx, dword ptr [r8+rbx*4]
    cmp ecx, dword ptr [rbx+960]
    cmp ecx, dword ptr [rsp+296]
    cmp edi, dword ptr [room]
    cmp edx, 1
    cmp edx, eax
    cmp esi, dword ptr [r15+8]
    cmp esi, dword ptr [rbx]
    cmp esi, dword ptr [rcx+rbp*4]
    cmp esi, dword ptr [rsp+rbp*4+424]
    cmp qword ptr [r12+rbx*8], rdx
    cmp qword ptr [r12], 0
    cmp qword ptr [r14+8], rax
    cmp qword ptr [r8+rax*8], r10
    cmp qword ptr [r8+rcx*8], rsi
    cmp qword ptr [r8], rdx
    cmp qword ptr [r9+16], 0
    cmp qword ptr [r9+rax*8], 0
    cmp qword ptr [r9], 0
    cmp qword ptr [r9], r8
    cmp qword ptr [rax+r13*8], rcx
    cmp qword ptr [rax+rsi*8], rcx
    cmp qword ptr [rbp+16], 0
    cmp qword ptr [rbp+8], rax
    cmp qword ptr [rbp], 0
    cmp qword ptr [rbx+8], r12
    cmp qword ptr [rbx+8], rax
    cmp qword ptr [rbx+8], rsi
    cmp qword ptr [rbx], 0
    cmp qword ptr [rbx], 1048576
    cmp qword ptr [rbx], r10
    cmp qword ptr [rcx+rax*8], 0
    cmp qword ptr [rcx+rax*8], r8
    cmp qword ptr [rcx], rax
    cmp qword ptr [rsi+16], 0
    cmp qword ptr [rsi], rbx
    cmp qword ptr [rsp+112], r12
    cmp qword ptr [rsp+112], rax
    cmp qword ptr [rsp+136], rax
    cmp qword ptr [rsp+1928], 1
    cmp qword ptr [rsp+256], rdx
    cmp qword ptr [rsp+4056], 2000
    cmp qword ptr [rsp+528], r9
    cmp qword ptr [rsp+632], 0
    cmp qword ptr [rsp+88], 0
    cmp qword ptr [second], rbx
    cmp r10, 1
    cmp r10d, 230
    cmp r10d, 255
    cmp r10d, dword ptr [r8+rax*4]
    cmp r11, 168
    cmp r11, r13
    cmp r11, rax
    cmp r11, rcx
    cmp r12d, 11
    cmp r12d, dword ptr [r13]
    cmp r12d, dword ptr [rsp+rax*4+184]
    cmp r12d, eax
    cmp r13, qword ptr [rbp+rax*8]
    cmp r13, qword ptr [rsp+32]
    cmp r13b, 0
    cmp r13d, dword ptr [r12+8]
    cmp r13d, dword ptr [rax+8]
    cmp r13d, dword ptr [rsi+32780]
    cmp r14, qword ptr [rax]
    cmp r14d, dword ptr [r13+8]
    cmp r14d, dword ptr [r15+8]
    cmp r14d, dword ptr [rbp+32780]
    cmp r14d, dword ptr [rsi]
    cmp r14d, dword ptr [rsp+552]
    cmp r14d, dword ptr [second]
    cmp r15, qword ptr [r12+rax*8]
    cmp r15, qword ptr [r14+rax*8]
    cmp r15, qword ptr [rsp+152]
    cmp r15d, dword ptr [r12+rax*4]
    cmp r15d, dword ptr [rbp-192]
    cmp r15d, dword ptr [rsp+r14*4+112]
    cmp r8, 63
    cmp r8d, dword ptr [r9]
    cmp r8d, dword ptr [rbx+rdx*4]
    cmp r8d, dword ptr [rsp]
    cmp r8d, ebx
    cmp r9d, 1
    cmp r9d, dword ptr [rcx-4]
    cmp r9d, r10d
    cmp rax, qword ptr [r8+16]
    cmp rax, qword ptr [r8+r10*8]
    cmp rax, qword ptr [rbp+r13*8]
    cmp rax, qword ptr [rbp+r9*8]
    cmp rax, qword ptr [rcx+24]
    cmp rax, qword ptr [rsi]
    cmp rax, qword ptr [rsp+120]
    cmp rax, qword ptr [rsp+392]
    cmp rax, qword ptr [room]
    cmp rax, r8
    cmp rax, rbx
    cmp rbp, 100000000
    cmp rbp, qword ptr [rsp+512]
    cmp rbx, qword ptr [r12+rax*8]
    cmp rbx, rax
    cmp rcx, qword ptr [rax+rdx*8]
    cmp rcx, qword ptr [rax]
    cmp rcx, rdx
    cmp rdx, qword ptr [r9+16]
    cmp rdx, r13
    cmp rsi, 42
    cmp rsi, qword ptr [rbx+24]
    cmp rsi, qword ptr [rsp+32]
    cmpeqpd xmm5, xmmword ptr [room]
    cmpeqpd xmm9, xmmword ptr [outside]
    cmpltpd xmm10, xmm14
    cmpltpd xmm2, xmm4
    cmpltpd xmm3, xmmword ptr [numbers]
    cmpltpd xmm4, xmm13
    cmpsd xmm15, xmm10, 1
    cmpsd xmm15, xmm2, 1
    cmpsd xmm15, xmm3, 0
    cmpsd xmm15, xmm9, 2
    cqo
    cvtdq2pd xmm0, xmm0
    cvtdq2pd xmm10, xmm10
    cvtsd2ss xmm0, xmm0
    cvtsd2ss xmm15, xmm0
    cvtsd2ss xmm8, xmm8
    cvtsi2sd xmm0, ebx
    cvtsi2sd xmm1, eax
    cvtsi2sd xmm14, eax
    cvtsi2sd xmm6, r12d
    cvtsi2sd xmm8, edi
    cvtsi2sd xmm9, r13d
    cvtss2sd xmm0, dword ptr [r13+4]
    cvtss2sd xmm0, dword ptr [r8+rax*4]
    cvtss2sd xmm0, dword ptr [rcx+rax*4]
    cvtss2sd xmm0, dword ptr [rdi+4]
    cvtss2sd xmm0, dword ptr [rdi]
    cvtss2sd xmm0, dword ptr [rsp+276]
    cvtss2sd xmm0, dword ptr [text]
    cvtss2sd xmm0, xmm0
    cvtss2sd xmm1, dword ptr [rsp+rax*4+2416]
    cvtss2sd xmm8, xmm8
    cvttsd2si eax, xmm0
    cvttsd2si eax, xmm9
    cvttsd2si ecx, xmm0
    cvttsd2si ecx, xmm9
    cvttsd2si r13d, xmm6
    dec dword ptr [r8+8]
    dec dword ptr [rbp+52]
    dec dword ptr [rbx+2312]
    dec dword ptr [rbx+52]
    dec dword ptr [rsp+280]
    dec dword ptr [rsp+48]
    dec dword ptr [rsp+rax*4+64]
    dec eax
    dec edx
    dec r9d
    dec rcx
    dec word ptr [rsp+336]
    div ebx
    div r11d
    div r8
    div rcx
    divpd xmm12, xmm3
    divpd xmm3, xmm5
    divpd xmm7, xmm10
    divpd xmm8, xmm9
    divsd xmm0, qword ptr [second]
    divsd xmm0, qword ptr [rsp+32]
    divsd xmm0, qword ptr [rsp+672]
    divsd xmm0, xmm12
    divsd xmm10, qword ptr [rsp+720]
    divsd xmm13, xmm7
    divsd xmm14, xmm13
    divsd xmm2, xmm1
    divsd xmm8, qword ptr [room]
    idiv edi
    idiv r12
    idiv r13d
    idiv rsi
    imul eax, dword ptr [r8+rcx*4]
    imul eax, dword ptr [rbp-3504]
    imul eax, dword ptr [rbx+rcx*4]
    imul eax, dword ptr [rcx+4]
    imul eax, dword ptr [rcx+r10*4]
    imul eax, dword ptr [rdx]
    imul eax, dword ptr [rsp+1120]
    imul eax, dword ptr [rsp+112]
    imul eax, dword ptr [text]
    imul eax, eax
    imul eax, eax, 10
    imul eax, ebx
    imul eax, ecx, 13
    imul eax, esi, -1640531527
    imul eax, r10d, 100
    imul eax, r13d, 1
    imul eax, r14d, -1640531527
    imul eax, r8d
    imul ebp, eax
    imul ebx, dword ptr [r10+rcx*4]
    imul ebx, dword ptr [rcx+rdx*4]
    imul ebx, dword ptr [rsp]
    imul ebx, ebp
    imul ecx, dword ptr [rsp+312]
    imul ecx, eax, 1
    imul ecx, ecx, -1640531527
    imul ecx, r10d, -1640531527
    imul ecx, r12d, 1
    imul edi, dword ptr [r10+rbp*4]
    imul edi, dword ptr [rbx+r8*4]
    imul edi, dword ptr [rsp+64]
    imul edi, dword ptr [rsp+rax*4+64]
    imul edi, edi, 31
    imul edx, dword ptr [r14+8]
    imul edx, dword ptr [r9+r15*4]
    imul edx, dword ptr [rax+8]
    imul edx, dword ptr [rax]
    imul edx, dword ptr [rbp+12]
    imul edx, dword ptr [rbx+rcx*4+12]
    imul edx, dword ptr [rsi+r12*4]
    align 16
near_1:
    imul edx, eax, 26
    imul edx, eax, 65537
    imul edx, r8d
    imul esi, dword ptr [rbp]
    imul esi, dword ptr [numbers]
    imul esi, r14d, 0
    imul r10, qword ptr [rsi]
    imul r10, rax, 1
    imul r10, rax, 24
    imul r10d, dword ptr [rdx+r12*4]
    imul r10d, eax, 1233
    imul r10d, r10d, 10000
    imul r12, r12, 10
    imul r12, r12, 100000000
    imul r12d, dword ptr [r14]
    imul r12d, dword ptr [rbp]
    imul r13d, dword ptr [r12]
    imul r13d, dword ptr [r15+rdx*4+4]
    imul r13d, dword ptr [r15+rdx*4]
    imul r13d, dword ptr [rbx]
    imul r13d, r13d, 7
    imul r14d, dword ptr [r13+rax]
    imul r14d, dword ptr [rsp+1192]
    imul r14d, ebp
    imul r15, qword ptr [rsp+72]
    imul r15d, dword ptr [rbp+4]
    imul r15d, dword ptr [rbx+rcx*4+4]
    imul r15d, dword ptr [rbx+rcx*4]
    imul r15d, dword ptr [rsi+r13*4]
    imul r8, qword ptr [rsp+392]
    imul r8, r12
    imul r8, rdi
    imul r8, rdx, 10
    imul r8d, dword ptr [r9+r14*4]
    imul r8d, dword ptr [rbp+r9*4]
    imul r8d, dword ptr [rbx+12]
    imul r8d, dword ptr [rsi+r10*4]
    imul r8d, dword ptr [rsp+8]
    imul r8d, eax
    imul r8d, eax, 100
    imul r8d, ecx, 1
    imul r8d, ecx, 10
    imul r8d, edx, 100000
    imul r8d, r12d
    imul r8d, r8d, 1
    imul r9, qword ptr [rcx+rax*8]
    imul r9, qword ptr [rsp]
    imul r9, rax
    imul r9, rax, 1000000007
    imul r9d, dword ptr [rbp+r13*4]
    imul rax, qword ptr [rsp+336]
    imul rax, r11
    imul rax, r8, 100
    imul rax, rax, 1
    imul rax, rax, 1321528399
    imul rax, rcx, 10
    imul rax, rcx, 10486
    imul rax, rsi
    imul rbp, rbp, 10
    imul rbx, r10, 24
    imul rcx
    imul rdi, rdi, 100000000
    imul rdx, qword ptr [rsp+32]
    imul rdx, qword ptr [rsp+400]
    imul rdx, qword ptr [rsp+rax*8+2304]
    imul rdx, r9
    imul rdx, rax
    imul rdx, rax, 10
    imul rdx, rax, 10000
    imul rdx, rdi
    imul rdx, rdi, 1
    imul rsi, qword ptr [rax]
    inc byte ptr [rcx+rax]
    inc byte ptr [rsp+rax+200]
    inc byte ptr [rsp+rax+32]
    inc dword ptr [r12]
    inc dword ptr [r13+r10*4]
    inc dword ptr [r13+rcx*4]
    inc dword ptr [r14+8]
    inc dword ptr [r15+rdi*4]
    inc dword ptr [r8+r10*4]
    inc dword ptr [r9]
    inc dword ptr [rax+r8*4]
    inc dword ptr [rax]
    inc dword ptr [rbp+32780]
    inc dword ptr [rbp+8]
    inc dword ptr [rbp]
    inc dword ptr [rbx+212]
    inc dword ptr [rbx+8]
    inc dword ptr [rbx+rax*4+24]
    inc dword ptr [rbx+rcx*4]
    inc dword ptr [rbx+rsi*4+98308]
    inc dword ptr [rcx-16]
    inc dword ptr [rsi+r10*4+98308]
    inc dword ptr [rsp+312]
    inc dword ptr [rsp+72]
    inc dword ptr [rsp+rbx*4+32]
    inc dword ptr [rsp+rcx*4]
    inc dword ptr [rsp+rdi*4+160]
    inc dword ptr [numbers]
    inc eax
    inc ebx
    inc qword ptr [rax]
    inc qword ptr [rdx+16]
    inc qword ptr [rsp+112]
    inc qword ptr [rsp+504]
    inc qword ptr [outside]
    inc r12d
    inc r8
    inc rbx
    inc word ptr [rax+4]
    inc word ptr [rcx]
    inc word ptr [rsp+368]
    ja last
    jae outside
    jb near_0
    jbe last
    je outside
    je near_3
    jg last
    jg outside
    jge near_2
    jl last
    jle outside
    jmp near_1
    jmp last
    jmp outside
    jmp near_0
    jmp last
    jmp outside
    jmp near_3
    jmp last
    jmp outside
    jmp near_2
    jmp last
    jmp outside
    jmp near_1
    jmp last
    jne outside
    jne near_0
    jnp last
    jnz outside
    jp near_3
    jz last
    lea eax, [r10+r12]
    lea eax, [r12+r12*2]
    lea eax, [r12+r13]
    lea eax, [r12+rbx*2]
    lea eax, [r12+rdx-1]
    lea eax, [r12-1]
    lea eax, [r13+r12]
    lea eax, [r13+r13*2]
    lea eax, [r13+rax-1]
    lea eax, [r13+rsi+8]
    lea eax, [r14+1]
    lea eax, [r14+r14*2]
    lea eax, [r14-2]
    lea eax, [r15+rbp]
    lea eax, [r8+r8*4]
    lea eax, [r8+rax-1]
    lea eax, [r9+r11]
    lea eax, [r9+r9+1]
    lea eax, [rax+r14-1]
    lea eax, [rax+r9*2]
    lea eax, [rax+rax*2+1]
    lea eax, [rax+rax*2-1]
    lea eax, [rax+rax*2]
    lea eax, [rax+rax-2]
    lea eax, [rax+rbp+1]
    lea eax, [rbp+r9]
    lea eax, [rbp+rbp*4]
    lea eax, [rcx+1]
    lea eax, [rcx+rax*4]
    lea eax, [rcx-880]
    lea eax, [rdi-3]
    lea ebp, [r12-1]
    lea ebp, [r9+r8*2]
    lea ebp, [rbp+rax*2]
    lea ebp, [rbp+rbp*2]
    lea ebp, [rdi+rax-28]
    lea ebx, [r10-1]
    lea ebx, [r8+r12]
    lea ebx, [rax+1000]
    lea ebx, [rbp+r12]
    lea ebx, [rbx+rbx*2]
    lea ecx, [r12+r12*2]
    lea ecx, [r12+rax+1]
    lea ecx, [r13+rbp]
    lea ecx, [r15+1]
    lea ecx, [r15+r15*8+2]
    lea ecx, [r8+3600]
    lea ecx, [r9+r11]
    lea ecx, [r9+rbp]
    lea ecx, [r9+rcx*2]
    lea ecx, [rax+r12]
    lea ecx, [rax+r9*4]
    lea ecx, [rax+rax*2-48]
    lea ecx, [rbp+1]
    lea ecx, [rbp+rbp*8+2]
    lea ecx, [rbp-1]
    lea ecx, [rbx+rax+1]
    lea ecx, [rbx+rbx*8+2]
    lea ecx, [rbx+rdx]
    lea ecx, [rcx+rbp+1]
    lea ecx, [rcx+rcx*2+1]
    lea ecx, [rcx+rcx*4+1]
    lea edi, [r12+1]
    lea edi, [r12+r13]
    lea edi, [r12+rbp-1]
    lea edi, [rax-1075]
    lea edi, [rdx+r12+1]
    lea edi, [rsi-1]
    lea edx, [r12+r14]
    lea edx, [r12+rdx*2]
    lea edx, [r13+r14]
    lea edx, [r13+rax]
    lea edx, [r8+r8*4]
    lea edx, [r8+r8+1]
    lea edx, [r9+rdx*8]
    lea edx, [rax+r8*8]
    lea edx, [rdi+rdx*8]
    lea edx, [rdx+r9+3]
    lea edx, [rdx+rdx*4]
    lea esi, [r12+rcx]
    lea esi, [r9+rcx]
    lea esi, [rbp+r13-1]
    lea esi, [rdi+r8]
    lea esi, [rdi+rbp]
    lea esi, [rdx+1]
    lea r10, [r10+r9*4]
    lea r10, [r9-8]
    lea r10, [r9]
    lea r10, [rsi+rax*8+8]
    lea r10, [rsp+rbx*8+32]
    lea r10, [numbers-16]
    lea r10d, [r10+r10*2]
    lea r10d, [r12+r12+1]
    lea r10d, [r12+rcx]
    lea r10d, [r8+1]
    lea r10d, [r8+rax]
    lea r10d, [rax+rbx*8]
    lea r10d, [rcx+1023]
    lea r11, [rbp-120]
    lea r11, [rbx+4]
    lea r12, [numbers]
    lea r12, [r12+r12*8]
    lea r12, [rax+r15*4]
    lea r12, [rbp+136]
    lea r12, [rbp+8]
    lea r12, [rbp+rax+8]
    lea r12, [rcx+rax*4]
    lea r12, [rdi+r12*8+8]
    lea r12, [rdi-16]
    lea r12, [rsp+r13*4+72]
    lea r12, [rsp+r9*8+40]
    lea r12d, [r10+r10+1]
    lea r12d, [r12+r12*2+1]
    lea r12d, [r12+r12*2]
    lea r12d, [r12+r12*4]
    lea r12d, [r12+rax*2]
    lea r12d, [r13+r13+1]
    lea r12d, [r13+r14]
    lea r12d, [r9+rbp]
    lea r12d, [rax+r11]
    lea r12d, [rbp+rax-28]
    lea r12d, [rbp-1]
    lea r13, [r10+rdi*8+8]
    lea r13, [r12+rdi]
    lea r13, [r13+r13*8]
    lea r13, [r14+24]
    lea r13, [rax+r12]
    lea r13, [rbx+r12*4]
    lea r13, [rcx-473]
    lea r13, [rdi+136]
    lea r13, [rdi]
    lea r13d, [r12-4]
    lea r13d, [r13+r13*2]
    lea r13d, [r8+4095]
    lea r13d, [r9+r12]
    lea r13d, [rax+rbp+1]
    lea r13d, [rax-1075]
    lea r13d, [rbp+3600]
    lea r13d, [rsi+rax+1]
    lea r14, [r10+rbp*8]
    lea r14, [r12-8]
    lea r14, [r14+rax+4]
    lea r14, [r15+128]
    lea r14, [r9-473]
    lea r14, [rax+r13]
    lea r14, [rax+r15*4-8]
    lea r14, [rax+r15]
    lea r14, [rbp+rbx*4]
    lea r14, [rbx+r13*4]
    lea r14, [rbx+r14*8]
    lea r14, [rsi+r12*8]
    lea r14d, [r12+1]
    lea r14d, [r12+rax-1]
    lea r14d, [r12-1000]
    lea r14d, [r14+rax-48]
    lea r14d, [rax+r12]
    lea r14d, [rbp+1]
    lea r14d, [rbp+r13]
    lea r15, [r12+r14]
    lea r15, [r12+rdi*4]
    lea r15, [r13+r12]
    lea r15, [r14+rbx*4]
    lea r15, [r15+rax]
    lea r15, [rax+r13*8+4]
    lea r15, [rax+rsi*8]
    lea r15, [rbp-728]
    lea r15, [rbx+rbp*8]
    lea r15, [rsp+rbx*8+288]
    lea r15d, [r12+r14]
    lea r15d, [r12+rbp]
    lea r15d, [r13+r12]
    lea r15d, [r15+rax*4]
    lea r15d, [r15+rax*8]
    lea r8, [r12+rbx+8]
    lea r8, [r9+r8]
    lea r8, [rbp+rdi*8]
    lea r8, [rbp+rsi]
    lea r8, [rbx+r12+8]
    lea r8, [rbx+rax+8]
    lea r8, [rcx+r8*4+4]
    lea r8, [rdi+rax*4+4]
    lea r8, [rsp+816]
    lea r8, [rsp+rsi*4+384]
    lea r8, [second+24]
    lea r8d, [r15-1]
    lea r8d, [r8+r8*4]
    lea r8d, [r8+r8*8]
    lea r8d, [r8+rbx*2]
    lea r8d, [r9+r11]
    lea r8d, [rax+1]
    lea r8d, [rbx+rbx-3]
    lea r8d, [rbx+rdx]
    lea r8d, [rbx-1]
    lea r9, [r10+rax*8]
    lea r9, [rdx+r9*8+8]
    lea r9, [rsi+rbx]
    lea r9, [rsp+40]
    lea r9, [rsp+rax*8]
    lea r9, [rsp+rsi*4+64]
    lea r9d, [r13+r13*4]
    lea r9d, [rax+r8*8]
    lea r9d, [rbp+rax*4]
    lea r9d, [rbp+rax]
    lea r9d, [rbp-1000]
    lea r9d, [rdx+rdx*2]
    lea r9d, [rdx+rdx*4]
    lea r9d, [rsi+rbp]
    lea rax, [outside]
    lea rax, [r10+rsi*4+4]
    lea rax, [r12+rax]
    lea rax, [r12+rdi*8]
    lea rax, [r12+rsi*4]
    lea rax, [r13+rbp]
    lea rax, [r13+rdi*4]
    lea rax, [r15+224]
    lea rax, [r8+rax*8]
    lea rax, [r9+r10*8]
    lea rax, [r9+r12*8+8]
    lea rax, [r9+rax*4]
    lea rax, [r9+rbx]
    lea rax, [rax+r12]
    lea rax, [rax+r14*4]
    lea rax, [rax+r14]
    lea rax, [rax+rbp*8]
    lea rax, [rax+rbp]
    lea rax, [rax+rbx*8]
    lea rax, [rbp+152]
    lea rax, [rbp+48]
    lea rax, [rbp+r8*4]
    lea rax, [rbp+rax*4+4]
    lea rax, [rbp+rax]
    lea rax, [rbp+rsi*8]
    lea rax, [rbp-104]
    lea rax, [rbp-736]
    lea rax, [rbx+r12*8]
    lea rax, [rbx+rax+2]
    lea rax, [rbx]
    lea rax, [rcx+r10*8+8]
    lea rax, [rdi+152]
    lea rax, [rdi+r10*8]
    lea rax, [rdi+rsi]
    lea rax, [rdx+rbx*8+4]
    lea rax, [rsi+r12*4]
    lea rax, [rsi+rax*4+4]
    lea rax, [rsi+rbp*4]
    lea rax, [rsp+0]
    lea rax, [rsp+360]
    lea rax, [rsp+56]
    lea rax, [rsp+r14*8+192]
    lea rax, [rsp+rbp*8+352]
    lea rax, [rsp+rsi*8+352]
    lea rax, [rsp+rsi+1152]
    lea rax, [rsp]
    lea rax, [second+144]
    lea rax, [text+24]
    lea rbp, [r14+rbp]
    lea rbp, [r9]
    lea rbp, [rbp+r13]
    lea rbp, [rcx+r8*4+4]
    lea rbp, [rsi+r10*8+8]
    lea rbp, [rsp+232]
    lea rbp, [rsp+r13*4+56]
    lea rbp, [rsp+rbx*8+384]
    lea rbx, [r15+136]
    lea rbx, [rbx+r14]
    lea rbx, [rdx+4]
    lea rbx, [room+27840]
    lea rcx, [r12+rax+8]
    lea rcx, [r12+rax]
    lea rcx, [r12+rbp]
    lea rcx, [r13+rax]
    lea rcx, [r14+r12]
    lea rcx, [r14+rax]
    lea rcx, [r15+r8*8]
    lea rcx, [r15-24]
    lea rcx, [r8+r9*4]
    lea rcx, [r9+r8]
    lea rcx, [r9+rbx*4]
    lea rcx, [rax+r12]
    lea rcx, [rax+r13]
    lea rcx, [rax-32]
    lea rcx, [rbp+r12]
    lea rcx, [rbp+r14*4]
    lea rcx, [rbp+r14*8]
    lea rcx, [rbp+r8]
    lea rcx, [rbp+rax+8]
    lea rcx, [rbp+rdi*4]
    lea rcx, [rbp-64]
    lea rcx, [rbp-728]
    lea rcx, [rbx+r12*4]
    lea rcx, [rbx+rax+8]
    lea rcx, [rcx+rcx*2]
    lea rcx, [rdi+r14*4]
    lea rcx, [rdi+rbx*4]
    lea rcx, [rdi+rsi]
    lea rcx, [rsi+r12*8]
    lea rcx, [rsi+r13*8]
    lea rcx, [rsi+r14*8]
    lea rcx, [rsi+rbx*8]
    lea rcx, [rsi]
    lea rcx, [rsp+r13*8+2032]
    lea rcx, [rsp+r15*8+2032]
    lea rcx, [rsp+r9*4+432]
    lea rcx, [rsp+r9+32]
    lea rcx, [rsp+rax*4+80]
    lea rdi, [r12+r14*4]
    lea rdi, [rbp+1]
    lea rdi, [rdx+2048]
    lea rdi, [rsp+56]
    lea rdi, [rsp+r12*4+56]
    lea rdi, [rsp]
    lea rdx, [r12+r13*4-4]
    lea rdx, [r12+r15*4-4]
    lea rdx, [r12+rax*8+8]
    lea rdx, [r12+rbp*4]
    lea rdx, [r12+rdi*4]
    lea rdx, [r12+rsi*8]
    lea rdx, [r13+rax*8+8]
    lea rdx, [r14+1]
    lea rdx, [r14+r13*4-8]
    lea rdx, [r15+r12*4+4]
    lea rdx, [r15+rax*4+4]
    lea rdx, [r15+rbp*4]
    lea rdx, [r8+rdx*8]
    lea rdx, [rax+r13*4]
    lea rdx, [rax+rcx*4+4]
    lea rdx, [rbp+r12*4]
    lea rdx, [rbp+r12*8]
    lea rdx, [rbp+r15*4-4]
    lea rdx, [rbp+rsi*8]
    lea rdx, [rdx+rbx*8+4]
    lea rdx, [rdx+rdx*2+1]
    lea rdx, [rsp+r9*8+48]
    lea rdx, [rsp+rax*4+160]
    lea rdx, [text-8]
    lea rdx, [numbers+24]
    lea rsi, [room]
    lea rsi, [rbp+136]
    lock cmpxchg dword ptr [rcx], r8d
    lock cmpxchg qword ptr [rcx], r10
    lock xadd dword ptr [rcx], eax
    lock xadd qword ptr [rcx], rax
    maxsd xmm1, xmm0
    maxsd xmm15, xmm0
    minsd xmm1, xmm0
    minsd xmm8, xmm1
    mov al, 1
    mov al, 200
    mov al, 69
    mov byte ptr [r10+rbx], dl
    mov byte ptr [r10+rcx], bpl
    mov byte ptr [r11+1], cl
    mov byte ptr [r12+12], 1
    mov byte ptr [r12+r14], 1
    mov byte ptr [r12+r8], dl
    mov byte ptr [r12+r9], 0
    mov byte ptr [r12+rax], bpl
    mov byte ptr [r12+rax], r10b
    mov byte ptr [r12+rbp+1], dl
    mov byte ptr [r12+rbp+2], al
    mov byte ptr [r12+rbp], al
    mov byte ptr [r12+rbp], dl
    mov byte ptr [r12+rcx], 0
    mov byte ptr [r12+rcx], dl
    mov byte ptr [r12], 0
    mov byte ptr [r12], cl
    mov byte ptr [r13+r12], 1
    mov byte ptr [r13+r14], 1
    mov byte ptr [r13+r9], 0
    mov byte ptr [r13+rax], r14b
    mov byte ptr [r13+rbp], 1
    mov byte ptr [r13+rdi], 1
    mov byte ptr [r13+rsi], al
    mov byte ptr [r14+r12], al
    mov byte ptr [r14+r15], 1
    mov byte ptr [r15+12], 1
    mov byte ptr [r15+r13], 0
    mov byte ptr [r15+r13], al
    mov byte ptr [r15], 0
    mov byte ptr [r8+1], al
    mov byte ptr [r8+rax], 1
    mov byte ptr [r8+rcx], al
    mov byte ptr [r8], al
    mov byte ptr [r9+1], 46
    mov byte ptr [r9+r12], 0
    mov byte ptr [r9+r14], r15b
    mov byte ptr [r9+r8+512], cl
    mov byte ptr [r9+r8], 0
    mov byte ptr [r9+r8], al
    mov byte ptr [r9+rbx], 48
    mov byte ptr [r9], cl
    mov byte ptr [rax+1], bpl
    mov byte ptr [rax+1], r8b
    mov byte ptr [rax+2], 48
    mov byte ptr [rax+2], cl
    mov byte ptr [rax+r12], 1
    mov byte ptr [rax+rcx], dil
    mov byte ptr [rax], 1
    mov byte ptr [rax], 200
    mov byte ptr [rax], 255
    mov byte ptr [rax], cl
    mov byte ptr [rax], sil
    mov byte ptr [rbp+12], 1
    mov byte ptr [rbp+1], 46
    mov byte ptr [rbp+r12], 0
    mov byte ptr [rbp+r13+1], dl
    mov byte ptr [rbp+r13+2], al
    mov byte ptr [rbp+r13], dl
    mov byte ptr [rbp+rax+256], 0
    mov byte ptr [rbp+rbx], 46
    mov byte ptr [rbp+rbx], cl
    mov byte ptr [rbp+rcx+512], al
    mov byte ptr [rbp+rdi+1], dl
    mov byte ptr [rbp+rdi+2], al
    mov byte ptr [rbp], 1
    mov byte ptr [rbp], 45
    mov byte ptr [rbp], al
    mov byte ptr [rbp], dl
    mov byte ptr [rbp], r13b
    mov byte ptr [rbx+12], 1
    mov byte ptr [rbx+1], al
    mov byte ptr [rbx+r12], 0
    mov byte ptr [rbx+r9], al
    mov byte ptr [rbx+rax], 0
    mov byte ptr [rbx+rbp], 0
    mov byte ptr [rcx+r8], 1
    mov byte ptr [rcx+rbx], 1
    mov byte ptr [rcx+rdx], r8b
    mov byte ptr [rdi+r10], 0
    mov byte ptr [rdi+r13], 1
    mov byte ptr [rdi+rax+256], 1
    mov byte ptr [rdi+rbp+1], dl
    mov byte ptr [rdi+rbp+2], al
    mov byte ptr [rdi+rbp], dl
    mov byte ptr [rdi+rsi+1], dl
    mov byte ptr [rdi+rsi+2], al
    mov byte ptr [rdi+rsi], dl
    mov byte ptr [rdi], 45
    mov byte ptr [rdx+r8], r9b
    mov byte ptr [rdx], al
    mov byte ptr [rsi+rbp], al
    mov byte ptr [rsi+rdx], al
    mov byte ptr [rsi], r9b
    mov byte ptr [rsp+105], 200
    mov byte ptr [rsp+129], 200
    mov byte ptr [rsp+32], al
    mov byte ptr [rsp+32], cl
    mov byte ptr [rsp+353], 255
    mov byte ptr [rsp+4064], 3
    mov byte ptr [rsp+48], 255
    mov byte ptr [rsp+59999], dl
    mov byte ptr [rsp+64], 3
    mov byte ptr [rsp+68263], al
    mov byte ptr [rsp+8264], 1
    mov byte ptr [rsp+r8+32], cl
    mov byte ptr [rsp+r9+88], al
    mov byte ptr [rsp+rax+128], 200
    mov byte ptr [rsp+rax+136], 0
    mov byte ptr [rsp+rax+136], 1
    mov byte ptr [rsp+rax+80], r8b
    mov byte ptr [rsp+rax], 1
    mov byte ptr [rsp+rbx+120], dil
    mov byte ptr [rsp+rbx+128], al
    mov byte ptr [rsp+rbx+128], cl
    mov byte ptr [rsp+rbx+128], sil
    mov byte ptr [rsp+rbx+64], cl
    mov byte ptr [rsp+rcx+120], 1
    mov byte ptr [rsp+rcx+88], 0
    mov byte ptr [rsp+rdi+40], al
    mov byte ptr [rsp+rdx], al
    mov byte ptr [rsp], 1
    mov byte ptr [room], 0
    mov byte ptr [outside], 1
    mov byte ptr [second+2], 0
    mov cl, 1
    mov cl, 255
    mov cl, 48
    mov dil, 48
    mov dword ptr [r10+r9*4], edx
    mov dword ptr [r10+r9*8+4], edx
    mov dword ptr [r10+r9*8], ebx
    mov dword ptr [r10+rax*8], edx
    mov dword ptr [r11], ecx
    mov dword ptr [r12+r13*4], eax
    mov dword ptr [r12+r15*4], ebx
    mov dword ptr [r12+r8*4], r9d
    mov dword ptr [r12+rax*4], ecx
    mov dword ptr [r12+rbp*4], ecx
    mov dword ptr [r12+rbp*4], r8d
    mov dword ptr [r12+rcx*4], eax
    mov dword ptr [r12+rdi+4], r8d
    mov dword ptr [r12+rdi+8], edx
    mov dword ptr [r12+rdi], r9d
    mov dword ptr [r12+rdx*4], r8d
    mov dword ptr [r12+rdx*8+4], r10d
    mov dword ptr [r12+rdx*8], r10d
    mov dword ptr [r12-16], eax
    mov dword ptr [r12-16], ecx
    mov dword ptr [r13+12], eax
    mov dword ptr [r13+r12*4], r14d
    mov dword ptr [r13+r12+4], r8d
    mov dword ptr [r13+r12+8], eax
    mov dword ptr [r13+r12], r9d
    mov dword ptr [r13+rax], 1
    mov dword ptr [r13+rbp*4], edi
    mov dword ptr [r13-16], esi
    mov dword ptr [r13], 0
    mov dword ptr [r13], eax
    mov dword ptr [r13], ecx
    mov dword ptr [r14+12], eax
    mov dword ptr [r14+12], r12d
    mov dword ptr [r14+4], ecx
    mov dword ptr [r14+r12*4], esi
    mov dword ptr [r14+r13*4], ebp
    mov dword ptr [r14+r15*4], eax
    mov dword ptr [r14+rax], r13d
    mov dword ptr [r14+rbp*4], eax
    mov dword ptr [r14+rbp*4], r8d
    mov dword ptr [r14+rdi*4], r8d
    mov dword ptr [r14-16], eax
    mov dword ptr [r14], r15d
    mov dword ptr [r15+16], 1
    mov dword ptr [r15-20], r13d
    mov dword ptr [r15], 10
    mov dword ptr [r8+160], eax
    mov dword ptr [r8+164], 1
    mov dword ptr [r8+4], 2
    mov dword ptr [r8+r14*4], r15d
    mov dword ptr [r8+rax*4], 0
    mov dword ptr [r8+rax*4], edi
    mov dword ptr [r8+rax*8+4], edx
    mov dword ptr [r8+rax*8+4], r13d
    mov dword ptr [r8+rax*8], r9d
    mov dword ptr [r8+rcx*4-4], eax
    mov dword ptr [r8+rcx*4], eax
    mov dword ptr [r8+rdx*8], eax
    mov dword ptr [r8-20], edx
    mov dword ptr [r8], 1
    mov dword ptr [r8], eax
    mov dword ptr [r9+2304], 4
    mov dword ptr [r9+rax*4+1152], r8d
    mov dword ptr [r9+rax*4+4], ecx
    mov dword ptr [r9+rax*4], 1073741824
    mov dword ptr [rax+4], ecx
    mov dword ptr [rax+4], r8d
    mov dword ptr [rax+r12*4], 0
    mov dword ptr [rax+r12*4], ecx
    mov dword ptr [rax+r13*4], 0
    mov dword ptr [rax+r14*4], 0
    mov dword ptr [rax+rbp*4], ecx
    mov dword ptr [rax+rbp*4], r12d
    mov dword ptr [rax+rcx*4+128], -1
    mov dword ptr [rax+rdi*4], r12d
    mov dword ptr [rax], edx
    mov dword ptr [rax], r13d
    mov dword ptr [rbp+12], r12d
    mov dword ptr [rbp+4], -1
    mov dword ptr [rbp+4], -1613725636
    mov dword ptr [rbp+65536], 0
    mov dword ptr [rbp+8], 1
    mov dword ptr [rbp+8], ecx
    mov dword ptr [rbp+r12*4], eax
    mov dword ptr [rbp+r13*4], eax
    mov dword ptr [rbp+r15*4-184], -1
    mov dword ptr [rbp+r15*4], eax
    mov dword ptr [rbp+r15*4], ebx
    mov dword ptr [rbp+r8*4], r14d
    mov dword ptr [rbp+rax*4-184], 0
    mov dword ptr [rbp+rax*4], 0
    mov dword ptr [rbp+rax*4], ecx
    mov dword ptr [rbp+rax*4], r14d
    mov dword ptr [rbp+rbx*4-184], eax
    mov dword ptr [rbp+rcx*4+16396], edx
    mov dword ptr [rbp+rcx*4], eax
    mov dword ptr [rbp+rdi*4-120], edx
    mov dword ptr [rbp+rsi*4+4], ecx
    mov dword ptr [rbp+rsi+4], r9d
    mov dword ptr [rbp+rsi], r10d
    mov dword ptr [rbp-12], 0
    mov dword ptr [rbp-16], eax
    mov dword ptr [rbp-20], r12d
    mov dword ptr [rbp-432], eax
    mov dword ptr [rbp-752], 0
    mov dword ptr [rbp], -402653184
    mov dword ptr [rbp], 1
    mov dword ptr [rbp], r14d
    mov dword ptr [rbx+200], edx
    mov dword ptr [rbx+204], 0
    mov dword ptr [rbx+228], 1
    mov dword ptr [rbx+4], -1
    mov dword ptr [rbx+8], 128512
    mov dword ptr [rbx+r10*8+4], r8d
    mov dword ptr [rbx+r10*8], esi
    mov dword ptr [rbx+r12*4], eax
    mov dword ptr [rbx+rax+4], ecx
    mov dword ptr [rbx+rax], ecx
    mov dword ptr [rbx+rcx*8+4], edx
    mov dword ptr [rbx+rcx*8], edx
    mov dword ptr [rbx+rdx*4+4], ecx
    mov dword ptr [rbx+rdx*4], eax
    mov dword ptr [rbx-16], 1
    mov dword ptr [rbx-24], edx
    mov dword ptr [rbx], 1
    mov dword ptr [rbx], 246
    mov dword ptr [rbx], eax
    mov dword ptr [rcx+4096], eax
    mov dword ptr [rcx+r12*4], 1073741824
    mov dword ptr [rcx+r9*4], eax
    mov dword ptr [rcx+rax*4], 1073741824
    mov dword ptr [rcx+rax*4], edi
    mov dword ptr [rcx+rax*8+4], 1
    mov dword ptr [rcx+rax*8+4], 7
    mov dword ptr [rcx+rax*8+4], r12d
    mov dword ptr [rcx+rbp*4], eax
    mov dword ptr [rcx+rdx*4+128], eax
    mov dword ptr [rcx+rdx*4+2048], ebx
    mov dword ptr [rcx+rdx*4+2048], r9d
    mov dword ptr [rcx-12], r15d
    mov dword ptr [rcx-24], eax
    mov dword ptr [rdi+rax*4+4], r12d
    mov dword ptr [rdi+rax], 5
    mov dword ptr [rdi+rax], r15d
    mov dword ptr [rdi+rbx*4], 0
    mov dword ptr [rdx+4096], r9d
    mov dword ptr [rdx+4], 1
    mov dword ptr [rdx+r8*4], r9d
    mov dword ptr [rdx+rax*4], 1
    mov dword ptr [rdx+rax*8], r12d
    mov dword ptr [rdx], 3
    mov dword ptr [rsi+8], eax
    mov dword ptr [rsi+r12*4], r13d
    mov dword ptr [rsi+r13*4+114692], ebx
    mov dword ptr [rsi+r15*4], edx
    mov dword ptr [rsi+rbx*4+98308], 1
    mov dword ptr [rsi-12], 0
    mov dword ptr [rsp+300], 255
    mov dword ptr [rsp+32], 1
    mov dword ptr [rsp+32], eax
    mov dword ptr [rsp+32], ebp
    mov dword ptr [rsp+344], 65536
    mov dword ptr [rsp+40], 0
    mov dword ptr [rsp+40], 128
    mov dword ptr [rsp+48], 255
    mov dword ptr [rsp+48], r14d
    mov dword ptr [rsp+596], 1
    mov dword ptr [rsp+680], ebp
    mov dword ptr [rsp+680], r10d
    mov dword ptr [rsp+872], 4
    mov dword ptr [rsp+960], eax
    mov dword ptr [rsp+r10*4+72], esi
    mov dword ptr [rsp+r10*8+200], eax
    mov dword ptr [rsp+r10*8+72], eax
    mov dword ptr [rsp+r12*4+144], eax
    mov dword ptr [rsp+r12*4+32], eax
    mov dword ptr [rsp+r13*4+248], eax
    mov dword ptr [rsp+r13*4+72], eax
    mov dword ptr [rsp+r14*4+96], eax
    mov dword ptr [rsp+r15*4+32], r14d
    mov dword ptr [rsp+r8*4+384], edx
    mov dword ptr [rsp+r9*4+176], eax
    mov dword ptr [rsp+rax*4+16], 0
    mov dword ptr [rsp+rax*4], 0
    mov dword ptr [rsp+rbp*4+32], r12d
    mov dword ptr [rsp+rcx*4+1904], eax
    mov dword ptr [rsp+rcx*4+40], eax
    mov dword ptr [rsp+rcx*4+40], edx
    mov dword ptr [rsp+rcx*4+56], r10d
    mov dword ptr [rsp+rcx*4+752], edx
    mov dword ptr [rsp+rdi*8+72], eax
    mov dword ptr [rsp+rdx*4+240], -1
    mov dword ptr [rsp+rdx*8+136], eax
    mov dword ptr [rsp+rsi*4+240], r8d
    mov dword ptr [rsp], 0
    mov dword ptr [rsp], 1
    mov dword ptr [rsp], eax
    mov dword ptr [rsp], edx
    mov dword ptr [rsp], r9d
    mov dword ptr [outside+44], 12345
    mov dword ptr [second+4], 1
    mov dword ptr [text+8], -1
    mov dword ptr [numbers], 1
    mov dword ptr [room], eax
    mov dword ptr [outside], r8d
    mov dword ptr [second+4], eax
    mov dword ptr [text], ecx
    mov dword ptr [numbers], 4321
    mov dword ptr [room], 7
    mov eax, -11
    mov eax, 1
    mov eax, 1918985735
    mov eax, 255
    mov eax, 3000000000
    mov eax, dword ptr [r12+r13*4]
    mov eax, dword ptr [r12+rax+12]
    mov eax, dword ptr [r12+rax]
    mov eax, dword ptr [r12-16]
    mov eax, dword ptr [r13+r10+8]
    mov eax, dword ptr [r13+r14*4+24]
    mov eax, dword ptr [r13+rax]
    mov eax, dword ptr [r13-4]
    mov eax, dword ptr [r14+rax+12]
    mov eax, dword ptr [r14]
    mov eax, dword ptr [r15-4]
    mov eax, dword ptr [r8+8]
    mov eax, dword ptr [r8+rcx]
    mov eax, dword ptr [r9+160]
    mov eax, dword ptr [r9+r10*4]
    mov eax, dword ptr [r9+r8]
    mov eax, dword ptr [r9+rbp*4]
    mov eax, dword ptr [r9+rcx*4-4]
    mov eax, dword ptr [r9+rcx*4]
    mov eax, dword ptr [rax+r13*8+4]
    mov eax, dword ptr [rax+r13+8]
    mov eax, dword ptr [rax+r15*4]
    mov eax, dword ptr [rax+r15+8]
    mov eax, dword ptr [rax+rbp]
    mov eax, dword ptr [rax+rcx*8]
    mov eax, dword ptr [rbp+24]
    mov eax, dword ptr [rbp+32780]
    mov eax, dword ptr [rbp+r13*4-184]
    mov eax, dword ptr [rbp+r13*4]
    mov eax, dword ptr [rbp+rax*4]
    mov eax, dword ptr [rbp+rax+12]
    mov eax, dword ptr [rbp+rdx*4-4]
    mov eax, dword ptr [rbp+rsi*4+4]
    mov eax, dword ptr [rbp-752]
    mov eax, dword ptr [rbp]
    mov eax, dword ptr [rbx+r12*4]
    mov eax, dword ptr [rbx+r13*4-4]
    mov eax, dword ptr [rbx+r13*4]
    mov eax, dword ptr [rbx+rax+12]
    mov eax, dword ptr [rbx+rdx*4+4]
    mov eax, dword ptr [rbx-24]
    mov eax, dword ptr [rcx+4096]
    mov eax, dword ptr [rcx+8]
    mov eax, dword ptr [rcx+rax*4]
    mov eax, dword ptr [rcx+rax*8+4]
    mov eax, dword ptr [rcx+rax]
    mov eax, dword ptr [rcx]
    mov eax, dword ptr [rdi+rax*4+128]
    mov eax, dword ptr [rdx+r14*8]
    mov eax, dword ptr [rdx+rbp*8]
    mov eax, dword ptr [rsi+r14*4+98308]
    mov eax, dword ptr [rsi+rbx*4-4]
    mov eax, dword ptr [rsp+40]
    mov eax, dword ptr [rsp+704]
    mov eax, dword ptr [rsp+r12*4+264]
    mov eax, dword ptr [rsp+r12*4+88]
    mov eax, dword ptr [rsp+r14*4+96]
    mov eax, dword ptr [rsp+r9*4+2816]
    mov eax, dword ptr [rsp+rax*4+264]
    mov eax, dword ptr [rsp+rax*8+200]
    mov eax, dword ptr [rsp+rax*8+72]
    align 16
near_2:
    mov eax, dword ptr [rsp+rbp*4+264]
    mov eax, dword ptr [rsp+rdi*4+96]
    mov eax, dword ptr [rsp+rsi*4]
    mov eax, dword ptr [rsp]
    mov eax, dword ptr [outside+60]
    mov eax, dword ptr [second]
    mov eax, dword ptr [text+156]
    mov eax, eax
    mov eax, ecx
    mov eax, r12d
    mov ebp, dword ptr [rbp+r14+12]
    mov ebp, dword ptr [rdx+r10*4+4]
    mov ebp, dword ptr [rsp+160]
    mov ebx, 3000000000
    mov ebx, dword ptr [r15-20]
    mov ebx, dword ptr [rcx+rax*4+2048]
    mov ebx, dword ptr [rsp+r12*4+104]
    mov ebx, dword ptr [numbers+64]
    mov ecx, -12
    mov ecx, 1
    mov ecx, dword ptr [r12+r15*4]
    mov ecx, dword ptr [r12+rax+4]
    mov ecx, dword ptr [r12+rax]
    mov ecx, dword ptr [r13-16]
    mov ecx, dword ptr [r14+rax+4]
    mov ecx, dword ptr [r15+rax*4-4]
    mov ecx, dword ptr [r15+rbp*4]
    mov ecx, dword ptr [r8+4]
    mov ecx, dword ptr [r8]
    mov ecx, dword ptr [rax+r13*8]
    mov ecx, dword ptr [rax+r14*8+4]
    mov ecx, dword ptr [rax+r14*8]
    mov ecx, dword ptr [rax+rcx+8]
    mov ecx, dword ptr [rax+rdi*4-4]
    mov ecx, dword ptr [rax-24]
    mov ecx, dword ptr [rbp+r13*4]
    mov ecx, dword ptr [rbp+rax*4+16396]
    mov ecx, dword ptr [rbp+rax*4-4]
    mov ecx, dword ptr [rbp+rax+4]
    mov ecx, dword ptr [rbp+rax]
    mov ecx, dword ptr [rbp+rdi*4+4]
    mov ecx, dword ptr [rbp+rdi*8]
    mov ecx, dword ptr [rbp]
    mov ecx, dword ptr [rbx+4]
    mov ecx, dword ptr [rbx+rax*4+4]
    mov ecx, dword ptr [rdi+rbp*4-4]
    mov ecx, dword ptr [rsp+36]
    mov ecx, dword ptr [rsp+r14*4+3056]
    mov ecx, dword ptr [rsp+rax*8+136]
    mov ecx, dword ptr [rsp+rbp*4+240]
    mov ecx, dword ptr [rsp+rbp*4+32]
    mov ecx, dword ptr [rsp+rdi*4+96]
    mov ecx, dword ptr [rsp]
    mov ecx, dword ptr [room]
    mov ecx, eax
    mov edi, dword ptr [r12+rax*4]
    mov edi, dword ptr [r8+r10*4+4]
    mov edi, dword ptr [rbp+8]
    mov edi, dword ptr [rsi+r10*4+81924]
    mov edx, 255
    mov edx, 852070
    mov edx, dword ptr [r10+2304]
    mov edx, dword ptr [r10+rcx*8]
    mov edx, dword ptr [r12+r10+8]
    mov edx, dword ptr [r12+rbp*4]
    mov edx, dword ptr [r8+r9*4]
    mov edx, dword ptr [r8+rax]
    mov edx, dword ptr [r8+rbx*4]
    mov edx, dword ptr [r9+rax*4+4]
    mov edx, dword ptr [r9+rcx*8+4]
    mov edx, dword ptr [rax+r12*4]
    mov edx, dword ptr [rax+r12]
    mov edx, dword ptr [rax+r13*4]
    mov edx, dword ptr [rax+r13]
    mov edx, dword ptr [rax+r14*4]
    mov edx, dword ptr [rax+r14]
    mov edx, dword ptr [rax+rsi]
    mov edx, dword ptr [rax]
    mov edx, dword ptr [rbp+32780]
    mov edx, dword ptr [rbp+r8*4]
    mov edx, dword ptr [rbp+rbx*4]
    mov edx, dword ptr [rbp+rdi*8+4]
    mov edx, dword ptr [rbx+rax*8+4]
    mov edx, dword ptr [rbx+rax*8]
    mov edx, dword ptr [rcx+rax*4]
    mov edx, dword ptr [rsi+rbp*4+16396]
    mov edx, dword ptr [rsp+r12*4+752]
    mov edx, dword ptr [rsp+r13*8+64]
    mov edx, dword ptr [rsp+r14*4+112]
    mov edx, dword ptr [rsp+rdi*4+728]
    mov edx, r12d
    mov esi, dword ptr [rcx+4096]
    mov esi, dword ptr [numbers+156]
    mov esi, edx
    mov qword ptr [r10+8], 0
    mov qword ptr [r11+8], rcx
    mov qword ptr [r11], rcx
    mov qword ptr [r12+r8*8], r9
    mov qword ptr [r12+rax*8], r10
    mov qword ptr [r12+rbp*8], rbx
    mov qword ptr [r12+rcx*8], rdx
    mov qword ptr [r12+rsi*8], rax
    mov qword ptr [r12], 8195
    mov qword ptr [r12], r13
    mov qword ptr [r12], rax
    mov qword ptr [r13+r12*8], rbp
    mov qword ptr [r13+rax], r11
    mov qword ptr [r13+rbp*8], r14
    mov qword ptr [r13+rcx*8], rdx
    mov qword ptr [r13+rdx*8], r10
    mov qword ptr [r13], 0
    mov qword ptr [r13], 1
    mov qword ptr [r13], 8236
    mov qword ptr [r14+r15*8], rax
    mov qword ptr [r14+rax], 0
    mov qword ptr [r14+rax], r11
    mov qword ptr [r14+rdi*8], r8
    mov qword ptr [r14-12], 0
    mov qword ptr [r14], r15
    mov qword ptr [r15+8], r14
    mov qword ptr [r15+8], rax
    mov qword ptr [r15+r14*8], r13
    mov qword ptr [r8+160], rax
    mov qword ptr [r8+rcx*8], rax
    mov qword ptr [r8+rcx*8], rdx
    mov qword ptr [r8], rax
    mov qword ptr [r9+2308], 1
    mov qword ptr [r9+768], 0
    mov qword ptr [r9+r8*8], 0
    mov qword ptr [r9+rax*8], 0
    mov qword ptr [r9], 2
    mov qword ptr [r9], 8195
    mov qword ptr [rax+136], rdx
    mov qword ptr [rax+8], 1
    mov qword ptr [rax+8], r8
    mov qword ptr [rax+8], rcx
    mov qword ptr [rax+r12*8], 0
    mov qword ptr [rax+r15*8], 0
    mov qword ptr [rax+rbp*8], 0
    mov qword ptr [rax+rcx*8+24], r8
    mov qword ptr [rax+rcx*8+24], rdx
    mov qword ptr [rax+rdx*8], rcx
    mov qword ptr [rax], 0
    mov qword ptr [rax], rdx
    mov qword ptr [rbp+24], rdx
    mov qword ptr [rbp+8], 0
    mov qword ptr [rbp+8], 25091
    mov qword ptr [rbp+8], r8
    mov qword ptr [rbp+8], rax
    mov qword ptr [rbp+rbx*8], rax
    mov qword ptr [rbp+rdx], rdi
    mov qword ptr [rbp-144], 0
    mov qword ptr [rbp-64], r11
    mov qword ptr [rbp-696], r11
    mov qword ptr [rbp-704], rax
    mov qword ptr [rbp-72], 0
    mov qword ptr [rbp-72], rax
    mov qword ptr [rbp], r13
    mov qword ptr [rbp], rax
    mov qword ptr [rbp], rbx
    mov qword ptr [rbx+208], 3
    mov qword ptr [rbx+40], 30723
    mov qword ptr [rbx+8], rax
    mov qword ptr [rbx+r10*8], rdx
    mov qword ptr [rbx+r8*8+24], r9
    mov qword ptr [rbx+r8], rax
    mov qword ptr [rbx+rbp], rax
    mov qword ptr [rbx+rcx*8+24], rax
    mov qword ptr [rbx+rdx], 58
    mov qword ptr [rbx+rdx], 8236
    mov qword ptr [rbx+rsi], rax
    mov qword ptr [rbx-12], 0
    mov qword ptr [rbx], 1
    mov qword ptr [rbx], rax
    mov qword ptr [rcx+r9], r10
    mov qword ptr [rcx+rax*8], 256
    mov qword ptr [rcx], 2003136007
    mov qword ptr [rcx], r8
    mov qword ptr [rdx+128], rax
    mov qword ptr [rdx+136], r10
    mov qword ptr [rdx+8], 0
    mov qword ptr [rdx+r9*8], r10
    mov qword ptr [rsi+r12*8], r15
    mov qword ptr [rsi+rax*8], r10
    mov qword ptr [rsi+rbx*8], 0
    mov qword ptr [rsi+rbx*8], rax
    mov qword ptr [rsi+rdx], r8
    mov qword ptr [rsi+rdx], rbx
    mov qword ptr [rsp+1008], 1
    mov qword ptr [rsp+256], rax
    mov qword ptr [rsp+32], 1
    mov qword ptr [rsp+32], 255
    mov qword ptr [rsp+32], 6906885
    mov qword ptr [rsp+32], r12
    mov qword ptr [rsp+32], rax
    mov qword ptr [rsp+40], rbx
    mov qword ptr [rsp+48], 0
    mov qword ptr [rsp+840], 7955205
    mov qword ptr [rsp+896], r11
    mov qword ptr [rsp+896], rcx
    mov qword ptr [rsp+912], 0
    mov qword ptr [rsp+rax*8+136], 80
    mov qword ptr [rsp+rax*8+224], r11
    mov qword ptr [rsp+rax*8+56], r11
    mov qword ptr [rsp+rax*8+72], 300
    mov qword ptr [rsp+rax*8+72], 50
    mov qword ptr [rsp+rax*8], 0
    mov qword ptr [rsp+rcx*8+1200], rdx
    mov qword ptr [rsp], 0
    mov qword ptr [rsp], 1
    mov qword ptr [rsp], rcx
    mov qword ptr [text+16], rcx
    mov qword ptr [numbers+24], rax
    mov qword ptr [room+8], 0
    mov qword ptr [outside], rcx
    mov qword ptr [second], 0
    mov qword ptr [text], rax
    mov qword ptr [numbers], 6907909
    mov qword ptr [room+8], r11
    mov qword ptr [outside], r12
    mov r10, -2147483648
    mov r10, qword ptr [r8]
    mov r10, qword ptr [r9+8]
    mov r10d, dword ptr [r10+8]
    mov r10d, dword ptr [r15+r9*4]
    mov r10d, dword ptr [r9+rax*4]
    mov r10d, dword ptr [rbp+r12]
    mov r10d, dword ptr [rbx+r8*8+4]
    mov r10d, dword ptr [rbx+r8*8]
    mov r10d, dword ptr [rcx+2048]
    mov r10d, dword ptr [rsi+r13*4+114692]
    mov r11, 2454267027
    mov r11, qword ptr [rbp-184]
    mov r11, qword ptr [rbx]
    mov r11d, dword ptr [r13+rax]
    mov r12, qword ptr [r12+rax]
    mov r12, qword ptr [rax+rdi+8]
    mov r12, qword ptr [numbers+24]
    mov r12d, dword ptr [r13+r14*4+24]
    mov r12d, dword ptr [r14+r12+4]
    mov r12d, dword ptr [r14+r12]
    mov r12d, dword ptr [rax+rbp*4]
    mov r12d, dword ptr [rax+rsi*8]
    mov r12d, dword ptr [rbp+r8*4]
    mov r12d, dword ptr [rcx+rax]
    mov r12d, dword ptr [rsp+128]
    mov r12d, r9d
    mov r13, qword ptr [r12+r13*8]
    mov r13, qword ptr [r13+rax]
    mov r13, qword ptr [rax+r12+8]
    mov r13d, -1074
    mov r13d, 1
    mov r13d, dword ptr [r14+r13+4]
    mov r13d, dword ptr [r14+r13]
    mov r13d, dword ptr [rax+r12*4]
    mov r13d, dword ptr [rbp+24]
    mov r13d, dword ptr [rdi+rsi*8+4]
    mov r13d, dword ptr [rsp+r12*4+624]
    mov r14, qword ptr [r14+rax]
    mov r14, qword ptr [rax+r15*8]
    mov r14, qword ptr [rsp+r12*8+760]
    mov r14, qword ptr [rsp+rax*8+480]
    mov r14d, dword ptr [r13+rdi*4]
    mov r14d, dword ptr [r14+rax]
    mov r14d, dword ptr [r8-16]
    mov r14d, dword ptr [rax+r13*8]
    mov r14d, dword ptr [rdx+rbp*8+4]
    mov r14d, dword ptr [rsp+48]
    mov r15, qword ptr [r12+rax*8]
    mov r15, qword ptr [r13+rbp*8]
    mov r15, qword ptr [r14+r15*8]
    mov r15, qword ptr [rax+r13*8]
    mov r15, qword ptr [rax+r14+8]
    mov r15, qword ptr [rbx+rax]
    mov r15, qword ptr [rsi+r12*8]
    mov r15, qword ptr [rsp+r14*8+760]
    mov r15d, dword ptr [r12+r14*4]
    mov r15d, dword ptr [r14+r12*4]
    mov r15d, dword ptr [r14+r13*4]
    mov r15d, dword ptr [r9+r15]
    mov r15d, dword ptr [rax]
    mov r15d, dword ptr [rbp+r13*4]
    mov r15d, dword ptr [rbp+r14+4]
    mov r15d, dword ptr [rbp+r14]
    mov r15d, dword ptr [rsp+r14*4+176]
    mov r8, -1
    mov r8, 545460846719
    mov r8, qword ptr [r12]
    mov r8, qword ptr [r13+8]
    mov r8, qword ptr [rax+rdx*8]
    mov r8, qword ptr [rbp+rbx*8]
    mov r8, qword ptr [rdi+40]
    mov r8, qword ptr [rdx+248]
    mov r8, qword ptr [rsi+r8*8+24]
    mov r8, qword ptr [rsp+144]
    mov r8, qword ptr [rsp+80]
    mov r8, qword ptr [text]
    mov r8, r9
    mov r8, rax
    mov r8, rdi
    mov r8d, 4000000000
    mov r8d, dword ptr [r10+rax*4+4]
    mov r8d, dword ptr [r12+r10+4]
    mov r8d, dword ptr [r12+rax*4]
    mov r8d, dword ptr [r12-16]
    mov r8d, dword ptr [r14]
    mov r8d, dword ptr [r8+rbx*8+4]
    mov r8d, dword ptr [r8+rcx+8]
    mov r8d, dword ptr [r9+r8+4]
    mov r8d, dword ptr [rax+r12+8]
    mov r8d, dword ptr [rax+r13+8]
    mov r8d, dword ptr [rbp+600]
    mov r8d, dword ptr [rbp+r14*4+16396]
    mov r8d, dword ptr [rbp+rax*4+81924]
    mov r8d, dword ptr [rbp-20]
    mov r8d, dword ptr [rbx+4]
    mov r8d, dword ptr [rbx+r9*4]
    mov r8d, dword ptr [rcx+r15+8]
    mov r8d, dword ptr [rcx+rdi+8]
    mov r8d, dword ptr [rdi-20]
    mov r8d, dword ptr [rsi+rbx*4-4]
    mov r8d, dword ptr [rsi+rcx*4+4]
    mov r8d, dword ptr [rsp+r13*8+68]
    mov r8d, dword ptr [rsp+r14*4+96]
    mov r8d, dword ptr [rsp+rax*4+32]
    mov r8d, dword ptr [rsp+rbp*4+240]
    mov r8d, dword ptr [text]
    mov r8d, dword ptr [numbers+112]
    mov r8d, eax
    mov r8d, ebp
    mov r9, qword ptr [r8+rcx*8]
    mov r9, qword ptr [rbp]
    mov r9, qword ptr [rbx+rcx*8+24]
    mov r9d, 7
    mov r9d, dword ptr [r12+r10]
    mov r9d, dword ptr [rbp+r12+4]
    mov r9d, dword ptr [rbp+r13*4+16396]
    mov r9d, dword ptr [rbp]
    mov r9d, dword ptr [rcx+r9*4+2048]
    mov r9d, dword ptr [rcx+rax*4+2048]
    mov r9d, dword ptr [rcx+rdx*4]
    mov r9d, dword ptr [rsp+rbp*4+32]
    mov r9d, dword ptr [rsp+rdx*4+192]
    mov r9d, dword ptr [rsp]
    mov r9d, dword ptr [outside+152]
    mov rax, 4636737291354636288
    mov rax, qword ptr [r11+rax*8]
    mov rax, qword ptr [r12+rax*8]
    mov rax, qword ptr [r12+rax]
    mov rax, qword ptr [r12]
    mov rax, qword ptr [r13+r9*8]
    mov rax, qword ptr [r13]
    mov rax, qword ptr [r14+rax]
    mov rax, qword ptr [r8+8]
    mov rax, qword ptr [r9]
    mov rax, qword ptr [rax+r12*8]
    mov rax, qword ptr [rax+r12]
    mov rax, qword ptr [rax+r13]
    mov rax, qword ptr [rax+r15+8]
    mov rax, qword ptr [rax+r15]
    mov rax, qword ptr [rbp+16]
    mov rax, qword ptr [rbp+rax*8]
    mov rax, qword ptr [rbp+rax]
    mov rax, qword ptr [rbp-144]
    mov rax, qword ptr [rbp-72]
    mov rax, qword ptr [rbx+r14*8]
    mov rax, qword ptr [rbx+rbp*8]
    mov rax, qword ptr [rbx-20]
    mov rax, qword ptr [rbx]
    mov rax, qword ptr [rcx+rax+8]
    mov rax, qword ptr [rcx+rax]
    mov rax, qword ptr [rdi+rbx*8]
    mov rax, qword ptr [rdx+152]
    mov rax, qword ptr [rsi+16]
    mov rax, qword ptr [rsi+rbx*8+24]
    mov rax, qword ptr [rsp+128]
    mov rax, qword ptr [rsp+96]
    mov rax, qword ptr [rsp+r12*8+272]
    mov rax, qword ptr [rsp+rsi*8+1384]
    mov rax, qword ptr [rsp+rsi*8+48]
    mov rax, qword ptr [second+16]
    mov rax, qword ptr [text]
    mov rax, r11
    mov rax, rbx
    mov rbp, qword ptr [rbp+rax]
    mov rbx, -3000
    mov rbx, qword ptr [r15+rdi*8]
    mov rbx, qword ptr [rbp+16]
    mov rbx, qword ptr [room+24]
    mov rcx, 4222189076152335
    mov rcx, qword ptr [r12+rbp*8]
    mov rcx, qword ptr [r12]
    mov rcx, qword ptr [r13]
    mov rcx, qword ptr [r14+8]
    mov rcx, qword ptr [r8+rcx+8]
    mov rcx, qword ptr [r8]
    mov rcx, qword ptr [r9+rax]
    mov rcx, qword ptr [rax+r12]
    mov rcx, qword ptr [rax+r15]
    mov rcx, qword ptr [rax+rbp]
    mov rcx, qword ptr [rax+rdi]
    mov rcx, qword ptr [rax]
    mov rcx, qword ptr [rbp+r9*8]
    mov rcx, qword ptr [rbp+rbx*8]
    mov rcx, qword ptr [rbp-504]
    mov rcx, qword ptr [rbp-72]
    mov rcx, qword ptr [rbx+r14*8]
    mov rcx, qword ptr [rcx+rax*8+24]
    mov rcx, qword ptr [rsi+rbx*8]
    mov rcx, qword ptr [rsp+48]
    mov rcx, qword ptr [rsp+r12*8+1824]
    mov rcx, qword ptr [rsp+r13*8+784]
    mov rcx, qword ptr [rsp+r14*8+640]
    mov rcx, qword ptr [rsp+rbp*8+56]
    mov rcx, qword ptr [rsp+rbx*8+1048]
    mov rcx, qword ptr [rsp+rbx*8+32]
    mov rcx, r12
    mov rcx, rsi
    mov rdi, qword ptr [r15+r13*8]
    mov rdi, qword ptr [rax+rsi+8]
    mov rdi, qword ptr [rsp+168]
    mov rdx, qword ptr [r12+rax*8]
    mov rdx, qword ptr [rbp+r12*8]
    mov rdx, qword ptr [rbx+r12*8]
    mov rdx, qword ptr [rbx+rbp*8]
    mov rdx, qword ptr [rcx+8]
    mov rdx, qword ptr [text]
    mov rdx, rax
    mov rsi, -1
    mov rsi, qword ptr [r9+r8*8]
    mov word ptr [r12+rax*2], bp
    mov word ptr [r12+rax*2], r14w
    mov word ptr [r13+2], 33
    mov word ptr [r13+r10*2], r15w
    mov word ptr [r13+rax*2], r14w
    mov word ptr [r13], 26952
    mov word ptr [r8+r14*2], ax
    mov word ptr [r9], 11824
    mov word ptr [rax+12], di
    mov word ptr [rax+2], r8w
    mov word ptr [rax+2], si
    mov word ptr [rax+6], bx
    mov word ptr [rax+8], cx
    mov word ptr [rax+rcx*2], dx
    mov word ptr [rax+rdx*2], cx
    mov word ptr [rax], 11824
    mov word ptr [rax], cx
    mov word ptr [rax], dx
    mov word ptr [rax], r14w
    mov word ptr [rax], si
    mov word ptr [rbx+rbp], dx
    mov word ptr [rbx+rdx], 9
    mov word ptr [rbx+rsi], dx
    mov word ptr [rcx+21], 43
    mov word ptr [rcx+2], 256
    mov word ptr [rcx+r9], dx
    mov word ptr [rcx+rax*2], r13w
    mov word ptr [rcx+rax*2], si
    mov word ptr [rcx], 0
    mov word ptr [rcx], 1
    mov word ptr [rdi+rdx*2], ax
    mov word ptr [rsp+120], 51400
    mov word ptr [rsp+136], 0
    mov word ptr [rsp+320], ax
    mov word ptr [rsp+328], 1
    mov word ptr [rsp+328], cx
    mov word ptr [rsp+330], 257
    mov word ptr [rsp+53], 43
    mov word ptr [rsp+rax*2+1184], cx
    mov word ptr [rsp+rax*2+2960], 3
    mov word ptr [rsp+rax*2], cx
    mov word ptr [rsp+rbx*2+648], ax
    mov word ptr [numbers], 256
    movaps xmm0, xmm8
    movaps xmm1, xmm6
    movaps xmm1, xmmword ptr [second]
    movaps xmm15, xmm10
    movaps xmm8, xmm5
    movd eax, xmm0
    movd eax, xmm8
    movd ecx, xmm4
    movd edx, xmm8
    movd r8d, xmm3
    movd xmm0, eax
    movd xmm1, r11d
    movd xmm13, r11d
    movd xmm15, eax
    movd xmm15, edx
    movd xmm4, ecx
    movdqa xmm14, xmm0
    movdqa xmm14, xmm15
    movdqa xmm2, xmm15
    movdqa xmm3, xmm0
    movdqu xmm0, xmmword ptr [r10+r11*4-48]
    movdqu xmm0, xmmword ptr [r10+r11*4]
    movdqu xmm0, xmmword ptr [r13+r11]
    movdqu xmm0, xmmword ptr [r8+r11-48]
    movdqu xmm0, xmmword ptr [r8+r11]
    movdqu xmm0, xmmword ptr [rbp+r11*4-48]
    movdqu xmm0, xmmword ptr [rbp+r11*4]
    movdqu xmm0, xmmword ptr [rcx+r11*4-48]
    movdqu xmm0, xmmword ptr [rcx+r11*8-48]
    movdqu xmm0, xmmword ptr [rcx+r11*8]
    movdqu xmm0, xmmword ptr [rcx+r11-48]
    movdqu xmm0, xmmword ptr [rsi+r11*4+4]
    movdqu xmm0, xmmword ptr [rsi+r11*4]
    movdqu xmm0, xmmword ptr [rsi+r11]
    movdqu xmm0, xmmword ptr [rsp+r11*4+112]
    movdqu xmm0, xmmword ptr [rsp+r11*4+256]
    movdqu xmm0, xmmword ptr [rsp+r11*4-48]
    movdqu xmm0, xmmword ptr [rsp+r11*4]
    movdqu xmm0, xmmword ptr [rsp+r11+200]
    movdqu xmm15, [r11]
    movdqu xmmword ptr [r13+r11], xmm0
    movdqu xmmword ptr [r15+r11], xmm0
    movdqu xmmword ptr [r8+r11*4], xmm2
    movdqu xmmword ptr [r9+r11*4+4], xmm2
    movdqu xmmword ptr [rbp+r11*4], xmm3
    movdqu xmmword ptr [rbx+r11*4+4], xmm2
    movdqu xmmword ptr [rbx+r11*4], xmm1
    movdqu xmmword ptr [rsi+r11*4+114692], xmm0
    movdqu xmmword ptr [rsi+r11*8], xmm2
    movdqu xmmword ptr [rsi+r11], xmm0
    movdqu xmmword ptr [rsp+r11*4+3264], xmm4
    movdqu xmmword ptr [rsp+r11*4+48], xmm0
    movdqu xmmword ptr [rsp+r11*4], xmm2
    movdqu xmmword ptr [rsp+r11+384], xmm0
    movdqu xmmword ptr [rsp+r11+40], xmm0
    movhpd qword ptr [r10+r11+64], xmm4
    movhpd qword ptr [r12+r11+480], xmm4
    movhpd qword ptr [r13+r11+480], xmm4
    movhpd qword ptr [r9+r11+480], xmm4
    movhpd qword ptr [rdx+r11+480], xmm3
    movhpd xmm10, qword ptr [rsp+536]
    movhpd xmm11, qword ptr [rcx+160]
    movhpd xmm2, qword ptr [r10+r11+64]
    movhpd xmm2, qword ptr [r12+r11+480]
    movhpd xmm2, qword ptr [rcx+112]
    movhpd xmm2, qword ptr [rdx+r11+480]
    movhpd xmm2, qword ptr [rsp+480]
    movhpd xmm3, qword ptr [r13+r11+480]
    movhpd xmm3, qword ptr [r9+r11+480]
    movhpd xmm7, qword ptr [rcx+128]
    movlhps xmm1, xmm14
    movlhps xmm10, xmm1
    movlhps xmm3, xmm2
    movlhps xmm9, xmm9
    movlpd qword ptr [r10+r11], xmm4
    movlpd qword ptr [r12+r11], xmm4
    movlpd qword ptr [r13+r11], xmm4
    movlpd qword ptr [rdx+r11], xmm3
    movmskps ecx, xmm15
    movq r12, xmm0
    movq r8, xmm8
    movq rax, xmm0
    movq rax, xmm8
    movq rdx, xmm0
    movq rdx, xmm9
    movq xmm0, qword ptr [rsp+64]
    movq xmm0, r9
    movq xmm0, rax
    movq xmm0, rdx
    movq xmm1, qword ptr [rsp+152]
    movsd qword ptr [r10+rax*8], xmm6
    movsd qword ptr [r10+rbx*8+8], xmm3
    movsd qword ptr [r12+r15*8], xmm1
    movsd qword ptr [r12+rax], xmm6
    movsd qword ptr [r12+rdx*8], xmm0
    movsd qword ptr [r13+r10], xmm7
    movsd qword ptr [r13+rax], xmm6
    movsd qword ptr [r14+rdx], xmm12
    movsd qword ptr [r14+rdx], xmm6
    movsd qword ptr [r15+r10], xmm6
    movsd qword ptr [r8], xmm1
    movsd qword ptr [r9+r8*8], xmm0
    movsd qword ptr [r9+r8], xmm14
    movsd qword ptr [rax+8], xmm2
    movsd qword ptr [rax+r13], xmm7
    movsd qword ptr [rax], xmm1
    movsd qword ptr [rax], xmm14
    movsd qword ptr [rbp+24], xmm1
    movsd qword ptr [rbp+rax*8-8], xmm1
    movsd qword ptr [rbp+rdx*8], xmm0
    movsd qword ptr [rbp+rdx*8], xmm13
    movsd qword ptr [rbp-56], xmm0
    movsd qword ptr [rbp-720], xmm0
    movsd qword ptr [rbp], xmm6
    movsd qword ptr [rbx+r12*8], xmm1
    movsd qword ptr [rbx+r13*8], xmm4
    movsd qword ptr [rbx+rax*8], xmm0
    movsd qword ptr [rcx+r10*8], xmm4
    movsd qword ptr [rcx+rax*8+8], xmm3
    movsd qword ptr [rcx+rax*8-8], xmm0
    movsd qword ptr [rdx+40], xmm10
    movsd qword ptr [rdx+r9*8+8], xmm3
    movsd qword ptr [rsi+rax], xmm13
    movsd qword ptr [rsi+rax], xmm6
    movsd qword ptr [rsi+rdx*8], xmm8
    movsd qword ptr [rsp+144], xmm6
    movsd qword ptr [rsp+160], xmm12
    movsd qword ptr [rsp+32], xmm10
    movsd qword ptr [rsp+48], xmm0
    movsd qword ptr [rsp+r10*8+32], xmm2
    movsd qword ptr [rsp+r8*8+4448], xmm0
    movsd qword ptr [rsp+rax*8+192], xmm0
    movsd qword ptr [rsp+rbp*8+1360], xmm0
    movsd qword ptr [rsp+rcx*8+32], xmm0
    movsd qword ptr [rsp+rdx*8+32264], xmm13
    movsd qword ptr [rsp], xmm1
    movsd xmm0, qword ptr [r10+r13*8]
    movsd xmm0, qword ptr [r12+r9]
    movsd xmm0, qword ptr [r13]
    movsd xmm0, qword ptr [r8]
    movsd xmm0, qword ptr [r9+r12*8]
    movsd xmm0, qword ptr [rax+rcx*8+16]
    movsd xmm0, qword ptr [rax]
    movsd xmm0, qword ptr [rbp+rax*8-8]
    movsd xmm0, qword ptr [rbp+rax]
    movsd xmm0, qword ptr [rbp-56]
    movsd xmm0, qword ptr [rbp-704]
    movsd xmm0, qword ptr [rbx+r8*8]
    movsd xmm0, qword ptr [rbx+rax]
    movsd xmm0, qword ptr [rdi+r12*8]
    movsd xmm0, qword ptr [rsi+8]
    movsd xmm0, qword ptr [rsi+rbp*8]
    movsd xmm0, qword ptr [rsp+64]
    movsd xmm0, qword ptr [rsp+896]
    movsd xmm0, qword ptr [rsp+r12*8+808]
    movsd xmm0, qword ptr [rsp+r13*8+976]
    movsd xmm0, qword ptr [rsp+r14*8+880]
    movsd xmm0, qword ptr [rsp+rax*8+288]
    movsd xmm0, qword ptr [rsp+rax*8+32]
    movsd xmm0, qword ptr [rsp]
    movsd xmm0, qword ptr [room+24]
    movsd xmm1, qword ptr [r12+r15*8]
    movsd xmm1, qword ptr [r13+8]
    movsd xmm1, qword ptr [r13+r15*8]
    movsd xmm1, qword ptr [r8+r10*8]
    movsd xmm1, qword ptr [rbp+rbx*8]
    movsd xmm1, qword ptr [rcx+rax*8-8]
    movsd xmm1, qword ptr [rcx+rax*8]
    movsd xmm1, qword ptr [rsp+r10*8+32]
    movsd xmm1, qword ptr [rsp+r12*8+64]
    movsd xmm10, qword ptr [r13+rdx]
    movsd xmm10, qword ptr [rcx+128]
    movsd xmm12, qword ptr [r8+8]
    movsd xmm12, qword ptr [rax]
    movsd xmm12, qword ptr [rsp+rdx*8+32264]
    movsd xmm13, qword ptr [r15+r14]
    movsd xmm13, qword ptr [r15+rax]
    movsd xmm13, qword ptr [r8]
    movsd xmm13, qword ptr [rax+8]
    movsd xmm13, qword ptr [rbx+rax]
    movsd xmm14, qword ptr [rax+rcx*8]
    movsd xmm14, qword ptr [rsp]
    movsd xmm2, qword ptr [r10+r11]
    movsd xmm2, qword ptr [r8+8]
    movsd xmm3, qword ptr [rax+rdx*8+8192]
    movsd xmm3, qword ptr [rcx+168]
    movsd xmm4, qword ptr [r8+rax*8]
    movsd xmm4, qword ptr [rax+r8*8+8]
    movsd xmm6, qword ptr [r10+rax]
    movsd xmm6, qword ptr [r12+rax*8]
    movsd xmm6, qword ptr [r12+rcx]
    movsd xmm6, qword ptr [r15+r12]
    movsd xmm6, qword ptr [rbp+r8]
    movsd xmm6, qword ptr [rcx+r8*8+8192]
    movsd xmm6, qword ptr [rsp+r13*8+120]
    movsd xmm7, qword ptr [room]
    movsd xmm7, qword ptr [r13+r12+8]
    movsd xmm7, qword ptr [r13+r12]
    movsd xmm7, qword ptr [rax+r15]
    movsd xmm8, qword ptr [numbers]
    movsd xmm8, qword ptr [rax+rcx*8+16]
    movsd xmm8, qword ptr [rsp+136]
    movsd xmm9, qword ptr [rsp+64]
    movsd xmm9, qword ptr [rsp+rbx*8+96]
    movss dword ptr [rax+4], xmm15
    movss dword ptr [rax+rcx*4], xmm15
    movss dword ptr [rax], xmm15
    movss dword ptr [rsp+284], xmm15
    movss dword ptr [rsp+64], xmm15
    movss dword ptr [rsp+rax*4+1248], xmm15
    movss dword ptr [rsp+rax*4], xmm15
    movss dword ptr [outside], xmm15
    movsx eax, al
    movsx eax, byte ptr [rax+rcx]
    movsx eax, byte ptr [rcx]
    movsx eax, byte ptr [rsp+184]
    movsx eax, byte ptr [rsp+rdx+2336]
    movsx eax, cl
    movsx eax, cx
    movsx eax, r8b
    movsx eax, word ptr [r12+rax*2]
    movsx eax, word ptr [r8+r10*2]
    movsx eax, word ptr [r8+rax*2]
    movsx eax, word ptr [rax+r15*2]
    movsx eax, word ptr [rax]
    movsx eax, word ptr [rcx+2]
    movsx eax, word ptr [rcx+rax*2]
    movsx eax, word ptr [rsp+344]
    movsx eax, word ptr [rsp+rbx*2+1048]
    movsx eax, word ptr [numbers]
    movsx ebp, byte ptr [rcx+rax]
    movsx ebp, word ptr [r12+rax*2]
    movsx ebp, word ptr [rsp+338]
    movsx ebx, word ptr [rsp+48]
    movsx ecx, byte ptr [r12+rax]
    movsx ecx, byte ptr [rdi+r9]
    movsx ecx, word ptr [rsp+rax*2+128]
    movsx edi, byte ptr [rsp+105]
    movsx edi, byte ptr [rsp+129]
    movsx edx, byte ptr [r10+rax]
    movsx edx, byte ptr [r12]
    movsx edx, byte ptr [r13]
    movsx edx, byte ptr [rax]
    movsx edx, byte ptr [rcx+1]
    movsx edx, dl
    movsx edx, dx
    movsx edx, word ptr [r12]
    movsx edx, word ptr [rbp+rbx*2]
    movsx edx, word ptr [rdi+12]
    movsx edx, word ptr [rsp+rbp*2+128]
    movsx esi, byte ptr [rsp+rbx+344]
    movsx esi, word ptr [rax]
    movsx esi, word ptr [rcx+rax*2]
    movsx r10d, word ptr [r8+r10*2]
    movsx r12d, byte ptr [rcx+rax]
    movsx r12d, word ptr [rax+2]
    movsx r12d, word ptr [rsp+336]
    movsx r13d, al
    movsx r13d, r13w
    movsx r14d, r14b
    movsx r14d, word ptr [r12+2]
    movsx r14d, word ptr [rax]
    movsx r15d, word ptr [r12+rax*2]
    movsx r15d, word ptr [r12]
    movsx r15d, word ptr [r13+r15*2]
    movsx r15d, word ptr [r13+rax*2]
    movsx r8d, byte ptr [r12+rax]
    movsx r8d, byte ptr [rcx]
    movsx r8d, word ptr [rcx+rax*2]
    movsx r8d, word ptr [numbers]
    movsx r9d, byte ptr [r10+rax]
    movsx r9d, byte ptr [rdi+r9]
    movsx r9d, byte ptr [rsp+104]
    movsx r9d, byte ptr [rsp+128]
    movsxd r10, r10d
    movsxd r11, dword ptr [rbp-400]
    movsxd r11, eax
    movsxd r12, dword ptr [rbp+24]
    movsxd r12, dword ptr [rsp+48]
    movsxd r13, dword ptr [rax+rbp*4]
    movsxd r13, dword ptr [rbp-72]
    movsxd r13, dword ptr [rsi+8]
    movsxd r15, dword ptr [rsp+rbp*4+344]
    movsxd r8, dword ptr [r14+8]
    movsxd r8, dword ptr [r9+rcx*8]
    movsxd r8, dword ptr [rdx]
    movsxd r8, dword ptr [rsp+152]
    movsxd r8, dword ptr [rsp+rax*4+16]
    movsxd r8, ebp
    movsxd r9, dword ptr [rcx+rax*4]
    movsxd rax, dword ptr [r11+rax*4]
    movsxd rax, dword ptr [r12+8]
    movsxd rax, dword ptr [r12+r13*4+128]
    movsxd rax, dword ptr [r12+rax*4]
    movsxd rax, dword ptr [r14+8]
    movsxd rax, dword ptr [r9]
    movsxd rax, dword ptr [rbp+24]
    movsxd rax, dword ptr [rbp+r13*4+12]
    movsxd rax, dword ptr [rbp+r13*4-184]
    movsxd rax, dword ptr [rbp+r14*4+12]
    movsxd rax, dword ptr [rbp+r14*4-120]
    movsxd rax, dword ptr [rbp+rax*4+65540]
    movsxd rax, dword ptr [rbp+rdi*4+12]
    movsxd rax, dword ptr [rbp-44]
    movsxd rax, dword ptr [rbp-752]
    movsxd rax, dword ptr [rbx-20]
    movsxd rax, dword ptr [rcx+rdx*4+12]
    movsxd rax, dword ptr [rdi+4]
    movsxd rax, dword ptr [rdi]
    movsxd rax, dword ptr [rdx+r11]
    movsxd rax, dword ptr [rsi+r10*4+65540]
    movsxd rax, dword ptr [rsi+r13*4+128]
    movsxd rax, dword ptr [rsi+rax*4+65540]
    movsxd rax, dword ptr [rsi+rax*4]
    movsxd rax, dword ptr [rsi+rbp*4+12]
    movsxd rax, dword ptr [rsp+304]
    movsxd rax, dword ptr [rsp+rdx*4+2504]
    movsxd rax, dword ptr [second+8]
    movsxd rax, dword ptr [text]
    movsxd rax, eax
    movsxd rax, ecx
    movsxd rax, r11d
    movsxd rbp, dword ptr [r14+8]
    movsxd rbp, dword ptr [rcx+rax*4]
    movsxd rbp, dword ptr [rsp+96]
    movsxd rbx, dword ptr [rcx+rdx*4+65540]
    movsxd rcx, dword ptr [rbp]
    movsxd rcx, dword ptr [rsp+344]
    movsxd rcx, dword ptr [rsp+rax*4+2992]
    movsxd rcx, eax
    movsxd rdx, dword ptr [r13+rcx*4]
    movsxd rdx, dword ptr [r15+rcx*4]
    movsxd rdx, dword ptr [r8+rcx*8+4]
    movsxd rdx, dword ptr [rax+8]
    movsxd rdx, dword ptr [rbp+24]
    movsxd rdx, dword ptr [rbp-544]
    movsxd rdx, dword ptr [rbx-8]
    movsxd rdx, dword ptr [rcx]
    movsxd rdx, edx
    movsxd rdx, r10d
    movsxd rsi, dword ptr [r8+rcx*8]
    movsxd rsi, dword ptr [rcx+rax*4+12]
    movupd xmm0, xmmword ptr [rbx+r11]
    movupd xmm2, xmmword ptr [r10+r11]
    movupd xmm2, xmmword ptr [r12+r11]
    movupd xmm2, xmmword ptr [rbp+r11]
    movupd xmm2, xmmword ptr [rsp+r11+48]
    movupd xmmword ptr [r10+r11], xmm4
    movupd xmmword ptr [rbp+r11], xmm4
    movupd xmmword ptr [rcx+r11], xmm0
    movupd xmmword ptr [rsp+r11+32], xmm0
    movupd xmmword ptr [rsp+r11], xmm0
    movups [rsp+136], xmm12
    movups [rsp+32], xmm6
    movups [rsp+64], xmm8
    movups [rsp+9040], xmm6
    movups [rsp], xmm6
    movups [rsp], xmm8
    movups xmm0, xmmword ptr [r15+16]
    movups xmm0, xmmword ptr [r8+rcx]
    movups xmm0, xmmword ptr [r8]
    movups xmm0, xmmword ptr [rax+16]
    movups xmm0, xmmword ptr [rax+rcx]
    movups xmm0, xmmword ptr [rax]
    movups xmm0, xmmword ptr [rbp+16]
    movups xmm0, xmmword ptr [rbp]
    movups xmm0, xmmword ptr [rsp+32]
    movups xmm0, xmmword ptr [rsp+4832]
    movups xmm0, xmmword ptr [rsp+rax+32]
    movups xmm0, xmmword ptr [rsp+rax+4856]
    movups xmm0, xmmword ptr [rsp+rcx]
    movups xmm0, xmmword ptr [rsp]
    movups xmm12, [rsp+136]
    movups xmm6, [rsp+32]
    movups xmm6, [rsp+9040]
    movups xmm6, [rsp]
    movups xmm8, [rsp+64]
    movups xmm8, [rsp]
    movups xmm8, xmmword ptr [rsp+80]
    movups xmm9, xmmword ptr [rsp+544]
    movups xmmword ptr [r13+16], xmm0
    movups xmmword ptr [r13], xmm0
    movups xmmword ptr [r15+16], xmm0
    movups xmmword ptr [r8+152], xmm0
    movups xmmword ptr [r8+rax], xmm0
    movups xmmword ptr [r9], xmm0
    movups xmmword ptr [rax+144], xmm0
    movups xmmword ptr [rax+8], xmm0
    movups xmmword ptr [rax+rcx+128], xmm0
    movups xmmword ptr [rax], xmm0
    movups xmmword ptr [rbx+rax], xmm0
    movups xmmword ptr [rdx+r8], xmm0
    movups xmmword ptr [rsp+192], xmm12
    movups xmmword ptr [rsp+264], xmm0
    movups xmmword ptr [rsp+32], xmm0
    movups xmmword ptr [rsp+64], xmm11
    movups xmmword ptr [rsp+rax+1048], xmm0
    movups xmmword ptr [rsp+rax+64], xmm0
    movups xmmword ptr [rsp+rax], xmm0
    movups xmmword ptr [rsp], xmm0
    movups xmmword ptr [rsp], xmm10
    movups xmmword ptr [outside], xmm0
    movzx eax, al
    movzx eax, bpl
    movzx eax, byte ptr [r13+rbp]
    movzx eax, byte ptr [r13]
    movzx eax, byte ptr [r14+16]
    movzx eax, byte ptr [r14+rbp]
    movzx eax, byte ptr [r14+rbx]
    movzx eax, byte ptr [r8]
    movzx eax, byte ptr [r9+r8]
    movzx eax, byte ptr [rbp+16]
    movzx eax, byte ptr [rbp+rdx]
    movzx eax, byte ptr [rbp-360]
    movzx eax, byte ptr [rbx+r12]
    movzx eax, byte ptr [rbx+r9]
    movzx eax, byte ptr [rbx+rcx+512]
    movzx eax, byte ptr [rcx+1]
    movzx eax, byte ptr [rcx+rsi]
    movzx eax, byte ptr [rdi+rbp]
    movzx eax, byte ptr [rsi+rcx+1]
    movzx eax, byte ptr [rsi]
    movzx eax, byte ptr [rsp+344]
    movzx eax, byte ptr [rsp+72]
    align 16
near_3:
    movzx eax, byte ptr [rsp+rcx]
    movzx eax, byte ptr [rsp+rdi+1128]
    movzx eax, byte ptr [rsp+rdx+32]
    movzx eax, byte ptr [rsp]
    movzx eax, cl
    movzx eax, cx
    movzx eax, r11b
    movzx eax, word ptr [rbx+rcx*2]
    movzx eax, word ptr [rcx+4]
    movzx eax, word ptr [rsp+304]
    movzx eax, word ptr [rsp+rbx*2+648]
    movzx eax, word ptr [room+2]
    movzx ebp, al
    movzx ebp, bpl
    movzx ebp, byte ptr [r10+16]
    movzx ebx, bx
    movzx ebx, byte ptr [r14+rdx+1]
    movzx ebx, byte ptr [r9+r8]
    movzx ebx, byte ptr [rsp+rax+344]
    movzx ecx, byte ptr [r14+rbp]
    movzx ecx, byte ptr [r14]
    movzx ecx, byte ptr [rbp+r15]
    movzx ecx, byte ptr [rbp+rcx]
    movzx ecx, byte ptr [rbp]
    movzx ecx, byte ptr [rbx+rax+1]
    movzx ecx, byte ptr [rsi+r8]
    movzx ecx, byte ptr [rsi+rcx]
    movzx ecx, byte ptr [rsi]
    movzx ecx, byte ptr [rsp+4064]
    movzx ecx, byte ptr [rsp]
    movzx ecx, cx
    movzx ecx, word ptr [rax]
    movzx ecx, word ptr [rdx+rax*2]
    movzx edi, r12b
    movzx edi, word ptr [rsp+88]
    movzx edx, byte ptr [numbers]
    movzx edx, byte ptr [r10+rbx]
    movzx edx, byte ptr [r12+rcx]
    movzx edx, byte ptr [rbp+16]
    movzx edx, byte ptr [rbx+rbp]
    movzx edx, byte ptr [rcx+1]
    movzx edx, byte ptr [rsp+rax+72]
    movzx edx, dl
    movzx edx, dx
    movzx edx, word ptr [r12]
    movzx edx, word ptr [r15]
    movzx edx, word ptr [rbp+r15*2]
    movzx edx, word ptr [rsp+368]
    movzx edx, word ptr [rsp+rsi*2+2008]
    movzx edx, word ptr [text+2]
    movzx edx, word ptr [numbers]
    movzx esi, byte ptr [rsp+64]
    movzx esi, si
    movzx r10d, byte ptr [r12+r10]
    movzx r10d, byte ptr [r8+r10]
    movzx r10d, word ptr [rsp+64]
    movzx r12d, bpl
    movzx r12d, byte ptr [rdi]
    movzx r12d, byte ptr [rsp+8912]
    movzx r12d, word ptr [text]
    movzx r13d, byte ptr [r12]
    movzx r13d, byte ptr [rsp+32]
    movzx r14d, al
    movzx r14d, byte ptr [r13+r15]
    movzx r14d, byte ptr [rsp+r14+32]
    movzx r14d, word ptr [rcx+4]
    movzx r14d, word ptr [rsp+340]
    movzx r14d, word ptr [outside+2]
    movzx r15d, byte ptr [r12+rax]
    movzx r15d, byte ptr [rbx+r8]
    movzx r15d, byte ptr [rsi+r13]
    movzx r15d, byte ptr [rsp+rdx+32]
    movzx r8d, byte ptr [outside+1]
    movzx r8d, byte ptr [r13+16]
    movzx r8d, byte ptr [r13]
    movzx r8d, byte ptr [rbx+rcx+256]
    movzx r8d, byte ptr [rbx+rcx]
    movzx r8d, byte ptr [rsp+rcx+168]
    movzx r8d, dl
    movzx r9d, byte ptr [r8+1]
    movzx r9d, byte ptr [r8+rax]
    movzx r9d, byte ptr [rbp+rax]
    movzx r9d, byte ptr [rcx+r8+1]
    movzx r9d, byte ptr [rdx+1]
    movzx r9d, r9b
    movzx r9d, r9w
    movzx r9d, word ptr [r10+rax*2]
    mul r8
    mul rbp
    mulpd xmm0, xmmword ptr [text]
    mulpd xmm1, xmm3
    mulpd xmm13, xmm13
    mulpd xmm13, xmm3
    mulpd xmm13, xmmword ptr [second]
    mulpd xmm2, xmmword ptr [rsp+144]
    mulpd xmm3, xmm11
    mulpd xmm3, xmmword ptr [rsp+80]
    mulpd xmm8, xmmword ptr [rsp+128]
    mulpd xmm9, xmmword ptr [rsp+80]
    mulsd xmm0, qword ptr [r10+r13*8]
    mulsd xmm0, qword ptr [r12+rdx*8]
    mulsd xmm0, qword ptr [r13+8]
    mulsd xmm0, qword ptr [r13+rax*8]
    mulsd xmm0, qword ptr [r8+rax*8]
    mulsd xmm0, qword ptr [r9+rcx*8+24]
    mulsd xmm0, qword ptr [rcx+8]
    mulsd xmm0, qword ptr [rcx]
    mulsd xmm0, qword ptr [rsi+r10*8+24]
    mulsd xmm0, qword ptr [rsi+rbp*8+24]
    mulsd xmm0, qword ptr [rsp+144]
    mulsd xmm0, qword ptr [rsp+rcx*8+32]
    mulsd xmm0, qword ptr [rsp+rcx*8+61064]
    mulsd xmm0, qword ptr [outside+16]
    mulsd xmm0, xmm7
    mulsd xmm1, qword ptr [r14+8]
    mulsd xmm1, qword ptr [r9+r10*8]
    mulsd xmm1, qword ptr [rbp+r8]
    mulsd xmm1, qword ptr [rdi+r12*8]
    mulsd xmm1, qword ptr [rdx+r10*8]
    mulsd xmm1, qword ptr [rdx+rax*8]
    mulsd xmm1, qword ptr [rsp+96]
    mulsd xmm12, qword ptr [rsp+168]
    mulsd xmm13, qword ptr [r15+r14]
    mulsd xmm13, qword ptr [r15+rax]
    mulsd xmm13, qword ptr [rax]
    mulsd xmm2, qword ptr [rsp+r8*8+48]
    mulsd xmm4, qword ptr [rdi+rcx*8+1440]
    mulsd xmm5, qword ptr [rax+rsi*8+8]
    mulsd xmm5, qword ptr [rsi+rbp*8]
    mulsd xmm6, qword ptr [text]
    mulsd xmm6, qword ptr [r13+rax]
    mulsd xmm6, xmm9
    mulsd xmm7, qword ptr [r14+r8]
    mulsd xmm7, qword ptr [r14+rax]
    mulsd xmm7, qword ptr [rbx+rsi]
    mulsd xmm7, qword ptr [rdi+r8]
    mulsd xmm8, qword ptr [room]
    mulsd xmm8, qword ptr [rax+24]
    mulsd xmm8, qword ptr [rsp+104]
    mulsd xmm8, xmm9
    mulsd xmm9, qword ptr [rax+r15*8]
    mulsd xmm9, qword ptr [rax+rcx*8]
    mulsd xmm9, xmm6
    neg ecx
    neg r10d
    neg r13
    neg rax
    neg rdx
    not eax
    not ecx
    not r9d
    or al, r11b
    or cl, r11b
    or dword ptr [r12], -1
    or dword ptr [r9+rax*4], -1
    or dword ptr [rbx+4], -1
    or dword ptr [rbx+rax*4+128], -1
    or dword ptr [rsi+rax*4], -1
    or dword ptr [rsp+168], eax
    or dword ptr [rsp+32], -1
    or dword ptr [rsp+48], 1
    or dword ptr [rsp+704], -1
    or dword ptr [rsp+r13*4+184], -1
    or dword ptr [rsp+rax*4+296], -1
    or dword ptr [rsp+rax*4+96], -1
    or dword ptr [numbers], 1
    or dword ptr [room], 2
    or eax, 1
    or eax, 192
    or eax, dword ptr [r12+8]
    or eax, dword ptr [r12]
    or eax, dword ptr [r14+8]
    or eax, dword ptr [r14]
    or eax, dword ptr [rbp+8]
    or eax, dword ptr [rbp]
    or eax, dword ptr [rcx+8]
    or eax, dword ptr [rcx]
    or eax, dword ptr [rsp+r14*4+48]
    or eax, dword ptr [rsp+rbx*4+48]
    or eax, ecx
    or eax, r13d
    or ebp, 1048576
    or ebx, 1
    or ecx, -1
    or ecx, dword ptr [r10+rax*4]
    or ecx, dword ptr [r8+8]
    or ecx, dword ptr [r8]
    or ecx, dword ptr [rax+8]
    or ecx, dword ptr [rax]
    or ecx, dword ptr [rsp+rax*4+192]
    or edx, dword ptr [r12+rcx*4]
    or edx, dword ptr [rsi+r15*4]
    or edx, eax
    or edx, ecx
    or edx, r9d
    or qword ptr [rsp+104], -1
    or qword ptr [rsp+808], -1
    or r10d, dword ptr [rcx+rax*4]
    or r12d, 1
    or r13, r12
    or r14d, dword ptr [rbp+r8*4]
    or r15d, 1048576
    or r15d, dword ptr [r8+r14*4]
    or r8, -1
    or r8, rcx
    or r8b, r11b
    or r8d, dword ptr [rdi+r15*4]
    or r8d, ebx
    or r9d, -1
    or r9d, eax
    or r9d, r10d
    or rax, 16
    or rax, qword ptr [rsp+288]
    or rax, r8
    or rax, rdx
    or rcx, qword ptr [rsp+272]
    or rcx, qword ptr [rsp+64]
    or rcx, r13
    or rcx, rax
    or rdx, -1
    or rdx, rcx
    or sil, r11b
    orps xmm12, xmm15
    orps xmm2, xmmword ptr [second]
    orps xmm4, xmm2
    orps xmm7, xmm15
    orps xmm9, xmm5
    paddb xmm2, xmm1
    paddd xmm4, xmm15
    paddd xmm4, xmm3
    paddd xmm8, xmm15
    paddd xmm8, xmm6
    paddq xmm1, xmm0
    paddq xmm1, xmm13
    paddq xmm4, xmmword ptr [text]
    pand xmm14, xmm0
    pand xmm3, xmm2
    pandn xmm15, xmm1
    pandn xmm15, xmm13
    pandn xmm3, xmm2
    pcmpeqb xmm3, xmm1
    pcmpeqd xmm15, xmm15
    pcmpeqd xmm2, xmm1
    pcmpgtd xmm15, xmm1
    pcmpgtd xmm15, xmm13
    pcmpgtd xmm2, xmm1
    pminub xmm3, xmm2
    pmuludq xmm14, xmm1
    pop r8
    pop rax
    pop rdi
    por xmm15, xmm14
    por xmm3, xmm13
    por xmm3, xmm2
    prefetcht0 byte ptr [r10+r11*4+416]
    prefetcht0 byte ptr [r13+r12*4+7]
    prefetcht0 byte ptr [r13+r12*8+14]
    prefetcht0 byte ptr [r14+rax+28]
    prefetcht0 byte ptr [r8+r13*4+7]
    prefetcht0 byte ptr [r8+r13*8+14]
    prefetcht0 byte ptr [r9+r11+416]
    prefetcht0 byte ptr [rbp+r11*4+464]
    prefetcht0 byte ptr [rbp+rax+56]
    prefetcht0 byte ptr [rbx+r11*4+416]
    prefetcht0 byte ptr [rbx+r9+28]
    prefetcht0 byte ptr [rcx+r11*8+416]
    prefetcht0 byte ptr [rcx+r11+416]
    prefetcht0 byte ptr [rsi+rax+28]
    prefetcht0 byte ptr [rsp+r11*4+416]
    psadbw xmm15, xmm3
    pshufd xmm1, xmm1, 0
    pshufd xmm1, xmm11, 238
    pshufd xmm12, xmm12, 238
    pshufd xmm13, xmm13, 0
    pshufd xmm13, xmm4, 177
    pshufd xmm13, xmm4, 78
    pshufd xmm2, xmm14, 8
    pshufd xmm3, xmm0, 238
    pslld xmm1, 5
    psllq xmm0, 32
    psllq xmm12, 32
    psrad xmm1, 16
    psrld xmm0, 20
    psrlq xmm15, 32
    psrlq xmm2, 32
    psubb xmm5, xmm4
    psubd xmm3, xmm2
    psubusb xmm3, xmm0
    punpckldq xmm0, xmm15
    push 1
    push 7
    push r12
    push rax
    push rbx
    pxor xmm0, xmm0
    pxor xmm1, xmm15
    pxor xmm15, xmm15
    rep movsd
    rep movsq
    rep stosb
    rep stosd
    rep stosq
    ret
    sar eax, 1
    sar eax, 9
    sar eax, cl
    sar ebx, 1
    sar edi, cl
    sar edx, 31
    sar r12d, 1
    sar r14, 1
    sar r14, 2
    sar r8, cl
    sar r9d, 16
    sar r9d, cl
    sar rdx, 1
    sar rdx, cl
    sar rsi, 32
    sbb eax, -1
    sbb eax, dword ptr [r10+rcx*4]
    sbb ebp, -1
    sbb r14d, -1
    seta al
    seta bl
    seta bpl
    seta r15b
    setae al
    setae bl
    setae r13b
    setb al
    setb bl
    setb dil
    setb r10b
    setbe al
    setbe dl
    setbe r8b
    setc al
    sete al
    sete bpl
    sete cl
    sete r9b
    setg al
    setg bpl
    setg cl
    setg r15b
    setge al
    setge cl
    setge r12b
    setge sil
    setl al
    setl bpl
    setl dl
    setl r15b
    setle al
    setle bl
    setle r12b
    setle sil
    setne al
    setne dil
    setne dl
    setne r9b
    setnp cl
    setnp r11b
    setp cl
    setp r11b
    sf___sf_limb_mul1_loop:
    shl eax, 1
    shl eax, 2
    shl ebp, cl
    shl ecx, 1
    shl edx, 4
    shl r12d, 1
    shl r8, 8
    shl r8, cl
    shl r8d, cl
    shl r9, 1
    shl r9d, 5
    shl rax, cl
    shl rcx, 32
    shl rdx, cl
    shr eax, 1
    shr ecx, 16
    shr edi, 1
    shr r11, 8
    shr r11d, 1
    shr r13, cl
    shr r9d, 16
    shr rax, 33
    shr rax, cl
    shr rdx, 1
    shr rdx, 35
    shr rdx, cl
    shufps xmm15, xmm4, 221
    sqrtpd xmm12, xmm9
    sqrtpd xmm13, xmm5
    sqrtpd xmm2, xmm5
    sqrtpd xmm4, xmm8
    sqrtsd xmm0, xmm0
    sqrtsd xmm8, xmm8
    sub dword ptr [r8+rcx*4], eax
    sub dword ptr [rsp+112], 52
    sub dword ptr [rsp+200], 52
    sub dword ptr [rsp+4], edx
    sub dword ptr [second], ebx
    sub dword ptr [text], r10d
    sub eax, 1
    sub eax, 500
    sub eax, dword ptr [r14+36]
    sub eax, dword ptr [rbp+36]
    sub eax, dword ptr [rbx+36]
    sub eax, dword ptr [rdx]
    sub eax, dword ptr [rsi+rcx*4]
    sub eax, dword ptr [rsp+48]
    sub eax, dword ptr [rsp+664]
    sub eax, dword ptr [rsp+rbx*4+104]
    sub eax, dword ptr [numbers]
    sub eax, dword ptr [room+144]
    sub eax, dword ptr [outside+96]
    sub eax, ebp
    sub eax, r9d
    sub ecx, dword ptr [r12+36]
    sub ecx, dword ptr [r13+36]
    sub ecx, dword ptr [r15+36]
    sub ecx, dword ptr [rdx+rax*8+4]
    sub ecx, dword ptr [rsp+128]
    sub ecx, eax
    sub edi, 2
    sub edi, dword ptr [rax]
    sub edi, dword ptr [rbp+rax*4]
    sub edi, dword ptr [rsi+rcx*4]
    sub edx, 5000000
    sub edx, dword ptr [rsp+rax*4+152]
    sub edx, dword ptr [rsp+rax*4+32]
    sub edx, dword ptr [second]
    sub edx, dword ptr [text+8]
    sub edx, ebx
    sub esi, dword ptr [rbx+36]
    sub esi, r8d
    sub qword ptr [rdx+8], r9
    sub r10d, dword ptr [rax+rcx*8+4]
    sub r11, 192
    sub r12d, 1075
    sub r13, 32
    sub r13, r8
    sub r13d, 3
    sub r13d, dword ptr [r14+12]
    sub r14d, dword ptr [rbp+36]
    sub r8, rax
    sub r8, rbx
    sub r8d, dword ptr [rbx+12]
    sub r8d, dword ptr [rbx+212]
    sub r8d, dword ptr [rsp+80]
    sub r8d, dword ptr [rsp+rcx*4+64]
    sub r8d, dword ptr [rsp+rdi*4+136]
    sub r8d, eax
    sub r8d, ebx
    sub r9d, dword ptr [rcx+rax*4]
    sub r9d, dword ptr [rsp+300]
    sub r9d, r11d
    sub rax, 40
    sub rax, qword ptr [rsp+1968]
    sub rax, r12
    sub rax, rax
    sub rax, rbx
    sub rbp, rdi
    sub rbx, r8
    sub rdx, rax
    sub rsi, qword ptr [rsp+360]
    sub rsp, 32
    sub rsp, 408
    subpd xmm11, xmm12
    subpd xmm5, xmm14
    subpd xmm5, xmmword ptr [outside]
    subpd xmm7, xmm5
    subpd xmm9, xmm6
    subsd xmm0, qword ptr [r12+rax*8]
    subsd xmm0, qword ptr [r13+r10*8]
    subsd xmm0, qword ptr [rdx+r9*8]
    subsd xmm0, qword ptr [rsp+128]
    subsd xmm0, qword ptr [rsp+r8*8+3968]
    subsd xmm0, qword ptr [rsp]
    subsd xmm0, xmm1
    subsd xmm1, qword ptr [r10+rcx*8]
    subsd xmm1, qword ptr [rdx+rax*8]
    subsd xmm1, qword ptr [rdx]
    subsd xmm1, qword ptr [rsp+32]
    subsd xmm1, qword ptr [rsp+rdi*8+2984]
    subsd xmm14, qword ptr [rsp+1456]
    subsd xmm15, xmm8
    subsd xmm2, qword ptr [rcx+8]
    subsd xmm2, xmm13
    subsd xmm3, qword ptr [room]
    subsd xmm3, qword ptr [r13+rdx]
    subsd xmm8, xmm0
    subsd xmm9, qword ptr [text]
    test al, 1
    test al, 2
    test al, 255
    test bl, 2
    test bpl, 1
    test cl, 1
    test dil, 2
    test dword ptr [rsp-4096], eax
    test dword ptr [rsp], eax
    test eax, 510
    test eax, eax
    test ebx, 32
    test ecx, 1048575
    test edx, edx
    test r12b, 4
    test r14b, 1
    test r15, r15
    test r15d, 1048575
    test r15d, r15d
    test rbx, rbx
    tzcnt eax, esi
    tzcnt ecx, eax
    tzcnt edx, ecx
    tzcnt r10d, ecx
    tzcnt rax, rcx
    tzcnt rcx, rcx
    ucomisd xmm1, xmm15
    ucomisd xmm10, xmm1
    ucomisd xmm2, xmm1
    ucomisd xmm8, xmm8
    ud2
    unpckhpd xmm12, xmm1
    unpckhpd xmm13, xmm12
    unpckhpd xmm4, xmm9
    unpckhpd xmm5, xmm7
    vaddpd xmm1, xmm5, xmm1
    vaddpd xmm1, xmm9, xmm12
    vaddpd xmm13, xmm7, xmm5
    vaddpd xmm14, xmm9, xmm6
    vaddpd xmm3, xmm1, xmmword ptr [text]
    vaddpd xmm4, xmm12, xmm4
    vaddpd xmm4, xmm2, xmm9
    vaddsd xmm0, xmm1, xmm8
    vaddsd xmm0, xmm12, xmm0
    vaddsd xmm0, xmm13, qword ptr [rsp+184]
    vaddsd xmm0, xmm2, qword ptr [numbers]
    vaddsd xmm0, xmm7, qword ptr [rsp+72]
    vaddsd xmm0, xmm8, qword ptr [rax+8]
    vaddsd xmm0, xmm8, qword ptr [rsp+88]
    vaddsd xmm0, xmm8, xmm12
    vaddsd xmm1, xmm0, qword ptr [rdi+rdx*8]
    vaddsd xmm1, xmm9, qword ptr [rax]
    vaddsd xmm10, xmm0, qword ptr [outside]
    vaddsd xmm11, xmm7, qword ptr [rsp+504]
    vaddsd xmm12, xmm6, xmm12
    vaddsd xmm2, xmm0, qword ptr [rsp+184]
    vaddsd xmm4, xmm2, qword ptr [rax+8192]
    vaddsd xmm4, xmm2, qword ptr [rax+rcx*8+8192]
    vaddsd xmm5, xmm4, xmm3
    vaddsd xmm8, xmm10, xmm8
    vaddsd xmm8, xmm4, qword ptr [rax+rcx*8+8192]
    vaddsd xmm8, xmm9, qword ptr [room]
    vaddsd xmm9, xmm10, xmm7
    vaddsd xmm9, xmm6, xmm2
    vcmpeqpd xmm3, xmm1, xmmword ptr [text]
    vcmpeqpd xmm8, xmm3, xmmword ptr [numbers]
    vcmpltpd xmm10, xmm4, xmm14
    vcmpltpd xmm3, xmm1, xmmword ptr [outside]
    vcmpltpd xmm3, xmm2, xmm5
    vdivpd xmm11, xmm13, xmm5
    vdivpd xmm12, xmm13, xmm9
    vdivpd xmm13, xmm3, xmm2
    vdivpd xmm5, xmm13, xmm2
    vdivpd xmm8, xmm1, xmm10
    vdivsd xmm0, xmm8, xmm6
    vdivsd xmm10, xmm13, qword ptr [rsp+680]
    vdivsd xmm11, xmm10, xmm9
    vdivsd xmm12, xmm7, xmm5
    vdivsd xmm12, xmm7, xmm9
    vdivsd xmm13, xmm10, xmm6
    vdivsd xmm2, xmm1, qword ptr [rsp+688]
    vdivsd xmm2, xmm3, xmm1
    vdivsd xmm2, xmm6, xmm9
    vdivsd xmm6, xmm0, qword ptr [second]
    vdivsd xmm7, xmm8, xmm9
    vdivsd xmm8, xmm6, qword ptr [numbers]
    vdivsd xmm9, xmm5, qword ptr [rsp+720]
    vextracti128 xmm13, ymm3, 1
    vextracti128 xmm13, ymm8, 1
    vfmadd132sd xmm1, xmm3, qword ptr [text]
    vfmadd132sd xmm1, xmm4, qword ptr [rax+rcx*8+8]
    vfmadd132sd xmm2, xmm12, qword ptr [room]
    vfmadd132sd xmm2, xmm6, qword ptr [rax+40]
    vfmadd213sd xmm12, xmm5, qword ptr [rax+rcx*8+8]
    vfmadd213sd xmm13, xmm2, qword ptr [text]
    vfmadd213sd xmm14, xmm8, qword ptr [rax+rcx*8+8]
    vfmadd213sd xmm2, xmm1, qword ptr [rax+rcx*8+8]
    vfmadd213sd xmm3, xmm1, qword ptr [rcx+rax*8+8192]
    vfmadd213sd xmm4, xmm3, qword ptr [second]
    vfmadd213sd xmm4, xmm7, xmm5
    vfmadd213sd xmm5, xmm9, xmm2
    vfmadd213sd xmm8, xmm5, qword ptr [rax+8]
    vfmadd231sd xmm2, xmm1, qword ptr [rax+rcx*8]
    vfmadd231sd xmm2, xmm1, qword ptr [rax]
    vfmadd231sd xmm2, xmm14, qword ptr [text]
    vfmadd231sd xmm2, xmm7, xmm6
    vfmadd231sd xmm4, xmm12, xmm9
    vfmadd231sd xmm5, xmm2, qword ptr [rax+72]
    vfmadd231sd xmm5, xmm8, xmm7
    vfmadd231sd xmm6, xmm4, xmm8
    vfmadd231sd xmm7, xmm3, qword ptr [numbers]
    vfmadd231sd xmm8, xmm5, xmm9
    vfmadd231sd xmm8, xmm6, xmm2
    vfmadd231sd xmm9, xmm3, qword ptr [second]
    vfmadd231sd xmm9, xmm8, xmm3
    vfmsub213sd xmm1, xmm6, xmm0
    vfmsub231pd xmm0, xmm7, xmm7
    vfmsub231pd xmm1, xmm10, xmm10
    vfmsub231sd xmm1, xmm10, xmm10
    vfmsub231sd xmm1, xmm6, xmm8
    vfmsub231sd xmm12, xmm0, xmm0
    vfmsub231sd xmm13, xmm7, xmm12
    vfmsub231sd xmm2, xmm0, xmm0
    vfmsub231sd xmm2, xmm3, qword ptr [rax+rcx*8]
    vfnmadd231pd xmm3, xmm2, xmm2
    vfnmadd231sd xmm0, xmm3, qword ptr [numbers]
    vfnmadd231sd xmm1, xmm5, xmm2
    vfnmadd231sd xmm10, xmm5, xmm5
    vfnmadd231sd xmm12, xmm10, xmm0
    vfnmadd231sd xmm12, xmm10, xmm9
    vfnmadd231sd xmm6, xmm10, xmm0
    vfnmadd231sd xmm8, xmm3, qword ptr [room]
    vmaxsd xmm14, xmm12, xmm3
    vmaxsd xmm7, xmm3, xmm2
    vmaxsd xmm8, xmm3, xmm2
    vminsd xmm3, xmm4, xmm5
    vminsd xmm4, xmm3, xmm12
    vminsd xmm9, xmm2, xmm3
    vmovd dword ptr [rbx+r11*4], xmm3
    vmovd eax, xmm2
    vmovd ebp, xmm3
    vmovd edx, xmm8
    vmovd r12d, xmm3
    vmovd xmm0, dword ptr [rbx+r11*4]
    vmovd xmm0, eax
    vmovd xmm1, dword ptr [rbx+r11*4+4]
    vmovd xmm1, edx
    vmovd xmm1, r8d
    vmovd xmm13, r11d
    vmovd xmm8, edx
    vmovdqa ymm2, ymm1
    vmovdqu ymm0, ymmword ptr [r10+r11*4-96]
    vmovdqu ymm0, ymmword ptr [r10+r11*4]
    vmovdqu ymm0, ymmword ptr [r9+r11-96]
    vmovdqu ymm0, ymmword ptr [r9+r11]
    vmovdqu ymm0, ymmword ptr [rbp+r11*4]
    vmovdqu ymm0, ymmword ptr [rbx+r11*4-96]
    vmovdqu ymm0, ymmword ptr [rbx+r11*4]
    vmovdqu ymm0, ymmword ptr [rbx+r11-96]
    vmovdqu ymm0, ymmword ptr [rdi+r11*4+4]
    vmovdqu ymm0, ymmword ptr [rsi+r11*8]
    vmovdqu ymm0, ymmword ptr [rsi+r11]
    vmovdqu ymm0, ymmword ptr [rsp+r11*4+256]
    vmovdqu ymm0, ymmword ptr [rsp+r11*4+64]
    vmovdqu ymm0, ymmword ptr [rsp+r11*4-96]
    vmovdqu ymm0, ymmword ptr [rsp+r11*4]
    vmovdqu ymmword ptr [r15+r11], ymm0
    vmovdqu ymmword ptr [r8+r11*4], ymm2
    vmovdqu ymmword ptr [r9+r11*4+4], ymm2
    vmovdqu ymmword ptr [r9+r11+256], ymm1
    vmovdqu ymmword ptr [rbp+r11*4+114692], ymm0
    vmovdqu ymmword ptr [rbp+r11*4], ymm3
    vmovdqu ymmword ptr [rcx+r11*4], ymm0
    vmovdqu ymmword ptr [rdx+r11*4+8], ymm2
    vmovdqu ymmword ptr [rsi+r11*8], ymm2
    vmovdqu ymmword ptr [rsi+r11], ymm0
    vmovdqu ymmword ptr [rsp+r11*4+240], ymm0
    vmovdqu ymmword ptr [rsp+r11*4+32], ymm0
    vmovdqu ymmword ptr [rsp+r11*4], ymm2
    vmovdqu ymmword ptr [rsp+r11+568], ymm0
    vmovdqu ymmword ptr [rsp+r11+64], ymm0
    vmovq rbx, xmm1
    vmovq xmm1, rbx
    vmulpd xmm1, xmm10, xmm10
    vmulpd xmm1, xmm13, xmm1
    vmulpd xmm1, xmm3, xmm14
    vmulpd xmm1, xmm3, xmmword ptr [room]
    vmulpd xmm12, xmm10, xmmword ptr [rsp+96]
    vmulpd xmm12, xmm13, xmmword ptr [second]
    vmulpd xmm12, xmm3, xmmword ptr [text]
    vmulpd xmm13, xmm11, xmm11
    vmulpd xmm3, xmm10, xmmword ptr [rsp+112]
    vmulpd xmm4, xmm2, xmmword ptr [rsp+64]
    vmulpd xmm6, xmm3, xmm3
    vmulpd xmm7, xmm4, xmmword ptr [rsp+160]
    vmulpd xmm8, xmm13, xmm2
    vmulpd xmm8, xmm3, xmm8
    vmulpd xmm9, xmm1, xmm1
    vmulsd xmm0, xmm1, qword ptr [r8+rax*8]
    vmulsd xmm0, xmm13, qword ptr [r15+r14]
    vmulsd xmm0, xmm13, qword ptr [rax+r15]
    vmulsd xmm0, xmm14, qword ptr [rbp+r8]
    vmulsd xmm0, xmm2, qword ptr [rdx+rax*8]
    vmulsd xmm0, xmm2, qword ptr [rsp+32]
    vmulsd xmm0, xmm6, qword ptr [r15+rax]
    vmulsd xmm0, xmm6, xmm8
    vmulsd xmm0, xmm8, qword ptr [rsp+184]
    vmulsd xmm1, xmm6, qword ptr [rsp+232]
    vmulsd xmm1, xmm8, qword ptr [second]
    vmulsd xmm10, xmm5, qword ptr [rsp+904]
    vmulsd xmm10, xmm7, qword ptr [numbers]
    vmulsd xmm12, xmm13, xmm5
    vmulsd xmm14, xmm0, xmm4
    vmulsd xmm14, xmm0, xmm8
    vmulsd xmm14, xmm13, qword ptr [rbx+rsi]
    vmulsd xmm2, xmm0, qword ptr [numbers]
    vmulsd xmm2, xmm0, qword ptr [rsp+rdx*8+40]
    vmulsd xmm2, xmm11, xmm2
    vmulsd xmm3, xmm4, qword ptr [rcx+160]
    vmulsd xmm4, xmm11, xmm8
    vmulsd xmm4, xmm2, xmm2
    vmulsd xmm5, xmm0, qword ptr [r9+rcx*8+8]
    vmulsd xmm5, xmm0, qword ptr [rsi+r10*8+8]
    vmulsd xmm5, xmm0, qword ptr [rsi+r10*8]
    vmulsd xmm5, xmm0, qword ptr [rsi+rbp*8+8]
    vmulsd xmm5, xmm0, qword ptr [rsi+rbp*8]
    vmulsd xmm5, xmm4, qword ptr [rdi+rcx*8+480]
    vmulsd xmm6, xmm2, qword ptr [rax+24]
    vmulsd xmm6, xmm7, qword ptr [rbp+rax]
    vmulsd xmm6, xmm8, qword ptr [r13+rax]
    vmulsd xmm7, xmm8, qword ptr [r14+rax]
    vmulsd xmm8, xmm11, xmm8
    vmulsd xmm9, xmm0, qword ptr [rcx+r15*8]
    vmulsd xmm9, xmm0, qword ptr [rcx+rdx*8]
    vmulsd xmm9, xmm11, qword ptr [rsp+680]
    vmulsd xmm9, xmm12, qword ptr [numbers]
    vpaddb ymm2, ymm0, ymm1
    vpaddd xmm1, xmm1, xmm13
    vpaddd xmm8, xmm8, xmm13
    vpaddd ymm0, ymm0, ymmword ptr [r11]
    vpaddd ymm1, ymm1, ymm15
    vpaddd ymm1, ymm1, ymm2
    vpaddd ymm1, ymm1, ymmword ptr [r9+r11*4-96]
    vpaddd ymm1, ymm1, ymmword ptr [rcx+r11*4-96]
    vpaddd ymm4, ymm4, ymmword ptr [r9+r11*4]
    vpaddd ymm4, ymm4, ymmword ptr [rcx+r11*4]
    vpaddd ymm8, ymm8, ymm15
    vpaddd ymm8, ymm8, ymm6
    vpaddq xmm1, xmm1, xmm13
    vpaddq xmm2, xmm3, xmm2
    vpaddq ymm1, ymm1, ymm13
    vpaddq ymm1, ymm1, ymm2
    vpaddq ymm1, ymm1, ymmword ptr [rcx+r11*8-96]
    vpaddq ymm4, ymm4, ymmword ptr [rcx+r11*8]
    vpand ymm2, ymm0, ymm1
    vpandn ymm3, ymm3, ymm2
    vpbroadcastd ymm1, xmm1
    vpbroadcastd ymm13, xmm13
    vpcmpeqb ymm3, ymm0, ymm1
    vpcmpeqd ymm15, ymm15, ymm15
    vpcmpeqd ymm2, ymm0, ymm1
    vpcmpgtd xmm4, xmm0, xmm1
    vpcmpgtd ymm2, ymm0, ymm1
    vpcmpgtd ymm2, ymm0, ymmword ptr [rsp+r11*4+292]
    vpcmpgtd ymm2, ymm1, ymmword ptr [rsi+r11*4-96]
    vpcmpgtd ymm2, ymm1, ymmword ptr [rsi+r11*4]
    vpmaxsd xmm0, xmm0, xmm1
    vpmaxsd xmm1, xmm1, xmm13
    vpmaxsd ymm1, ymm1, ymm13
    vpmaxsd ymm1, ymm1, ymmword ptr [rsi+r11*4-96]
    vpmaxsd ymm2, ymm0, ymm1
    vpmaxsd ymm4, ymm4, ymmword ptr [rsi+r11*4]
    vpminsd xmm3, xmm0, xmm1
    vpminsd xmm3, xmm3, xmm13
    vpminsd ymm3, ymm3, ymm13
    vpminsd ymm4, ymm0, ymm3
    vpminub ymm3, ymm1, ymmword ptr [rbx+r11-96]
    vpminub ymm3, ymm1, ymmword ptr [rbx+r11]
    vpminub ymm3, ymm3, ymm2
    vpmulld ymm1, ymm0, ymm0
    vpmulld ymm4, ymm2, ymmword ptr [r8+r11*4]
    vpor xmm3, xmm3, xmm13
    vpor ymm3, ymm3, ymm13
    vpor ymm3, ymm3, ymm2
    vpsadbw ymm15, ymm15, ymm3
    vpsadbw ymm15, ymm15, ymmword ptr [rcx+r11-96]
    vpsadbw ymm15, ymm15, ymmword ptr [rcx+r11]
    vpshufd xmm13, xmm3, 177
    vpshufd xmm13, xmm3, 78
    vpshufd xmm13, xmm8, 177
    vpshufd xmm13, xmm8, 78
    vpslld ymm1, ymm0, 5
    vpsrad ymm1, ymm0, 16
    vpsrlq xmm3, xmm0, 52
    vpsubb ymm5, ymm2, ymm4
    vpsubd xmm2, xmm2, xmm4
    vpsubd ymm2, ymm0, ymmword ptr [rbx+r11*4-96]
    vpsubd ymm2, ymm0, ymmword ptr [rbx+r11*4]
    vpsubd ymm3, ymm1, ymm2
    vpsubusb ymm3, ymm0, ymm1
    vpsubusb ymm3, ymm1, ymmword ptr [rbx+r11-96]
    vpsubusb ymm3, ymm1, ymmword ptr [rbx+r11]
    vpxor xmm0, xmm0, xmm0
    vpxor xmm15, xmm15, xmm15
    vpxor ymm1, ymm0, ymm15
    vpxor ymm3, ymm3, ymm3
    vsubpd xmm0, xmm11, xmm2
    vsubpd xmm1, xmm12, xmm13
    vsubpd xmm11, xmm1, xmm3
    vsubpd xmm11, xmm2, xmm12
    vsubpd xmm4, xmm3, xmmword ptr [numbers]
    vsubpd xmm5, xmm3, xmm1
    vsubsd xmm0, xmm2, xmm1
    vsubsd xmm0, xmm6, qword ptr [r10+rcx*8]
    vsubsd xmm0, xmm9, xmm6
    vsubsd xmm1, xmm0, xmm9
    vsubsd xmm1, xmm13, xmm13
    vsubsd xmm1, xmm4, qword ptr [rsp+64]
    vsubsd xmm1, xmm8, qword ptr [rsp+192]
    vsubsd xmm2, xmm1, qword ptr [rsp+312]
    vsubsd xmm3, xmm0, qword ptr [numbers]
    vsubsd xmm3, xmm11, qword ptr [r13+rdx]
    vsubsd xmm8, xmm0, xmm8
    vsubsd xmm9, xmm2, xmm3
    vsubsd xmm9, xmm8, xmm10
    vzeroupper
    vaddpd ymm1, ymm2, ymm3
    vaddpd ymm9, ymm2, ymm3
    vaddpd ymm1, ymm10, ymm3
    vaddpd ymm1, ymm2, ymm11
    vaddpd ymm12, ymm13, ymm14
    vaddpd ymm0, ymm15, ymm15
    vaddpd ymm0, ymm1, ymmword ptr [rax]
    vaddpd ymm3, ymm6, ymmword ptr [rsp+32]
    vaddpd ymm6, ymm11, ymmword ptr [rsp+160]
    vaddpd ymm9, ymm0, ymmword ptr [rbp-128]
    vaddpd ymm12, ymm5, ymmword ptr [r12-96]
    vaddpd ymm15, ymm10, ymmword ptr [r13+64]
    vaddpd ymm2, ymm15, ymmword ptr [rbx+128]
    vaddpd ymm5, ymm4, ymmword ptr [r9-160]
    vaddpd xmm1, xmm2, xmm3
    vaddpd xmm9, xmm2, xmm3
    vaddpd xmm1, xmm10, xmm3
    vaddpd xmm1, xmm2, xmm11
    vaddpd xmm12, xmm13, xmm14
    vaddpd xmm0, xmm15, xmm15
    vsubpd ymm1, ymm2, ymm3
    vsubpd ymm9, ymm2, ymm3
    vsubpd ymm1, ymm10, ymm3
    vsubpd ymm1, ymm2, ymm11
    vsubpd ymm12, ymm13, ymm14
    vsubpd ymm0, ymm15, ymm15
    vsubpd ymm0, ymm1, ymmword ptr [rax]
    vsubpd ymm3, ymm6, ymmword ptr [rsp+32]
    vsubpd ymm6, ymm11, ymmword ptr [rsp+160]
    vsubpd ymm9, ymm0, ymmword ptr [rbp-128]
    vsubpd ymm12, ymm5, ymmword ptr [r12-96]
    vsubpd ymm15, ymm10, ymmword ptr [r13+64]
    vsubpd ymm2, ymm15, ymmword ptr [rbx+128]
    vsubpd ymm5, ymm4, ymmword ptr [r9-160]
    vsubpd xmm1, xmm2, xmm3
    vsubpd xmm9, xmm2, xmm3
    vsubpd xmm1, xmm10, xmm3
    vsubpd xmm1, xmm2, xmm11
    vsubpd xmm12, xmm13, xmm14
    vsubpd xmm0, xmm15, xmm15
    vmulpd ymm1, ymm2, ymm3
    vmulpd ymm9, ymm2, ymm3
    vmulpd ymm1, ymm10, ymm3
    vmulpd ymm1, ymm2, ymm11
    vmulpd ymm12, ymm13, ymm14
    vmulpd ymm0, ymm15, ymm15
    vmulpd ymm0, ymm1, ymmword ptr [rax]
    vmulpd ymm3, ymm6, ymmword ptr [rsp+32]
    vmulpd ymm6, ymm11, ymmword ptr [rsp+160]
    vmulpd ymm9, ymm0, ymmword ptr [rbp-128]
    vmulpd ymm12, ymm5, ymmword ptr [r12-96]
    vmulpd ymm15, ymm10, ymmword ptr [r13+64]
    vmulpd ymm2, ymm15, ymmword ptr [rbx+128]
    vmulpd ymm5, ymm4, ymmword ptr [r9-160]
    vmulpd xmm1, xmm2, xmm3
    vmulpd xmm9, xmm2, xmm3
    vmulpd xmm1, xmm10, xmm3
    vmulpd xmm1, xmm2, xmm11
    vmulpd xmm12, xmm13, xmm14
    vmulpd xmm0, xmm15, xmm15
    vdivpd ymm1, ymm2, ymm3
    vdivpd ymm9, ymm2, ymm3
    vdivpd ymm1, ymm10, ymm3
    vdivpd ymm1, ymm2, ymm11
    vdivpd ymm12, ymm13, ymm14
    vdivpd ymm0, ymm15, ymm15
    vdivpd ymm0, ymm1, ymmword ptr [rax]
    vdivpd ymm3, ymm6, ymmword ptr [rsp+32]
    vdivpd ymm6, ymm11, ymmword ptr [rsp+160]
    vdivpd ymm9, ymm0, ymmword ptr [rbp-128]
    vdivpd ymm12, ymm5, ymmword ptr [r12-96]
    vdivpd ymm15, ymm10, ymmword ptr [r13+64]
    vdivpd ymm2, ymm15, ymmword ptr [rbx+128]
    vdivpd ymm5, ymm4, ymmword ptr [r9-160]
    vdivpd xmm1, xmm2, xmm3
    vdivpd xmm9, xmm2, xmm3
    vdivpd xmm1, xmm10, xmm3
    vdivpd xmm1, xmm2, xmm11
    vdivpd xmm12, xmm13, xmm14
    vdivpd xmm0, xmm15, xmm15
    vunpcklpd ymm1, ymm2, ymm3
    vunpcklpd ymm9, ymm2, ymm3
    vunpcklpd ymm1, ymm10, ymm3
    vunpcklpd ymm1, ymm2, ymm11
    vunpcklpd ymm12, ymm13, ymm14
    vunpcklpd ymm0, ymm15, ymm15
    vunpcklpd ymm0, ymm1, ymmword ptr [rax]
    vunpcklpd ymm3, ymm6, ymmword ptr [rsp+32]
    vunpcklpd ymm6, ymm11, ymmword ptr [rsp+160]
    vunpcklpd ymm9, ymm0, ymmword ptr [rbp-128]
    vunpcklpd ymm12, ymm5, ymmword ptr [r12-96]
    vunpcklpd ymm15, ymm10, ymmword ptr [r13+64]
    vunpcklpd ymm2, ymm15, ymmword ptr [rbx+128]
    vunpcklpd ymm5, ymm4, ymmword ptr [r9-160]
    vunpckhpd ymm1, ymm2, ymm3
    vunpckhpd ymm9, ymm2, ymm3
    vunpckhpd ymm1, ymm10, ymm3
    vunpckhpd ymm1, ymm2, ymm11
    vunpckhpd ymm12, ymm13, ymm14
    vunpckhpd ymm0, ymm15, ymm15
    vunpckhpd ymm0, ymm1, ymmword ptr [rax]
    vunpckhpd ymm3, ymm6, ymmword ptr [rsp+32]
    vunpckhpd ymm6, ymm11, ymmword ptr [rsp+160]
    vunpckhpd ymm9, ymm0, ymmword ptr [rbp-128]
    vunpckhpd ymm12, ymm5, ymmword ptr [r12-96]
    vunpckhpd ymm15, ymm10, ymmword ptr [r13+64]
    vunpckhpd ymm2, ymm15, ymmword ptr [rbx+128]
    vunpckhpd ymm5, ymm4, ymmword ptr [r9-160]
    vcmpeqpd ymm1, ymm2, ymm3
    vcmpeqpd ymm9, ymm2, ymm3
    vcmpeqpd ymm1, ymm10, ymm3
    vcmpeqpd ymm1, ymm2, ymm11
    vcmpeqpd ymm12, ymm13, ymm14
    vcmpeqpd ymm0, ymm15, ymm15
    vcmpeqpd xmm1, xmm2, xmm3
    vcmpeqpd xmm9, xmm2, xmm3
    vcmpeqpd xmm1, xmm10, xmm3
    vcmpeqpd xmm1, xmm2, xmm11
    vcmpeqpd xmm12, xmm13, xmm14
    vcmpeqpd xmm0, xmm15, xmm15
    vaddpd xmm0, xmm15, xmmword ptr [rax]
    vaddpd xmm1, xmm14, xmmword ptr [rsp+32]
    vaddpd xmm2, xmm13, xmmword ptr [rsp+160]
    vaddpd xmm3, xmm12, xmmword ptr [rbp-128]
    vaddpd xmm4, xmm11, xmmword ptr [r12-96]
    vaddpd xmm5, xmm10, xmmword ptr [r13+64]
    vaddpd xmm6, xmm9, xmmword ptr [rbx+128]
    vaddpd xmm7, xmm8, xmmword ptr [r9-160]
    vsqrtpd xmm1, xmm2
    vsqrtpd xmm9, xmm2
    vsqrtpd xmm1, xmm10
    vsqrtpd xmm12, xmm13
    vsqrtpd xmm0, xmm15
    vsqrtpd xmm0, xmmword ptr [rax]
    vsqrtpd xmm3, xmmword ptr [rsp+32]
    vsqrtpd xmm6, xmmword ptr [rsp+160]
    vsqrtpd xmm9, xmmword ptr [rbp-128]
    vsqrtpd xmm12, xmmword ptr [r12-96]
    vsqrtpd xmm15, xmmword ptr [r13+64]
    vsqrtpd xmm2, xmmword ptr [rbx+128]
    vsqrtpd xmm5, xmmword ptr [r9-160]
    vptest xmm1, xmm2
    vptest xmm9, xmm2
    vptest xmm1, xmm10
    vptest xmm12, xmm13
    vptest xmm0, xmm15
    vsqrtpd ymm1, ymm2
    vsqrtpd ymm9, ymm2
    vsqrtpd ymm1, ymm10
    vsqrtpd ymm12, ymm13
    vsqrtpd ymm0, ymm15
    vsqrtpd ymm0, ymmword ptr [rax]
    vsqrtpd ymm3, ymmword ptr [rsp+32]
    vsqrtpd ymm6, ymmword ptr [rsp+160]
    vsqrtpd ymm9, ymmword ptr [rbp-128]
    vsqrtpd ymm12, ymmword ptr [r12-96]
    vsqrtpd ymm15, ymmword ptr [r13+64]
    vsqrtpd ymm2, ymmword ptr [rbx+128]
    vsqrtpd ymm5, ymmword ptr [r9-160]
    vptest ymm1, ymm2
    vptest ymm9, ymm2
    vptest ymm1, ymm10
    vptest ymm12, ymm13
    vptest ymm0, ymm15
    vinsertf128 ymm1, ymm2, xmm3, 1
    vinsertf128 ymm9, ymm2, xmm3, 1
    vinsertf128 ymm1, ymm10, xmm3, 1
    vinsertf128 ymm1, ymm2, xmm11, 1
    vinsertf128 ymm12, ymm13, xmm14, 1
    vinsertf128 ymm0, ymm15, xmm15, 1
    vperm2f128 ymm1, ymm2, ymm3, 49
    vperm2f128 ymm9, ymm2, ymm3, 49
    vperm2f128 ymm1, ymm10, ymm3, 49
    vperm2f128 ymm1, ymm2, ymm11, 49
    vperm2f128 ymm12, ymm13, ymm14, 49
    vperm2f128 ymm0, ymm15, ymm15, 49
    vextractf128 xmm1, ymm2, 1
    vextractf128 xmm9, ymm2, 1
    vextractf128 xmm1, ymm10, 1
    vextractf128 xmm12, ymm13, 1
    vextractf128 xmm0, ymm15, 1
    vpermpd ymm1, ymm2, 0
    vpermpd ymm9, ymm2, 85
    vpermpd ymm1, ymm10, 170
    vpermpd ymm1, ymm2, 255
    vpermpd ymm12, ymm13, 85
    vpermpd ymm0, ymm15, 0
    vbroadcastsd ymm0, qword ptr [rax]
    vbroadcastsd ymm3, qword ptr [rsp+32]
    vbroadcastsd ymm6, qword ptr [rsp+160]
    vbroadcastsd ymm9, qword ptr [rbp-128]
    vbroadcastsd ymm12, qword ptr [r12-96]
    vbroadcastsd ymm15, qword ptr [r13+64]
    vbroadcastsd ymm2, qword ptr [rbx+128]
    vbroadcastsd ymm5, qword ptr [r9-160]
    vmovapd ymm1, ymm2
    vmovapd ymm9, ymm2
    vmovapd ymm1, ymm10
    vmovapd ymm12, ymm13
    vmovapd ymm0, ymm15
    vmovupd xmm0, xmmword ptr [rax]
    vmovupd xmm3, xmmword ptr [rsp+32]
    vmovupd xmm6, xmmword ptr [rsp+160]
    vmovupd xmm9, xmmword ptr [rbp-128]
    vmovupd xmm12, xmmword ptr [r12-96]
    vmovupd xmm15, xmmword ptr [r13+64]
    vmovupd xmm2, xmmword ptr [rbx+128]
    vmovupd xmm5, xmmword ptr [r9-160]
    vmovupd xmmword ptr [rax], xmm0
    vmovupd xmmword ptr [rsp+32], xmm5
    vmovupd xmmword ptr [rsp+160], xmm10
    vmovupd xmmword ptr [rbp-128], xmm15
    vmovupd xmmword ptr [r12-96], xmm4
    vmovupd xmmword ptr [r13+64], xmm9
    vmovupd xmmword ptr [rbx+128], xmm14
    vmovupd xmmword ptr [r9-160], xmm3
    vmovupd ymm0, ymmword ptr [rax]
    vmovupd ymm3, ymmword ptr [rsp+32]
    vmovupd ymm6, ymmword ptr [rsp+160]
    vmovupd ymm9, ymmword ptr [rbp-128]
    vmovupd ymm12, ymmword ptr [r12-96]
    vmovupd ymm15, ymmword ptr [r13+64]
    vmovupd ymm2, ymmword ptr [rbx+128]
    vmovupd ymm5, ymmword ptr [r9-160]
    vmovupd ymmword ptr [rax], ymm0
    vmovupd ymmword ptr [rsp+32], ymm5
    vmovupd ymmword ptr [rsp+160], ymm10
    vmovupd ymmword ptr [rbp-128], ymm15
    vmovupd ymmword ptr [r12-96], ymm4
    vmovupd ymmword ptr [r13+64], ymm9
    vmovupd ymmword ptr [rbx+128], ymm14
    vmovupd ymmword ptr [r9-160], ymm3
    vmovsd xmm0, qword ptr [rax]
    vmovsd xmm3, qword ptr [rsp+32]
    vmovsd xmm6, qword ptr [rsp+160]
    vmovsd xmm9, qword ptr [rbp-128]
    vmovsd xmm12, qword ptr [r12-96]
    vmovsd xmm15, qword ptr [r13+64]
    vmovsd xmm2, qword ptr [rbx+128]
    vmovsd xmm5, qword ptr [r9-160]
    vmovsd qword ptr [rax], xmm0
    vmovsd qword ptr [rsp+32], xmm5
    vmovsd qword ptr [rsp+160], xmm10
    vmovsd qword ptr [rbp-128], xmm15
    vmovsd qword ptr [r12-96], xmm4
    vmovsd qword ptr [r13+64], xmm9
    vmovsd qword ptr [rbx+128], xmm14
    vmovsd qword ptr [r9-160], xmm3
    vxorpd xmm1, xmm2, xmm3
    vxorpd xmm9, xmm2, xmm3
    vxorpd xmm1, xmm10, xmm3
    vxorpd xmm1, xmm2, xmm11
    vxorpd xmm12, xmm13, xmm14
    vxorpd xmm0, xmm15, xmm15
    vorpd xmm1, xmm2, xmm3
    vorpd xmm9, xmm2, xmm3
    vorpd xmm1, xmm10, xmm3
    vorpd xmm1, xmm2, xmm11
    vorpd xmm12, xmm13, xmm14
    vorpd xmm0, xmm15, xmm15
    xchg dword ptr [rcx], eax
    xchg dword ptr [rcx], edx
    xchg r9, rdx
    xchg rax, r11
    xchg rcx, r8
    xchg rcx, rdx
    xchg rdx, rax
    xor eax, -2147483648
    xor eax, -36
    xor eax, dword ptr [r12]
    xor eax, dword ptr [r13]
    xor eax, dword ptr [r9+rdx*4]
    xor eax, dword ptr [rcx+4]
    xor eax, dword ptr [rdi+rdx*4]
    xor eax, dword ptr [rdi]
    xor eax, dword ptr [rsp+3216]
    xor eax, dword ptr [rsp+40]
    xor eax, eax
    xor eax, ecx
    xor eax, r9d
    xor ebp, 1073741823
    xor ebp, ebp
    xor ebx, r12d
    xor ecx, dword ptr [r10+rax*4]
    xor ecx, dword ptr [r13+8]
    xor ecx, dword ptr [r9+8]
    xor ecx, dword ptr [rax+rsi*4]
    xor ecx, dword ptr [rbp+rax*4]
    xor ecx, dword ptr [rdx+4]
    xor ecx, dword ptr [rdx]
    xor ecx, dword ptr [rsp+144]
    xor ecx, dword ptr [rsp+rax*4+176]
    xor ecx, dword ptr [rsp+rax*4]
    xor edx, 90
    xor edx, dword ptr [r9+rcx*8]
    xor edx, dword ptr [rsp+32]
    xor edx, dword ptr [rsp]
    xor esi, 1
    xor esi, eax
    xor r10, rax
    xor r10d, 5
    xor r10d, dword ptr [rcx+rax*4]
    xor r10d, dword ptr [rsp+120]
    xor r12, r9
    xor r12d, 1073741823
    xor r12d, dword ptr [r9+rax*4]
    xor r12d, eax
    xor r12d, r12d
    xor r13, rdx
    xor r14d, dword ptr [rsp+1128]
    xor r8d, 1
    xor r8d, dword ptr [rdx]
    xor r8d, esi
    xor r9, qword ptr [rdi]
    xor r9d, dword ptr [rbp]
    xor rax, 1
    xor rax, qword ptr [r12]
    xor rax, qword ptr [r13]
    xor rax, qword ptr [rcx]
    xor rax, qword ptr [rdi+rcx*8]
    xor rax, qword ptr [rsp+1952]
    xor rax, r10
    xor rax, rdx
    xor rbx, qword ptr [text]
    xor rbx, rax
    xor rbx, rdx
    xor rcx, -1
    xor rcx, qword ptr [rbp+rax*8]
    xor rcx, qword ptr [rsp+160]
    xor rdx, qword ptr [rbx]
    xor rdx, r12
    xor rsi, qword ptr [r9]
    xor rsi, qword ptr [rdi+rcx*8]
    xorps xmm0, xmm0
    xorps xmm0, xmm15
    xorps xmm1, xmmword ptr [room]
    xorps xmm15, xmm15
    xorps xmm8, xmmword ptr [second]
    xorps xmm9, xmm3
__trap::
    ud2
first endp

second proc
    align 16
last::
    jmp last
    db 1, 2, 3
    align 8
    call first
    ret
second endp

end
