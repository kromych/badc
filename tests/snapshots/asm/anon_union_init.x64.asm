
anon_union_init.x64:	file format elf64-x86-64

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
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x3, %eax
               	jne	<addr>
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$0xa, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x14, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1e, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x28, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	xorl	%eax, %eax
               	retq
