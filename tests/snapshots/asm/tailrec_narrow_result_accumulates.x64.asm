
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
               	movabsq	$0x278dde6e4, %rdx      # imm = 0x278DDE6E4
               	movq	%rax, %rcx
               	addq	%rdx, %rcx
               	addq	$0x4, %rax
               	cmpl	$0x64, %eax
               	jl	<addr>
               	cmpl	$0xcdab8c44, %ecx       # imm = 0xCDAB8C44
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	xorl	%eax, %eax
               	retq
