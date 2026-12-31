
param_incoming_reg_constant_clobber.x64:	file format elf64-x86-64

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

<func_1>:
               	cmpl	$0x5, <rip> # <addr>
               	jg	<addr>
               	movslq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jne	<addr>
               	addl	$0x1, <rip> # <addr>
               	nopl	(%rax)
               	cmpl	$0x5, <rip> # <addr>
               	jle	<addr>
               	xorl	%eax, %eax
               	retq

<func_17>:
               	leaq	<rip>, %rax # <addr>
               	retq

<main>:
               	cmpl	$0x5, <rip> # <addr>
               	jg	<addr>
               	movslq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	jne	<addr>
               	addl	$0x1, <rip> # <addr>
               	nopl	(%rax)
               	cmpl	$0x5, <rip> # <addr>
               	jle	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x1, %eax
               	jmp	<addr>
