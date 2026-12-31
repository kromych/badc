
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
               	leaq	0x4(%rax), %rdx
               	cmpq	%rdx, %rcx
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpq	%rax, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	movq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	0x20(%rsi), %rdx
               	cmpq	%rdx, %rcx
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x40(%rcx), %rdi
               	cmpq	%rdi, %rdx
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	movq	%rdx, %rdi
               	subq	%rcx, %rdi
               	cmpq	$0x40, %rdi
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	cmpq	%rdx, <rip> # <addr>
               	jne	<addr>
               	cmpq	%rdx, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rdi # <addr>
               	subq	%rdi, %rdx
               	cmpq	$0x10, %rdx
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	subq	%rsi, %rdx
               	cmpq	$0x30, %rdx
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	movq	%rdx, %r8
               	subq	%rcx, %r8
               	cmpq	$0x1, %r8
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	cmpq	%rdx, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	cmpq	%rdx, <rip> # <addr>
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	cmpq	%rdx, <rip> # <addr>
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	movq	%rcx, %r8
               	subq	<rip>, %r8 # <addr>
               	cmpq	$0x1, %r8
               	je	<addr>
               	movl	$0x12, %eax
               	retq
               	movq	%rcx, %r8
               	subq	<rip>, %r8 # <addr>
               	cmpq	$0x10, %r8
               	je	<addr>
               	movl	$0x13, %eax
               	retq
               	subq	<rip>, %rdi # <addr>
               	cmpq	$0x4, %rdi
               	je	<addr>
               	movl	$0x14, %eax
               	retq
               	subq	<rip>, %rax # <addr>
               	cmpq	$0x8, %rax
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	addq	$0x18, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	cmpq	%rsi, <rip> # <addr>
               	je	<addr>
               	movl	$0x17, %eax
               	retq
               	xorl	%eax, %eax
               	retq
