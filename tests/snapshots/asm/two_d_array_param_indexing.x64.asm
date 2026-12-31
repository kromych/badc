
two_d_array_param_indexing.x64:	file format elf64-x86-64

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
               	subq	$0x408, %rsp            # imm = 0x408
               	xorl	%eax, %eax
               	leaq	(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0x0, (%rdx)
               	leaq	0x1(%rax), %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0x0, (%rdx)
               	leaq	0x2(%rax), %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0x0, (%rdx)
               	leaq	0x3(%rax), %rdx
               	shlq	$0x2, %rdx
               	addq	%rdx, %rcx
               	movl	$0x0, (%rcx)
               	addq	$0x4, %rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	movl	$0x101234, 0x14(%rsp)   # imm = 0x101234
               	xorl	%eax, %eax
               	addq	$0x408, %rsp            # imm = 0x408
               	retq
