
constfold_or_dispatch_inline.x64:	file format elf64-x86-64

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

<c0>:
               	leal	0x1(%rdi), %eax
               	shll	%eax
               	retq

<c1>:
               	leal	0x2(%rdi), %eax
               	shll	%eax
               	incl	%eax
               	retq

<c2>:
               	leal	0x1(%rdi), %eax
               	shll	%eax
               	addl	$0x2, %eax
               	retq

<c3>:
               	leal	0x4(%rdi), %eax
               	shll	%eax
               	addl	$0x3, %eax
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
