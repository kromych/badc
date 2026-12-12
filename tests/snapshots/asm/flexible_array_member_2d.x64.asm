
flexible_array_member_2d.x64:	file format elf64-x86-64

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
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpb	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0xc, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpb	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x16, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpb	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpb	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	xorl	%eax, %eax
               	retq
