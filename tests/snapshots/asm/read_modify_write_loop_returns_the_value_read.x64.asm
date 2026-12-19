
read_modify_write_loop_returns_the_value_read.x64:	file format elf64-x86-64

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

<bump_until>:
               	movq	(%rdi), %rax
               	leaq	0x1(%rax), %rcx
               	cmpq	%rsi, %rax
               	jge	<addr>
               	movq	%rcx, %rax
               	leaq	0x1(%rax), %rcx
               	cmpq	%rsi, %rax
               	jl	<addr>
               	movq	%rcx, (%rdi)
               	retq

<main>:
               	subq	$0x18, %rsp
               	movq	$0x0, 0x8(%rsp)
               	leaq	0x8(%rsp), %rdi
               	movl	$0x9, %esi
               	callq	<addr>
               	cmpq	$0x9, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpq	$0xa, 0x8(%rsp)
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	addq	$0x18, %rsp
               	retq
