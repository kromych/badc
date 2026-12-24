
array_typedef_param_declarators.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	retq

<grouped>:
               	movl	0x14(%rdi), %eax
               	retq

<grouped_abstract>:
               	movl	0x14(%rdi), %eax
               	retq

<lone>:
               	movl	0x8(%rdi), %eax
               	retq

<open_leading>:
               	movl	0x4(%rdi), %eax
               	retq

<open_grouped>:
               	movl	0x4(%rdi), %eax
               	retq

<plain>:
               	movl	0x8(%rdi), %eax
               	retq

<parenthesized>:
               	movl	0x8(%rdi), %eax
               	retq

<bounded>:
               	movl	0x14(%rdi), %eax
               	retq

<leading>:
               	movl	0x8(%rdi), %eax
               	retq

<pointers>:
               	movq	0x8(%rdi), %rax
               	movl	0x8(%rax), %eax
               	retq
