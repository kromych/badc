
helpers_that_constructors_call.x64:	file format elf64-x86-64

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

<add>:
               	cmpl	$0xa, %edi
               	jne	<addr>
               	orl	$0x1, <rip> # <addr>
               	addl	%edi, <rip> # <addr>
               	retq

<first>:
               	movl	$0xa, %edi
               	jmp	<addr>

<again>:
               	addl	$0x15, <rip> # <addr>
               	retq

<main>:
               	pushq	%rax
               	movl	$0x14, %edi
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	addl	$0xc8, %eax
               	addl	$0x15, %eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	cmpl	$0x1e, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	cmpl	$0xf2, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
