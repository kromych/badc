
function_pointers.x64:	file format elf64-x86-64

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

<add>:
               	leal	(%rdi,%rsi), %eax
               	retq

<sub>:
               	subl	%esi, %edi
               	movq	%rdi, %rax
               	retq

<main>:
               	movl	$0x96, %eax
               	retq
