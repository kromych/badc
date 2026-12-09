
compound_literal_array_init.x64:	file format elf64-x86-64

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
               	cmpb	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpb	$0x10, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x18, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movzbq	<rip>, %rax # <addr>
               	movzbq	<rip>, %rcx # <addr>
               	addl	%ecx, %eax
               	cmpl	$0x12, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	xorl	%eax, %eax
               	retq
