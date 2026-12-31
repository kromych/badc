
inline_nested_aggregate_return.x64:	file format elf64-x86-64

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

<make_pair>:
               	movq	%rdi, %rax
               	leaq	(%rax,%rax,2), %rcx
               	leaq	0x1(%rcx), %rdx
               	addl	$0x1, <rip> # <addr>
               	retq

<main>:
               	pushq	%rbx
               	movl	$0x4, %edi
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	addq	%rdx, %rax
               	addq	$0x4, %rax
               	addq	$0x5, %rax
               	addq	$0x6, %rax
               	addq	$0x7, %rax
               	addq	$0x8, %rax
               	addq	$0x9, %rax
               	cmpq	$0x38, %rax
               	setne	%bl
               	movzbq	%bl, %rbx
               	xorl	%edi, %edi
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	addq	%rdx, %rax
               	incq	%rax
               	addq	$0x2, %rax
               	addq	$0x3, %rax
               	addq	$0x4, %rax
               	addq	$0x5, %rax
               	movq	%rbx, %rcx
               	orq	$0x2, %rcx
               	cmpq	$0x10, %rax
               	cmovneq	%rcx, %rbx
               	movl	$0x4, %edi
               	callq	<addr>
               	addq	$0x5, %rax
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	addq	%rdx, %rax
               	movq	%rbx, %rcx
               	orq	$0x4, %rcx
               	cmpq	$0x16, %rax
               	cmovneq	%rcx, %rbx
               	movl	$0x5, %edi
               	callq	<addr>
               	addq	$0x5, %rax
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	addq	%rdx, %rax
               	movq	%rbx, %rcx
               	orq	$0x8, %rcx
               	cmpq	$0x1a, %rax
               	cmovneq	%rcx, %rbx
               	movl	$0x5, %edi
               	callq	<addr>
               	shlq	%rax
               	addq	%rdx, %rax
               	movq	%rbx, %rcx
               	orq	$0x10, %rcx
               	cmpq	$0x1a, %rax
               	movq	%rbx, %rax
               	cmovneq	%rcx, %rax
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	movq	%rax, %rdx
               	orq	$0x80, %rdx
               	cmpl	$0xa, %ecx
               	cmovneq	%rdx, %rax
               	popq	%rbx
               	retq
