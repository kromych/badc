
struct_array_elided_runtime.x64:	file format elf64-x86-64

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

<run>:
               	xorl	%eax, %eax
               	retq

<main>:
               	xorl	%eax, %eax
               	incl	%eax
               	cmpl	$0x14, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	retq
