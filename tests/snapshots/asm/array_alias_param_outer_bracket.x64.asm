
array_alias_param_outer_bracket.x64:	file format elf64-x86-64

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
               	subq	$0x68, %rsp
               	leaq	(%rsp), %rcx
               	movq	$0x1, (%rsp)
               	movl	$0x2, %eax
               	movq	%rax, 0x18(%rsp)
               	movq	$0xb, 0x20(%rsp)
               	movq	$0xc, 0x38(%rsp)
               	movq	$0x15, 0x40(%rsp)
               	movq	$0x16, 0x58(%rsp)
               	leaq	0x20(%rcx), %rdx
               	subq	%rcx, %rdx
               	cmpq	$0x20, %rdx
               	je	<addr>
               	addq	$0x68, %rsp
               	retq
               	xorl	%eax, %eax
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x38(%rsp)
               	addq	$0x68, %rsp
               	retq
