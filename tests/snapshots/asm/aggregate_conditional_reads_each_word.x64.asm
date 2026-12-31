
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
               	movl	<rip>, %ecx # <addr>
               	movl	$0x5, %edx
               	xorl	%esi, %esi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rdx
               	xorl	%edx, %eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	jl	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x2, %eax
               	retq
