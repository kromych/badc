
vla_pointer_block_scope.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rdx
               	leaq	0x1(%rdx), %rax
               	subq	%rdx, %rax
               	cmpq	$0x1, %rax
               	setne	%dil
               	movzbq	%dil, %rdi
               	movq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	0x1(%rcx), %rsi
               	subq	%rcx, %rsi
               	cmpq	$0x1, %rsi
               	setne	%sil
               	movzbq	%sil, %rsi
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, <rip> # <addr>
               	orl	%edi, %esi
               	leaq	0x2(%rdx), %rdi
               	subq	%rdx, %rdi
               	cmpq	$0x2, %rdi
               	setne	%dil
               	movzbq	%dil, %rdi
               	orl	%edi, %esi
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	0x2(%rcx), %rdi
               	subq	%rcx, %rdi
               	cmpq	$0x2, %rdi
               	setne	%dil
               	movzbq	%dil, %rdi
               	movq	%rcx, <rip> # <addr>
               	orl	%esi, %edi
               	leaq	0x4(%rdx), %rsi
               	subq	%rdx, %rsi
               	cmpq	$0x4, %rsi
               	setne	%sil
               	movzbq	%sil, %rsi
               	orl	%esi, %edi
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	0x4(%rcx), %rsi
               	subq	%rcx, %rsi
               	cmpq	$0x4, %rsi
               	setne	%sil
               	movzbq	%sil, %rsi
               	movq	%rcx, <rip> # <addr>
               	orl	%edi, %esi
               	leaq	0x8(%rdx), %rdi
               	subq	%rdx, %rdi
               	cmpq	$0x8, %rdi
               	setne	%dil
               	movzbq	%dil, %rdi
               	orl	%edi, %esi
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	0x8(%rcx), %rdi
               	subq	%rcx, %rdi
               	cmpq	$0x8, %rdi
               	setne	%dil
               	movzbq	%dil, %rdi
               	movq	%rcx, <rip> # <addr>
               	orl	%esi, %edi
               	leaq	0x10(%rdx), %rsi
               	subq	%rdx, %rsi
               	cmpq	$0x10, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	orl	%edx, %edi
               	testq	%rcx, %rcx
               	je	<addr>
               	leaq	0x10(%rcx), %rax
               	subq	%rcx, %rax
               	cmpq	$0x10, %rax
               	setne	%al
               	movzbq	%al, %rax
               	movq	%rcx, <rip> # <addr>
               	orl	%edi, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	%rax, %rdi
               	jmp	<addr>
               	movq	%rax, %rsi
               	jmp	<addr>
               	movq	%rax, %rdi
               	jmp	<addr>
               	movq	%rax, %rsi
               	jmp	<addr>
