
param_reg_swap.x64:	file format elf64-x86-64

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

<core>:
               	movb	$0x4d, (%rdi)
               	retq

<main>:
               	subq	$0x48, %rsp
               	movl	$0x3020100, 0x10(%rsp)  # imm = 0x3020100
               	movl	$0x7060504, 0x14(%rsp)  # imm = 0x7060504
               	movl	$0xb0a0908, 0x18(%rsp)  # imm = 0xB0A0908
               	movl	$0xf0e0d0c, 0x1c(%rsp)  # imm = 0xF0E0D0C
               	xorl	%eax, %eax
               	movb	%al, 0x20(%rsp,%rax)
               	leaq	0x1(%rax), %rdx
               	movb	%dl, 0x21(%rsp,%rax)
               	leaq	0x2(%rax), %rdx
               	movb	%dl, 0x22(%rsp,%rax)
               	leaq	0x3(%rax), %rdx
               	movb	%dl, 0x23(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	leaq	0x8(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	leaq	<rip>, %rcx # <addr>
               	callq	<addr>
               	movzbq	0x8(%rsp), %rax
               	addq	$0x48, %rsp
               	retq
