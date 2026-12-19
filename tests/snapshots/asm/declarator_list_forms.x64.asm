
declarator_list_forms.x64:	file format elf64-x86-64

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
               	leal	(%rdi,%rsi), %eax
               	retq

<sub>:
               	subl	%esi, %edi
               	movq	%rdi, %rax
               	retq

<main>:
               	movl	$0x2, %eax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	cmpl	$0x2, (%rcx)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movl	<rip>, %ecx # <addr>
               	addl	<rip>, %ecx # <addr>
               	addl	<rip>, %ecx # <addr>
               	cmpl	$0x8, %ecx
               	je	<addr>
               	retq
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	cmpl	$0xa, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x61, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x64, 0x1(%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpl	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	addl	$0x3, %eax
               	cmpl	$0x8, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movl	$0x2a, %eax
               	retq
