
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
               	movl	<rip>, %eax # <addr>
               	imull	$0xa, %eax, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%eax, %ecx
               	movq	<rip>, %rax # <addr>
               	addl	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addl	$0xa, 0x4(%rax)
               	movq	<rip>, %rax # <addr>
               	movl	(%rax), %eax
               	addl	%eax, %ecx
               	movq	<rip>, %rax # <addr>
               	movl	(%rax), %edx
               	addl	%edx, %ecx
               	movl	0x4(%rax), %eax
               	addl	%ecx, %eax
               	movq	<rip>, %rcx # <addr>
               	movl	(%rcx), %ecx
               	addl	%ecx, %eax
               	subl	$0x64, %eax
               	retq
