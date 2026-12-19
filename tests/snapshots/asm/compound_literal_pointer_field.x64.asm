
compound_literal_pointer_field.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x68, (%rax)
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0x8, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x78, (%rax)
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	xorl	%eax, %eax
               	retq
