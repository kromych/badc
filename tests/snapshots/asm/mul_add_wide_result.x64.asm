
mul_add_wide_result.x64:	file format elf64-x86-64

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

<macc>:
               	leaq	(%rdi,%rsi), %rax
               	movslq	%eax, %rax
               	imulq	%rdx, %rax
               	addq	%rcx, %rax
               	retq

<macc_sub>:
               	movslq	%edi, %rdi
               	imulq	%rsi, %rdi
               	subq	%rdi, %rdx
               	movq	%rdx, %rax
               	retq

<main>:
               	movl	$0x2a, %eax
               	retq
