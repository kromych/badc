
member_qualifiers_stay_with_their_members.x64:	file format elf64-x86-64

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

<first>:
               	movsbq	(%rdi), %rax
               	retq

<main>:
               	pushq	%rbx
               	leaq	-<rip>, %rax # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%rax, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	*<rip> # <addr>
               	leal	-0x61(%rax), %ebx
               	leaq	<rip>, %rdi # <addr>
               	callq	*<rip> # <addr>
               	addl	%ebx, %eax
               	subl	$0x62, %eax
               	movq	<rip>, %rcx # <addr>
               	addl	(%rcx), %eax
               	subl	$0x2, %eax
               	popq	%rbx
               	retq
