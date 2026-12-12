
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
               	leal	-0x1(%rdi), %ecx
               	addl	%edi, %eax
               	movq	%rcx, %rdi
               	testl	%edi, %edi
               	jg	<addr>
               	incl	%eax
               	retq

<quad>:
               	movq	%rdi, %r9
               	xorl	%eax, %eax
               	movq	%r9, %rdi
               	testl	%edi, %edi
               	jle	<addr>
               	leal	-0x1(%rdi), %r10d
               	addl	%edi, %eax
               	movq	%r10, %rdi
               	testl	%edi, %edi
               	jg	<addr>
               	incl	%eax
               	addl	%r9d, %eax
               	addl	%esi, %eax
               	addl	%edx, %eax
               	addl	%ecx, %eax
               	addl	%r8d, %eax
               	retq

<main>:
               	movl	$0x11, %eax
               	retq
