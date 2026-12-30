
ssa_fp_compare_nan.x64:	file format elf64-x86-64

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
               	pushq	%rax
               	xorps	%xmm1, %xmm1
               	vdivsd	%xmm1, %xmm1, %xmm0
               	comisd	%xmm0, %xmm1
               	seta	%al
               	movzbq	%al, %rax
               	movq	%rax, %rcx
               	orq	$0x2, %rcx
               	comisd	%xmm1, %xmm0
               	cmovaq	%rcx, %rax
               	movq	%rax, %rcx
               	orq	$0x4, %rcx
               	comisd	%xmm0, %xmm1
               	cmovaeq	%rcx, %rax
               	movq	%rax, %rcx
               	orq	$0x8, %rcx
               	comisd	%xmm1, %xmm0
               	cmovaeq	%rcx, %rax
               	movq	%rax, %rcx
               	orq	$0x10, %rcx
               	ucomisd	%xmm1, %xmm0
               	movq	%rcx, %r10
               	cmovpq	%rax, %r10
               	cmoveq	%r10, %rax
               	ucomisd	%xmm1, %xmm0
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	movq	%rax, %rdx
               	orq	$0x20, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rdx, %rax
               	movq	%rax, %rcx
               	orq	$0x40, %rcx
               	comisd	%xmm0, %xmm0
               	cmovaq	%rcx, %rax
               	movq	%rax, %rsi
               	orq	$0x80, %rsi
               	ucomisd	%xmm0, %xmm0
               	cmovneq	%rax, %rsi
               	cmovpq	%rax, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
