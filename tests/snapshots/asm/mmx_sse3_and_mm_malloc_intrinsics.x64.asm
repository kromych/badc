
mmx_sse3_and_mm_malloc_intrinsics.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<wait_on>:
               	movq	%rdi, %rax
               	xorl	%ecx, %ecx
               	xorl	%edx, %edx
               	monitor
               	xorl	%ecx, %ecx
               	xorl	%eax, %eax
               	mwait
               	retq

<main>:
               	subq	$0x28, %rsp
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, <rip> # <addr>
               	vmovq	<rip>, %xmm0
               	vpaddb	%xmm0, %xmm0, %xmm1
               	vmovq	%xmm1, %rax
               	movabsq	$-0x3737373737373738, %r11 # imm = 0xC8C8C8C8C8C8C8C8
               	cmpq	%r11, %rax
               	jne	<addr>
               	vpaddsb	%xmm0, %xmm0, %xmm1
               	vmovq	%xmm1, %rax
               	movabsq	$0x7f7f7f7f7f7f7f7f, %r11 # imm = 0x7F7F7F7F7F7F7F7F
               	cmpq	%r11, %rax
               	jne	<addr>
               	vmovq	<rip>, %xmm1
               	vpaddusb	%xmm0, %xmm1, %xmm1
               	vmovq	%xmm1, %rax
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x28, %rsp
               	retq
               	vmovq	<rip>, %xmm1
               	vmovq	<rip>, %xmm2
               	vpsubusw	%xmm2, %xmm1, %xmm1
               	vmovq	%xmm1, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vmovq	<rip>, %xmm1
               	vmovq	<rip>, %xmm2
               	vpsubsw	%xmm2, %xmm1, %xmm1
               	vmovq	%xmm1, %rax
               	movabsq	$-0x7fff7fff7fff8000, %r11 # imm = 0x8000800080008000
               	cmpq	%r11, %rax
               	jne	<addr>
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	vmovq	%xmm1, %xmm1            # xmm1 = xmm1[0],zero
               	vmovq	<rip>, %xmm2
               	vpaddusw	%xmm2, %xmm1, %xmm3
               	vmovq	%xmm3, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vmovq	<rip>, %xmm3
               	vpsubsb	%xmm0, %xmm3, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x7f7f7f7f7f7f7f80, %r11 # imm = 0x8080808080808080
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	vmovsd	<rip>, %xmm0
               	vmovsd	<rip>, %xmm3
               	vpmaddwd	%xmm3, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0x3500000011, %r11     # imm = 0x3500000011
               	cmpq	%r11, %rax
               	jne	<addr>
               	vmovq	<rip>, %xmm0
               	vpmaddwd	%xmm0, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$-0x7fffffff80000000, %r11 # imm = 0x8000000080000000
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	vmovq	<rip>, %xmm0
               	vmovq	<rip>, %xmm3
               	vpmulhw	%xmm3, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vmovq	<rip>, %xmm0
               	vpmullw	%xmm0, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0x5f905f905f905f90, %r11 # imm = 0x5F905F905F905F90
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	jmp	<addr>
               	vmovsd	<rip>, %xmm0
               	vmovsd	<rip>, %xmm3
               	vpcmpeqw	%xmm3, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0xffff0000ffff, %r11   # imm = 0xFFFF0000FFFF
               	cmpq	%r11, %rax
               	jne	<addr>
               	vmovsd	<rip>, %xmm0
               	vmovsd	<rip>, %xmm3
               	vpcmpgtd	%xmm3, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movl	$0xffffffff, %r11d      # imm = 0xFFFFFFFF
               	cmpq	%r11, %rax
               	jne	<addr>
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpcmpgtb	%xmm0, %xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x11, %eax
               	jmp	<addr>
               	vmovsd	<rip>, %xmm0
               	vpaddw	%xmm2, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	movabsq	$0x5000400030002, %r11  # imm = 0x5000400030002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x12, %eax
               	jmp	<addr>
               	emms
               	vmovdqu	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	vpbroadcastd	<rip>, %xmm2
               	vmovaps	%xmm0, %xmm3
               	vpermilps	$0x1, %xmm0, %xmm4 # xmm4 = xmm0[1,0,0,0]
               	vaddss	%xmm4, %xmm3, %xmm3
               	vpermilps	$0x2, %xmm0, %xmm4 # xmm4 = xmm0[2,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm5 # xmm5 = xmm0[3,0,0,0]
               	vaddss	%xmm5, %xmm4, %xmm4
               	vmovaps	%xmm1, %xmm5
               	vpermilps	$0x1, %xmm1, %xmm6 # xmm6 = xmm1[1,0,0,0]
               	vaddss	%xmm6, %xmm5, %xmm5
               	vpermilps	$0x2, %xmm1, %xmm6 # xmm6 = xmm1[2,0,0,0]
               	vpermilps	$0x3, %xmm1, %xmm7 # xmm7 = xmm1[3,0,0,0]
               	vaddss	%xmm7, %xmm6, %xmm6
               	vucomiss	<rip>, %xmm3
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm4, %xmm3
               	vucomiss	<rip>, %xmm3
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm5, %xmm3
               	vucomiss	<rip>, %xmm3
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm6, %xmm3
               	vucomiss	<rip>, %xmm3
               	jp	<addr>
               	je	<addr>
               	movl	$0x15, %eax
               	jmp	<addr>
               	vmovaps	%xmm0, %xmm3
               	vpermilps	$0x1, %xmm0, %xmm4 # xmm4 = xmm0[1,0,0,0]
               	vsubss	%xmm4, %xmm3, %xmm3
               	vpermilps	$0x2, %xmm0, %xmm4 # xmm4 = xmm0[2,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm5 # xmm5 = xmm0[3,0,0,0]
               	vsubss	%xmm5, %xmm4, %xmm4
               	vmovaps	%xmm1, %xmm5
               	vpermilps	$0x1, %xmm1, %xmm6 # xmm6 = xmm1[1,0,0,0]
               	vsubss	%xmm6, %xmm5, %xmm5
               	vpermilps	$0x2, %xmm1, %xmm6 # xmm6 = xmm1[2,0,0,0]
               	vpermilps	$0x3, %xmm1, %xmm1 # xmm1 = xmm1[3,0,0,0]
               	vsubss	%xmm1, %xmm6, %xmm6
               	vmovaps	%xmm3, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm4, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm5, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm6, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x16, %eax
               	jmp	<addr>
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm2, %xmm3
               	vsubss	%xmm3, %xmm1, %xmm1
               	vpermilps	$0x1, %xmm0, %xmm3 # xmm3 = xmm0[1,0,0,0]
               	vpermilps	$0x1, %xmm2, %xmm4 # xmm4 = xmm2[1,0,0,0]
               	vaddss	%xmm4, %xmm3, %xmm3
               	vpermilps	$0x2, %xmm0, %xmm4 # xmm4 = xmm0[2,0,0,0]
               	vpermilps	$0x2, %xmm2, %xmm5 # xmm5 = xmm2[2,0,0,0]
               	vsubss	%xmm5, %xmm4, %xmm4
               	vpermilps	$0x3, %xmm0, %xmm5 # xmm5 = xmm0[3,0,0,0]
               	vpermilps	$0x3, %xmm2, %xmm2 # xmm2 = xmm2[3,0,0,0]
               	vaddss	%xmm2, %xmm5, %xmm2
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm3, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm4, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm2, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x17, %eax
               	jmp	<addr>
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm2 # xmm2 = xmm0[3,0,0,0]
               	vmovaps	%xmm0, %xmm3
               	vpermilps	$0x2, %xmm0, %xmm0 # xmm0 = xmm0[2,0,0,0]
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm2, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm3, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x18, %eax
               	jmp	<addr>
               	vmovdqu	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm3
               	vsubsd	%xmm3, %xmm2, %xmm2
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vpermilpd	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0]
               	vaddsd	%xmm1, %xmm0, %xmm0
               	vmovaps	%xmm2, %xmm1
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x19, %eax
               	jmp	<addr>
               	vmovdqu	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	vmovapd	%xmm0, %xmm2
               	vpermilpd	$0x1, %xmm0, %xmm3 # xmm3 = xmm0[1,0]
               	vaddsd	%xmm3, %xmm2, %xmm2
               	vmovapd	%xmm1, %xmm3
               	vpermilpd	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0]
               	vaddsd	%xmm1, %xmm3, %xmm3
               	vmovdqu	<rip>, %xmm1
               	vmovapd	%xmm0, %xmm4
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vsubsd	%xmm0, %xmm4, %xmm4
               	vmovapd	%xmm1, %xmm0
               	vpermilpd	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0]
               	vsubsd	%xmm1, %xmm0, %xmm0
               	vmovaps	%xmm2, %xmm1
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm3, %xmm1
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm4, %xmm1
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1a, %eax
               	jmp	<addr>
               	vmovsd	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	vmovapd	%xmm1, %xmm2
               	vmovaps	%xmm0, %xmm3
               	vucomisd	%xmm0, %xmm3
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm0, %xmm3
               	vucomisd	%xmm0, %xmm3
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm2, %xmm0
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm1, %xmm0
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1b, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	movb	%al, 0x8(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x11, %eax
               	jl	<addr>
               	cmpl	$0x4030201, 0x9(%rsp)   # imm = 0x4030201
               	je	<addr>
               	movl	$0x1c, %eax
               	jmp	<addr>
               	leaq	0x18(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x18(%rsp), %edx
               	leaq	0x18(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x18(%rsp), %eax
               	andl	$-0x41, %eax
               	orl	$0x40, %eax
               	movl	%eax, 0x18(%rsp)
               	leaq	0x18(%rsp), %rax
               	ldmxcsr	(%rax)
               	leaq	0x18(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	0x18(%rsp), %ecx
               	andl	$0x40, %ecx
               	xorl	$0x40, %ecx
               	movl	%edx, 0x18(%rsp)
               	leaq	0x18(%rsp), %rax
               	ldmxcsr	(%rax)
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	0x18(%rsp), %rax
               	stmxcsr	(%rax)
               	cmpl	%edx, 0x18(%rsp)
               	je	<addr>
               	movl	$0x1d, %eax
               	jmp	<addr>
               	leaq	0x18(%rsp), %rdi
               	movl	$0x40, %esi
               	movl	$0x64, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x29, %eax
               	addq	$0x28, %rsp
               	retq
               	movq	0x18(%rsp), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	testb	$0x3f, %dl
               	jne	<addr>
               	movl	$0x60, %eax
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %esi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	leaq	(%rdx,%rcx), %rsi
               	vmovups	%ymm0, (%rsi)
               	vpaddb	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x60, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x64, %eax
               	jge	<addr>
               	movb	%al, (%rdx,%rax)
               	incq	%rax
               	cmpl	$0x64, %eax
               	jl	<addr>
               	movq	%rdx, %rdi
               	callq	<addr>
               	leaq	0x18(%rsp), %rdi
               	movl	$0x8, %esi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2a, %eax
               	jmp	<addr>
               	movq	0x18(%rsp), %rax
               	testq	%rax, %rax
               	je	<addr>
               	testb	$0x7, %al
               	jne	<addr>
               	movq	%rax, %rdi
               	callq	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
