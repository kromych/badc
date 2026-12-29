
addr_compare_disjoint_blocks.x64:	file format elf64-x86-64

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
               	subq	$0x28, %rsp
               	movl	<rip>, %eax # <addr>
               	movl	%eax, 0x8(%rsp)
               	leaq	0x8(%rsp), %rcx
               	leaq	0x18(%rsp), %rdx
               	cmpq	%rcx, %rdx
               	sete	%al
               	movzbq	%al, %rax
               	leal	(%rax,%rax,2), %eax
               	movb	%al, <rip> # <addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x1, %esi
               	cmpq	%rdx, %rcx
               	cmoveq	%rsi, %rax
               	leaq	0x1(%rax), %rsi
               	cmpq	%rdx, %rcx
               	cmoveq	%rsi, %rax
               	leaq	0x1(%rax), %rsi
               	cmpq	%rdx, %rcx
               	cmoveq	%rsi, %rax
               	leaq	0x1(%rax), %rsi
               	cmpq	%rdx, %rcx
               	cmoveq	%rsi, %rax
               	leaq	0x1(%rax), %rsi
               	cmpq	%rdx, %rcx
               	cmoveq	%rsi, %rax
               	leaq	0x1(%rax), %rsi
               	cmpq	%rdx, %rcx
               	cmoveq	%rsi, %rax
               	leaq	0x1(%rax), %rsi
               	cmpq	%rdx, %rcx
               	cmoveq	%rsi, %rax
               	leaq	0x1(%rax), %rsi
               	cmpq	%rdx, %rcx
               	cmoveq	%rsi, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x4, %eax
               	movl	%eax, 0x8(%rsp)
               	leaq	0x10(%rsp), %rsi
               	addq	$0x8, %rsi
               	cmpq	%rcx, %rsi
               	setne	%sil
               	movzbq	%sil, %rsi
               	cmpl	$0x1, %esi
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%esi, %esi
               	movb	%sil, 0x8(%rsp)
               	cmpq	%rcx, %rdx
               	setne	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0x1, %ecx
               	je	<addr>
               	addq	$0x28, %rsp
               	retq
               	movq	%rsi, %rax
               	addq	$0x28, %rsp
               	retq
