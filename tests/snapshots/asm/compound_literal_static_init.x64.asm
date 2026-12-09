
compound_literal_static_init.x64:	file format elf64-x86-64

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
               	imull	$0xa, <rip>, %eax # <addr>
               	movl	%eax, %ecx
               	addl	<rip>, %ecx # <addr>
               	movq	<rip>, %rax # <addr>
               	addl	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addl	$0xa, 0x4(%rax)
               	movq	<rip>, %rax # <addr>
               	addl	(%rax), %ecx
               	movq	<rip>, %rax # <addr>
               	addl	(%rax), %ecx
               	movl	0x4(%rax), %eax
               	addl	%ecx, %eax
               	movq	<rip>, %rcx # <addr>
               	addl	(%rcx), %eax
               	subl	$0x64, %eax
               	retq
