
static_initializer_address_casts.x64:	file format elf64-x86-64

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

<f>:
               	movl	$0x1, %eax
               	retq

<main>:
               	leaq	<rip>, %rax # <addr>
               	cmpq	%rax, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rax, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rax, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rax, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rax, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	leaq	-<rip>, %rcx # <addr>
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	cmpq	%rcx, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	leaq	0x4(%rdx), %rdi
               	cmpq	%rdi, %rsi
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	addq	$0x4, %rdi
               	cmpq	%rdi, %rsi
               	jne	<addr>
               	cmpq	%rdx, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpq	$0x4, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	addq	$0x8, %rdi
               	cmpq	%rdi, %rsi
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	0x8(%rdx), %rdi
               	cmpq	%rdi, %rsi
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpq	%rax, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rcx, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rax, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpq	%rax, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rcx, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rdx, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpq	%rax, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rax, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	xorl	%eax, %eax
               	retq
