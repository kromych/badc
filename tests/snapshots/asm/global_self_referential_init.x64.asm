
global_self_referential_init.x64:	file format elf64-x86-64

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

<drop>:
               	movl	%edi, %eax
               	negl	%eax
               	retq

<main>:
               	pushq	%rax
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rcx
               	cmpq	%rcx, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	cmpq	%rcx, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	leaq	0x30(%rax), %rcx
               	cmpq	%rcx, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	movq	<rip>, %rcx # <addr>
               	leaq	0x50(%rax), %rdx
               	cmpq	%rdx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	cmpq	%rdx, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	subq	%rax, %rcx
               	addq	%rcx, %rax
               	cmpl	$0x7, (%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	movl	$0x3, %edi
               	callq	*<rip> # <addr>
               	cmpl	$-0x3, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	cmpl	$-0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
