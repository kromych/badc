
data_reloc_one_past_end.x64:	file format elf64-x86-64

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
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	retq
