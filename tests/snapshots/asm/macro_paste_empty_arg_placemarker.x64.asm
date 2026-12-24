
macro_paste_empty_arg_placemarker.x64:	file format elf64-x86-64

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

<int32_to_x>:
               	leal	0x1(%rdi), %eax
               	retq

<uint32_to_x>:
               	leal	0x2(%rdi), %eax
               	retq

<main>:
               	movl	$0x9, <rip> # <addr>
               	xorl	%eax, %eax
               	retq
