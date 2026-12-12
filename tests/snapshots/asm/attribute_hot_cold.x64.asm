
attribute_hot_cold.x64:	file format elf64-x86-64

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

<fast_path>:
               	leal	0x1(%rdi), %eax
               	retq

<error_path>:
               	movl	$0x29, %eax
               	retq

<hot_decl>:
               	shll	%edi
               	movq	%rdi, %rax
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
