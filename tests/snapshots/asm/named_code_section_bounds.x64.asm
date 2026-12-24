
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

<__c5_fini_trampoline>:
               	pushq	%rbx
               	leaq	<rip>, %rbx # <addr>
               	jmp	<addr>
               	addq	$-0x8, %rbx
               	callq	*(%rbx)
               	leaq	<rip>, %rax # <addr>
               	cmpq	%rax, %rbx
               	jne	<addr>
               	popq	%rbx
               	retq

<__c5_run_init_array>:
               	pushq	%rbx
               	leaq	<rip>, %rax # <addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	je	<addr>
               	leaq	-<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	xorl	%edx, %edx
               	callq	<addr>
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
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	(%rdi), %rax
               	movslq	%eax, %rbp
               	leaq	0x8(%rdi), %r14
               	movq	%rbp, %rax
               	shlq	$0x3, %rax
               	addq	%r14, %rax
               	leaq	0x8(%rax), %r15
               	leaq	<rip>, %rax # <addr>
               	movq	%r15, (%rax)
               	leaq	<rip>, %rax # <addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	je	<addr>
               	leaq	-<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	leaq	<rip>, %rbx # <addr>
               	jmp	<addr>
               	callq	*(%rbx)
               	addq	$0x8, %rbx
               	leaq	<rip>, %rax # <addr>
               	cmpq	%rax, %rbx
               	jne	<addr>
               	movq	%rbp, %rdi
               	movq	%r15, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	movq	%rax, %rdi
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	jmp	<addr>
		...
               	addb	%al, (%rax)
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
