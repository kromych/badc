
tailrec_narrow_result_accumulates.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	addl	$0x78dde6e4, %ecx       # imm = 0x78DDE6E4
               	addl	$0x4, %eax
               	cmpl	$0x64, %eax
               	jl	<addr>
               	cmpl	$0xcdab8c44, %ecx       # imm = 0xCDAB8C44
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	xorl	%eax, %eax
               	retq
