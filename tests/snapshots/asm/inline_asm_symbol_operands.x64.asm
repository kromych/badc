
inline_asm_symbol_operands.x64:	file format elf64-x86-64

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

<target>:
               	addl	$0x14, <rip> # <addr>
               	retq

<starget>:
               	addl	$0x1, <rip> # <addr>
               	retq

<main>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movl	$0x15, 0x18(%rsp)
               	movslq	0x18(%rsp), %rbx
               	callq	<addr>
               	callq	<addr>
               	callq	<addr>
               	movl	%ebx, %eax
               	movl	<rip>, %ecx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	addl	(%rdx), %ecx
               	leaq	<rip>, %rdx # <addr>
               	addl	(%rdx), %ecx
               	addl	%ecx, %eax
               	subl	$0x9, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
