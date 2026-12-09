
parenthesized_function_declarator.x64:	file format elf64-x86-64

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

<one>:
               	leal	0x1(%rdi), %eax
               	retq

<two>:
               	leaq	<rip>, %rax # <addr>
               	shll	%edi
               	movl	%edi, <rip> # <addr>
               	retq

<main>:
               	movl	$0xa, <rip> # <addr>
               	xorl	%eax, %eax
               	retq
