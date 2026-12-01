
tailrec_bitwise_accumulates.x64:	file format elf64-x86-64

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

<load_le32>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movzbq	(%rdi,%rax), %rdx
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shlxq	%rsi, %rdx, %rdx
               	incq	%rax
               	orq	%rdx, %rcx
               	nopl	(%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<main>:
               	subq	$0x18, %rsp
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rax
               	movl	(%rax), %r10d
               	movl	%r10d, (%rdi)
               	xorl	%esi, %esi
               	callq	<addr>
               	cmpl	$0x12345678, %eax       # imm = 0x12345678
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x5a5a5a5a, %ecx       # imm = 0x5A5A5A5A
               	movl	$0x1, %eax
               	movl	$0x9e3779b9, %edx       # imm = 0x9E3779B9
               	movq	%rax, %rsi
               	imulq	%rdx, %rsi
               	xorq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x64, %eax
               	jbe	<addr>
               	cmpl	$0x290b6a3e, %ecx       # imm = 0x290B6A3E
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0xffff, %ecx           # imm = 0xFFFF
               	movl	$0x1, %esi
               	movq	%rsi, %rax
               	movq	%rax, %rdx
               	andq	$0xf, %rdx
               	shlxq	%rdx, %rsi, %rdx
               	xorq	$-0x1, %rdx
               	andq	$0xffff, %rdx           # imm = 0xFFFF
               	andq	%rdx, %rcx
               	incq	%rax
               	cmpl	$0x14, %eax
               	jbe	<addr>
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
