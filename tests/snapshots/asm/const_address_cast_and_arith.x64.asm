
const_address_cast_and_arith.x64:	file format elf64-x86-64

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
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpq	%rax, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpq	%rax, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	<rip>, %rcx # <addr>
               	cmpl	$0xc8, (%rcx)
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	<rip>, %rcx # <addr>
               	cmpl	$0xc8, (%rcx)
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	movq	<rip>, %rcx # <addr>
               	addq	$0x4, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	0x20(%rsi), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x40(%rax), %rdx
               	cmpq	%rdx, %rcx
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	cmpq	$0x40, %rdx
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	cmpq	%rcx, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rcx, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	movq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	subq	%rdx, %rcx
               	cmpq	$0x10, %rcx
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	movq	<rip>, %rcx # <addr>
               	subq	%rsi, %rcx
               	cmpq	$0x30, %rcx
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rsi
               	subq	%rax, %rsi
               	cmpq	$0x1, %rsi
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	cmpq	%rcx, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	cmpq	%rcx, <rip> # <addr>
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	cmpq	%rcx, <rip> # <addr>
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	movq	%rax, %rsi
               	subq	<rip>, %rsi # <addr>
               	cmpq	$0x1, %rsi
               	je	<addr>
               	movl	$0x12, %eax
               	retq
               	subq	<rip>, %rax # <addr>
               	cmpq	$0x10, %rax
               	je	<addr>
               	movl	$0x13, %eax
               	retq
               	subq	<rip>, %rdx # <addr>
               	cmpq	$0x4, %rdx
               	je	<addr>
               	movl	$0x14, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	subq	<rip>, %rax # <addr>
               	cmpq	$0x8, %rax
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x18, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x17, %eax
               	retq
               	xorl	%eax, %eax
               	retq
