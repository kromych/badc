
generic_selection.x64:	file format elf64-x86-64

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

<touched>:
               	addl	$0x1, <rip> # <addr>
               	movq	$-0x1, %rax
               	retq

<chosen>:
               	movl	$0x7, %eax
               	retq

<main>:
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x64, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xc8, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpl	$0xa, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x14, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	retq
