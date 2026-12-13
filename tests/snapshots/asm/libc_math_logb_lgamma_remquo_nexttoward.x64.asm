
libc_math_logb_lgamma_remquo_nexttoward.x64:	file format elf64-x86-64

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

<main>:
               	subq	$0x58, %rsp
               	subq	$0x20, %rsp
               	movl	$0x0, 0x68(%rsp)
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movss	<rip>, %xmm0
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0x4002, 0x28(%rsp)     # imm = 0x4002
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	movq	%rcx, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	movsd	%xmm0, 0x58(%rsp)
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	movsd	0x58(%rsp), %xmm14
               	vsubsd	%xmm0, %xmm14, %xmm1
               	vandpd	<rip>, %xmm1, %xmm0
               	comisd	<rip>, %xmm0
               	jbe	<addr>
               	movl	$0x3, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movss	<rip>, %xmm0
               	callq	<addr>
               	movsd	%xmm0, 0x58(%rsp)
               	movss	<rip>, %xmm0
               	callq	<addr>
               	movsd	0x58(%rsp), %xmm14
               	vsubss	%xmm0, %xmm14, %xmm1
               	vandpd	<rip>, %xmm1, %xmm0
               	comiss	<rip>, %xmm0
               	jbe	<addr>
               	movl	$0x4, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0x4001, 0x28(%rsp)     # imm = 0x4001
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0x40(%rsp)
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0x4001, 0x28(%rsp)     # imm = 0x4001
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x40(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fsub	%st(1), %st
               	fstp	%st(1)
               	fstpt	0x20(%rsp)
               	leaq	0x20(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x734333f690af7734, %rcx # imm = 0x8CBCCC096F5088CC
               	movq	%rcx, 0x20(%rsp)
               	movq	$0x3fd7, 0x28(%rsp)     # imm = 0x3FD7
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fcompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jle	<addr>
               	movl	$0x5, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	leaq	0x68(%rsp), %rdi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movslq	0x68(%rsp), %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	addl	%ecx, %eax
               	andl	$0x7, %eax
               	subl	%ecx, %eax
               	cmpl	$0x4, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movss	<rip>, %xmm0
               	movss	<rip>, %xmm1
               	leaq	0x68(%rsp), %rdi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movslq	0x68(%rsp), %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	addl	%ecx, %eax
               	andl	$0x7, %eax
               	subl	%ecx, %eax
               	cmpl	$-0x4, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x40(%rsp), %r9
               	movabsq	$-0x2000000000000000, %rax # imm = 0xE000000000000000
               	movq	%rax, 0x40(%rsp)
               	movq	$0x4001, 0x48(%rsp)     # imm = 0x4001
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	leaq	0x68(%rsp), %rdi
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x20(%rsp)
               	movq	$0xbfff, 0x28(%rsp)     # imm = 0xBFFF
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movslq	0x68(%rsp), %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	addl	%ecx, %eax
               	andl	$0x7, %eax
               	subl	%ecx, %eax
               	cmpl	$0x4, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	leaq	0x20(%rsp), %r9
               	movq	$0x0, 0x20(%rsp)
               	movq	$0x0, 0x28(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movss	<rip>, %xmm0
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movss	<rip>, %xmm0
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0xc000, 0x28(%rsp)     # imm = 0xC000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x40(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x40(%rsp)
               	movq	$0x3fff, 0x48(%rsp)     # imm = 0x3FFF
               	leaq	0x20(%rsp), %rcx
               	movq	%rax, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x20(%rsp)
               	movq	$0x3fff, 0x28(%rsp)     # imm = 0x3FFF
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fcompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x40(%rsp)
               	movq	$0x4000, 0x48(%rsp)     # imm = 0x4000
               	leaq	0x20(%rsp), %rcx
               	movq	%rax, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movq	<rip>, %rax # <addr>
               	callq	*%rax
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movss	<rip>, %xmm0
               	movq	<rip>, %rax # <addr>
               	callq	*%rax
               	movsd	%xmm0, 0x58(%rsp)
               	movss	<rip>, %xmm0
               	callq	<addr>
               	movsd	0x58(%rsp), %xmm14
               	vsubss	%xmm0, %xmm14, %xmm1
               	vandpd	<rip>, %xmm1, %xmm0
               	comiss	<rip>, %xmm0
               	jbe	<addr>
               	movl	$0xe, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x40(%rsp), %r9
               	movabsq	$-0x7000000000000000, %rax # imm = 0x9000000000000000
               	movq	%rax, 0x40(%rsp)
               	movq	$0x4002, 0x48(%rsp)     # imm = 0x4002
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x20(%rsp)
               	movq	$0x4001, 0x28(%rsp)     # imm = 0x4001
               	movq	<rip>, %rcx # <addr>
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	leaq	0x68(%rsp), %rdi
               	callq	*%rcx
               	fstpt	0x30(%rsp)
               	leaq	0x30(%rsp), %r9
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, 0x20(%rsp)
               	movq	$0x3fff, 0x28(%rsp)     # imm = 0x3FFF
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movslq	0x68(%rsp), %rax
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	addl	%ecx, %eax
               	andl	$0x7, %eax
               	subl	%ecx, %eax
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	leaq	0x20(%rsp), %r9
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0x4002, 0x28(%rsp)     # imm = 0x4002
               	movq	<rip>, %rax # <addr>
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	*%rax
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
