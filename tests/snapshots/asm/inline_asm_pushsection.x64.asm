
inline_asm_pushsection.x64:	file format elf64-x86-64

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

<probe>:
               	nop
               	nop
               	leal	0x1(%rdi), %eax
               	retq

<fixup_style>:
               	nop
               	nop
               	leal	0x1(%rdi), %eax
               	retq

<main>:
               	nop
               	nop
               	nop
               	nop
               	movl	$0x2a, %eax
               	retq
