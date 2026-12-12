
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
               	leal	-0x1(%rdi), %ecx
               	addl	%edi, %eax
               	movq	%rcx, %rdi
               	testl	%edi, %edi
               	jg	<addr>
               	incl	%eax
               	retq

<bigframe>:
               	movq	%rdi, %rcx
               	xorl	%eax, %eax
               	movq	%rcx, %rdi
               	testl	%edi, %edi
               	jle	<addr>
               	leal	-0x1(%rdi), %edx
               	addl	%edi, %eax
               	movq	%rdx, %rdi
               	testl	%edi, %edi
               	jg	<addr>
               	incl	%eax
               	addl	%esi, %eax
               	addl	%ecx, %eax
               	addl	%esi, %eax
               	retq

<main>:
               	movl	$0x12, %eax
               	retq
