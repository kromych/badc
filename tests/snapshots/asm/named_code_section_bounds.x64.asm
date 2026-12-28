
named_code_section_bounds.x64:	file format elf64-x86-64

Disassembly of section probe_code:

<first>:
               	leal	0x1(%rdi), %eax
               	retq

<second>:
               	pushq	%rax
               	callq	<addr>
               	shll	%eax
               	popq	%r11
               	retq

Disassembly of section .text:

<__c5_exit>:
               	jmp	<addr>

<__c5_run_init_array>:
               	pushq	%rbx
               	leaq	<rip>, %rbx # <addr>
               	jmp	<addr>
               	callq	*(%rbx)
               	addq	$0x8, %rbx
               	leaq	<rip>, %rax # <addr>
               	cmpq	%rax, %rbx
               	jne	<addr>
               	popq	%rbx
               	retq

<__c5_entry>:
               	pushq	%rax
               	subq	$0x10, %rsp
               	movq	%rdx, %r9
               	movq	(%rdi), %rax
               	movslq	%eax, %rsi
               	leaq	0x8(%rdi), %rdx
               	movq	%rsi, %rax
               	shlq	$0x3, %rax
               	addq	%rdx, %rax
               	addq	$0x8, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, (%rcx)
               	movq	%rdi, (%rsp)
               	leaq	<rip>, %rdi # <addr>
               	leaq	-<rip>, %rcx # <addr>
               	xorl	%r8d, %r8d
               	callq	<addr>
               	addq	$0x10, %rsp
               	popq	%r11
               	retq
		...
               	addb	%cl, -0x6f3c00b9(%rbp)

<outside>:
               	leal	-0x1(%rdi), %eax
               	retq

<main>:
               	leaq	-<rip>, %rcx # <addr>
               	leaq	-<rip>, %rax # <addr>
               	cmpq	%rax, %rcx
               	jb	<addr>
               	leaq	-<rip>, %rdx # <addr>
               	cmpq	%rdx, %rcx
               	jae	<addr>
               	leaq	-<rip>, %rcx # <addr>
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
