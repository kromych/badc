
inline_asm_x64_clflush.x64:	file format elf64-x86-64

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
               	movl	$0x2a, 0x8(%rsp)
               	leaq	0x8(%rsp), %rax
               	prefetcht0	(%rax)
               	clflush	(%rax)
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq
