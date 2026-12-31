
array_typedef_pointer_casts.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rdx # <addr>
               	leaq	0xc(%rdx), %rax
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rax, %rcx
               	jne	<addr>
               	cmpq	%rax, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rsi # <addr>
               	cmpq	%rax, 0x8(%rsi)
               	jne	<addr>
               	cmpq	%rdx, (%rsi)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0x6, 0x8(%rcx)
               	jne	<addr>
               	movq	(%rsi), %rax
               	cmpl	$0x2, 0x4(%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	leaq	0xc(%rcx), %rax
               	subq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movl	$0x3, %edx
               	cmpq	$0xc, %rax
               	movq	%rdx, %rax
               	cmoveq	%rcx, %rax
               	retq
