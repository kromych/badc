
aggregate_conditional_reads_each_word.x64:	file format elf64-x86-64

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
               	movslq	<rip>, %rax # <addr>
               	movl	$0x5, %ecx
               	xorl	%edx, %edx
               	movl	<rip>, %esi # <addr>
               	testl	%esi, %esi
               	cmovlq	%rdx, %rcx
               	xorq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	testl	%eax, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x2, %eax
               	retq
