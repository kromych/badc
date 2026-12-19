
address_constant_array_strides.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rdx
               	cmpq	%rdx, %rcx
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x20(%rcx), %rsi
               	cmpq	%rsi, %rdx
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	leaq	0x30(%rcx), %rsi
               	cmpq	%rsi, %rdx
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	leaq	0x14(%rdx), %rdi
               	cmpq	%rdi, %rsi
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	<rip>, %rsi # <addr>
               	addq	$0x28, %rdx
               	cmpq	%rdx, %rsi
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	cmpb	$0x62, -0x3(%rdx)
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	cmpb	$0x65, (%rdx)
               	jne	<addr>
               	cmpb	$0x68, 0x3(%rdx)
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	cmpb	$0x61, (%rdx)
               	jne	<addr>
               	movq	<rip>, %rdx # <addr>
               	cmpb	$0x62, (%rdx)
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	addq	$0xc, %rax
               	cmpq	%rax, %rdx
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x10, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	cmpq	$0x28, <rip> # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	cmpq	$0x14, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	xorl	%eax, %eax
               	retq
