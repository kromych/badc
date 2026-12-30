
nested_block_decl_alignment.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	leaq	<rip>, %rax # <addr>
               	movl	$0x3, <rip> # <addr>
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	sete	%cl
               	movzbq	%cl, %rcx
               	leaq	<rip>, %rax # <addr>
               	movb	$0x5, <rip> # <addr>
               	andl	$0x7f, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	addq	%rax, %rcx
               	leaq	(%rsp), %rax
               	movb	$0x7, (%rsp)
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	addq	%rax, %rcx
               	leaq	(%rsp), %rax
               	movl	$0x9, (%rsp)
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	addq	%rcx, %rax
               	movl	$0x2a, %ecx
               	cmpl	$0x4, %eax
               	cmoveq	%rcx, %rax
               	leave
               	retq
