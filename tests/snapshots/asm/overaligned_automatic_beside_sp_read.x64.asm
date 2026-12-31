
overaligned_automatic_beside_sp_read.x64:	file format elf64-x86-64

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

<touch>:
               	movb	$0xa, (%rdi)
               	movl	<rip>, %eax # <addr>
               	addl	$0xa, %eax
               	movl	%eax, <rip> # <addr>
               	retq

<reads_sp>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movq	%rsp, %rax
               	movq	%rax, -0x8(%rbp)
               	xorl	%ebx, %ebx
               	xorl	%r12d, %r12d
               	xorl	%r13d, %r13d
               	xorl	%r14d, %r14d
               	xorl	%r15d, %r15d
               	leaq	(%rsp), %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	leaq	(%rsp), %rcx
               	movq	-0x8(%rbp), %rdx
               	movl	%ecx, %eax
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpb	$0x3, 0x3f(%rsp)
               	setne	%sil
               	movzbq	%sil, %rsi
               	shll	%esi
               	orl	%esi, %eax
               	movl	$0x1, %esi
               	movq	%rcx, %rdi
               	subq	%rdx, %rdi
               	cmpq	$0x1000, %rdi           # imm = 0x1000
               	seta	%dil
               	movzbq	%dil, %rdi
               	cmpq	%rdx, %rcx
               	movq	%rdi, %rcx
               	cmovbq	%rsi, %rcx
               	shll	$0x2, %ecx
               	orl	%ecx, %eax
               	leaq	-0x40(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<reads_sp_inlined>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	xorl	%ebx, %ebx
               	xorl	%r12d, %r12d
               	xorl	%r13d, %r13d
               	xorl	%r14d, %r14d
               	xorl	%r15d, %r15d
               	movq	%rsp, %rax
               	movq	%rax, -0x8(%rbp)
               	movq	-0x8(%rbp), %rbx
               	leaq	(%rsp), %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	leaq	(%rsp), %rcx
               	movl	%ecx, %eax
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpb	$0x3, 0x3f(%rsp)
               	setne	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %eax
               	movl	$0x1, %edx
               	movq	%rcx, %rsi
               	subq	%rbx, %rsi
               	cmpq	$0x1000, %rsi           # imm = 0x1000
               	seta	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rbx, %rcx
               	movq	%rsi, %rcx
               	cmovbq	%rdx, %rcx
               	shll	$0x2, %ecx
               	orl	%ecx, %eax
               	leaq	-0x40(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rax
               	movl	$0xa, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0xa, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
