
inline_asm_memory_and_immediate_operands.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0x41, %eax
               	retq
               	movl	$0x7, %eax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x7, %rax
               	je	<addr>
               	movl	$0x43, %eax
               	retq
               	addq	$0x3, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x8, %rax
               	je	<addr>
               	movl	$0x45, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	$-0x3, %eax
               	je	<addr>
               	movl	$0x47, %eax
               	retq
               	movl	$0xa, %eax
               	addl	<rip>, %eax # <addr>
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x4a, %eax
               	retq
               	movl	$0x64, %eax
               	subq	<rip>, %rax # <addr>
               	cmpq	$0x46, %rax
               	je	<addr>
               	movl	$0x4d, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	addq	<rip>, %rax # <addr>
               	cmpq	$0x32, %rax
               	je	<addr>
               	movl	$0x4f, %eax
               	retq
               	movq	$0x5, %rax
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0x51, %eax
               	retq
               	xorl	%eax, %eax
               	retq
