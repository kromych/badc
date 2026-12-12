
extern_incomplete_struct_completion.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rcx # <addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	cmpl	$0x7, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0xb, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	movl	$0x4, %eax
               	retq
               	xorl	%eax, %eax
               	retq
