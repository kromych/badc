
const_scalar_load_folds.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0xb, (%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpq	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	$0x63, <rip> # <addr>
               	xorl	%eax, %eax
               	retq
