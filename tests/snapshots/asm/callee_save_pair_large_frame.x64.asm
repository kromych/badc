
callee_save_pair_large_frame.x64:	file format elf64-x86-64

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

<bigframe>:
               	movq	%rdi, %rcx
               	xorl	%eax, %eax
               	movq	%rcx, %rdi
               	testl	%edi, %edi
               	jle	<addr>
               	leaq	-0x1(%rdi), %rdx
               	addq	%rdi, %rax
               	movq	%rdx, %rdi
               	testl	%edi, %edi
               	jg	<addr>
               	incq	%rax
               	addq	%rsi, %rax
               	addq	%rcx, %rax
               	addq	%rsi, %rax
               	retq

<main>:
               	movl	$0x12, %eax
               	retq
