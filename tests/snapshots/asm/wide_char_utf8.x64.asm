
wide_char_utf8.x64:	file format elf64-x86-64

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
               	cmpb	$-0x3d, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpb	$-0x5f, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpl	$0x61, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xe1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	xorl	%eax, %eax
               	retq
