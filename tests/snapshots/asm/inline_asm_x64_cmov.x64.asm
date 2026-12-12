
inline_asm_x64_cmov.x64:	file format elf64-x86-64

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
               	movl	$0x14, %ecx
               	movl	$0x2a, %eax
               	movl	$0x2a, %r10d
               	cmpq	%r10, %rcx
               	cmovlq	%r10, %rcx
               	movq	%rax, %rsi
               	movl	$0xa, %r10d
               	cmpq	%r10, %rsi
               	cmovlq	%r10, %rsi
               	movl	$0x64, %edx
               	movl	$0x2a, %r10d
               	cmpq	%r10, %rdx
               	cmovgq	%r10, %rdx
               	movq	%rax, %rdi
               	movl	$0x63, %r10d
               	cmpq	%r10, %rdi
               	cmovgq	%r10, %rdi
               	cmpq	$0x2a, %rcx
               	jne	<addr>
               	cmpq	$0x2a, %rsi
               	jne	<addr>
               	cmpq	$0x2a, %rdx
               	jne	<addr>
               	cmpq	$0x2a, %rdi
               	jne	<addr>
               	retq
               	movl	$0x1, %eax
               	retq
