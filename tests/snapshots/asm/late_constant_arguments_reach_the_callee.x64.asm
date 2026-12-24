
late_constant_arguments_reach_the_callee.x64:	file format elf64-x86-64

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
               	imulq	%rsi, %rdi
               	movq	%rdi, %rax
               	retq

<h>:
               	xorl	%eax, %eax
               	retq

<main>:
               	subq	$0x18, %rsp
               	movq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	<rip>, %rsi # <addr>
               	movl	$0x4324, %edi           # imm = 0x4324
               	callq	<addr>
               	movq	%rax, 0x8(%rsp)
               	xorl	%edi, %edi
               	movl	$0x1, %esi
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	cmpq	$0xc96c, %rcx           # imm = 0xC96C
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
