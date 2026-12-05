
callee_save_pair_fold.x64:	file format elf64-x86-64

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

<sink>:
               	xorl	%eax, %eax
               	testl	%edi, %edi
               	jle	<addr>
               	leaq	-0x1(%rdi), %rcx
               	addq	%rdi, %rax
               	movq	%rcx, %rdi
               	testl	%edi, %edi
               	jg	<addr>
               	incq	%rax
               	retq

<quad>:
               	movq	%rdi, %r9
               	xorl	%eax, %eax
               	movq	%r9, %rdi
               	testl	%edi, %edi
               	jle	<addr>
               	leaq	-0x1(%rdi), %r10
               	addq	%rdi, %rax
               	movq	%r10, %rdi
               	testl	%edi, %edi
               	jg	<addr>
               	incq	%rax
               	addq	%r9, %rax
               	addq	%rsi, %rax
               	addq	%rdx, %rax
               	addq	%rcx, %rax
               	addq	%r8, %rax
               	retq

<main>:
               	movl	$0x11, %eax
               	retq
