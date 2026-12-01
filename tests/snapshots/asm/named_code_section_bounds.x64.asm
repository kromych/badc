
named_code_section_bounds.x64:	file format elf64-x86-64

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

<outside>:
               	leaq	-0x1(%rdi), %rax
               	retq

<main>:
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rax # <addr>
               	cmpq	%rax, %rcx
               	jb	<addr>
               	leaq	<rip>, %rdx # <addr>
               	cmpq	%rdx, %rcx
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rax, %rcx
               	jb	<addr>
               	cmpq	%rdx, %rcx
               	jb	<addr>
               	movl	$0x1, %eax
               	retq
               	leaq	-<rip>, %rcx # <addr>
               	cmpq	%rax, %rcx
               	jb	<addr>
               	cmpq	%rdx, %rcx
               	jae	<addr>
               	movl	$0x2, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<first>:
               	leaq	0x1(%rdi), %rax
               	retq

<second>:
               	pushq	%rax
               	callq	<addr>
               	shlq	%rax
               	popq	%r11
               	retq
