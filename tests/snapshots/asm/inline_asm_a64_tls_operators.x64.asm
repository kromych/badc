
inline_asm_a64_tls_operators.x64:	file format elf64-x86-64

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
               	movq	%fs:0x0, %rax
               	addq	$-0x20, %rax
               	movl	$0x28, (%rax)
               	movq	%fs:0x0, %rcx
               	addq	$-0x10, %rcx
               	movq	$0x2, 0x8(%rcx)
               	movl	(%rax), %eax
               	addl	$0x2, %eax
               	retq
