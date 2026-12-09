
unnamed_field_typedef_name.x64:	file format elf64-x86-64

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
               	cmpq	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x28, %eax
               	retq
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x6, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x29, %eax
               	retq
               	xorl	%eax, %eax
               	retq
