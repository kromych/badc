
macro_alias_tail_invocation.x64:	file format elf64-x86-64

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
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	$0xb, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0xb, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	movl	$0x16, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	cmpl	$0x16, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	movl	$0x21, <rip> # <addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x21, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x21, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	retq
