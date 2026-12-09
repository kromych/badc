
inline_asm_x64_movnti.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	leaq	0x8(%rsp), %rax
               	movl	$0x2a, %ecx
               	movntil	%ecx, (%rax)
               	sfence
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq
