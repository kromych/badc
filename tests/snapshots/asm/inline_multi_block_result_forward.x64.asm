
inline_multi_block_result_forward.x64:	file format elf64-x86-64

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

<test>:
               	movl	%edi, %eax
               	shll	%eax
               	leal	(%rdi,%rdi), %edx
               	cmpl	$0x3, %edi
               	jle	<addr>
               	retq
               	addl	%edx, %eax
               	retq

<main>:
               	movl	$0xa, %eax
               	retq
