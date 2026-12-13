
long_double_leaf_sp_asm_borrow.x64:	file format elf64-x86-64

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

<narrow>:
               	pushq	%rax
               	subq	$0x10, %rsp
               	leaq	<rip>, %r9 # <addr>
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	addq	$0x10, %rsp
               	popq	%r11
               	retq

<widen>:
               	subq	$0x18, %rsp
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	(%rsp)
               	movq	(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	movq	0x8(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq

<narrows>:
               	subq	$0x88, %rsp
               	xorl	%eax, %eax
               	leaq	(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	addq	%rdx, %rcx
               	leaq	0xb(%rax), %rdx
               	movq	%rdx, (%rcx)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	callq	<addr>
               	movsd	%xmm0, <rip> # <addr>
               	leaq	(%rsp), %rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	addq	%rdx, %rsi
               	movq	(%rsi), %rsi
               	addq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	addq	$0x88, %rsp
               	retq

<widens>:
               	subq	$0x88, %rsp
               	xorl	%eax, %eax
               	leaq	(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	addq	%rdx, %rcx
               	leaq	0xb(%rax), %rdx
               	movq	%rdx, (%rcx)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	callq	<addr>
               	leaq	(%rsp), %rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	addq	%rdx, %rsi
               	movq	(%rsi), %rsi
               	addq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	addq	$0x88, %rsp
               	retq

<main>:
               	subq	$0x18, %rsp
               	subq	$0x20, %rsp
               	callq	<addr>
               	cmpq	$0x128, %rax            # imm = 0x128
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	addq	$0x18, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	callq	<addr>
               	cmpq	$0x128, %rax            # imm = 0x128
               	jne	<addr>
               	leaq	<rip>, %r9 # <addr>
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x6000000000000000, %rcx # imm = 0xA000000000000000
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
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2a, %eax
               	addq	$0x20, %rsp
               	addq	$0x18, %rsp
               	retq
