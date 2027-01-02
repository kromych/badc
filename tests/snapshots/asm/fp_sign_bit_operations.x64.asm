
fp_sign_bit_operations.x64:	file format elf64-x86-64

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

<bitsf>:
               	subq	$0x18, %rsp
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq

<off>:
               	subq	$0x18, %rsp
               	movl	%edi, 0x8(%rsp)
               	movss	0x8(%rsp), %xmm0
               	addq	$0x18, %rsp
               	retq

<absd>:
               	vandpd	<rip>, %xmm0, %xmm0 # <addr>
               	retq

<negd>:
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	retq

<nabsd>:
               	vandpd	<rip>, %xmm0, %xmm0 # <addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	retq

<absf>:
               	vandpd	<rip>, %xmm0, %xmm0 # <addr>
               	retq

<negf>:
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	retq

<sum_abs>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	cmpl	$0x8, %esi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	xorl	%ecx, %ecx
               	vxorps	%xmm0, %xmm0, %xmm0
               	leaq	(%rdi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpand	<rip>, %ymm1, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm1 # <addr>
               	vsubpd	%ymm1, %ymm2, %ymm1
               	vextracti128	$0x1, %ymm1, %xmm2
               	vpermilpd	$0x1, %xmm2, %xmm3 # xmm3 = xmm2[1,0]
               	vpermilpd	$0x1, %xmm1, %xmm4 # xmm4 = xmm1[1,0]
               	vzeroupper
               	vaddsd	%xmm1, %xmm0, %xmm0
               	vaddsd	%xmm4, %xmm0, %xmm0
               	vaddsd	%xmm2, %xmm0, %xmm0
               	vaddsd	%xmm3, %xmm0, %xmm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	cmpl	%esi, %eax
               	jge	<addr>
               	vmovq	(%rdi,%rax,8), %xmm1
               	vandpd	<rip>, %xmm1, %xmm2 # <addr>
               	vxorpd	<rip>, %xmm1, %xmm1 # <addr>
               	vsubsd	%xmm1, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm0, %xmm0
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	retq
               	vxorps	%xmm0, %xmm0, %xmm0
               	jmp	<addr>

<main>:
               	subq	$0x218, %rsp            # imm = 0x218
               	pushq	%rbp
               	pushq	%rbx
               	movabsq	$-0x8000000000000000, %rbp # imm = 0x8000000000000000
               	xorl	%ebx, %ebx
               	leaq	<rip>, %rax # <addr>
               	vmovq	(%rax,%rbx,8), %xmm0
               	callq	<addr>
               	movq	%xmm0, %rcx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rdx
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%r11, %rdx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vmovq	(%rax,%rbx,8), %xmm0
               	callq	<addr>
               	movq	%xmm0, %rdx
               	leaq	<rip>, %rax # <addr>
               	movq	%rbp, %rcx
               	xorq	(%rax,%rbx,8), %rcx
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	vmovq	(%rax,%rbx,8), %xmm0
               	callq	<addr>
               	movq	%xmm0, %rcx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	orq	%rbp, %rax
               	cmpq	%rax, %rcx
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0xa, %ebx
               	jb	<addr>
               	xorl	%ebx, %ebx
               	leaq	<rip>, %rbp # <addr>
               	movl	(%rbp,%rbx,4), %edi
               	callq	<addr>
               	nopl	(%rax,%rax)
               	callq	<addr>
               	callq	<addr>
               	movl	(%rbp,%rbx,4), %edi
               	movl	%edi, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	%ecx, %eax
               	jne	<addr>
               	nop
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	movl	%cs:(%rbp,%rbx,4), %ecx
               	xorl	$0x80000000, %ecx       # imm = 0x80000000
               	cmpl	%ecx, %eax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0x8, %ebx
               	jb	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	mulsd	%xmm1, %xmm0
               	movsd	%xmm0, 0x20(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x40, %eax
               	jge	<addr>
               	leaq	0x20(%rsp), %rcx
               	testb	$0x1, %al
               	je	<addr>
               	movabsq	$-0x4020000000000000, %r11 # imm = 0xBFE0000000000000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	movabsq	$0x3fd0000000000000, %r11 # imm = 0x3FD0000000000000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	xorl	%eax, %eax
               	xorps	%xmm1, %xmm1
               	jmp	<addr>
               	xorps	%xmm3, %xmm3
               	cvtsi2sd	%rax, %xmm3
               	vfmadd231sd	%xmm3, %xmm2, %xmm0 # xmm0 = (xmm2 * xmm3) + xmm0
               	addsd	%xmm0, %xmm1
               	incq	%rax
               	cmpl	$0x40, %eax
               	jge	<addr>
               	movq	%rax, %rcx
               	andq	$0x1, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0 # <addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$-0x4020000000000000, %r11 # imm = 0xBFE0000000000000
               	movq	%r11, %xmm2
               	jmp	<addr>
               	movabsq	$0x3fd0000000000000, %r11 # imm = 0x3FD0000000000000
               	movq	%r11, %xmm2
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	movsd	%xmm1, 0x18(%rsp)
               	leaq	0x20(%rsp), %rdi
               	movl	$0x40, %esi
               	callq	<addr>
               	movsd	0x18(%rsp), %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x218, %rsp            # imm = 0x218
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x218, %rsp            # imm = 0x218
               	retq
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x218, %rsp            # imm = 0x218
               	retq
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x218, %rsp            # imm = 0x218
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x218, %rsp            # imm = 0x218
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x218, %rsp            # imm = 0x218
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x218, %rsp            # imm = 0x218
               	retq
