
struct_member_copy_from_global.x64:	file format elf64-x86-64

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

<new_client>:
               	movl	<rip>, %eax # <addr>
               	movl	$0x9, <rip> # <addr>
               	movl	$0x1, %ecx
               	movq	$-0x64, %rdx
               	cmpl	$-0x1, %eax
               	cmovlq	%rdx, %rcx
               	leal	0x1(%rcx), %eax
               	incl	%eax
               	retq

<main>:
               	movl	<rip>, %eax # <addr>
               	movl	$0x9, <rip> # <addr>
               	cmpl	$-0x1, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x2, %eax
               	retq
