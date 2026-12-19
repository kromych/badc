
hex_float_literal.x64:	file format elf64-x86-64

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

<fbits>:
               	subq	$0x18, %rsp
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	addq	$0x18, %rsp
               	retq

<main>:
               	pushq	%rax
               	movss	<rip>, %xmm0
               	callq	<addr>
               	cmpl	$0x3f800001, %eax       # imm = 0x3F800001
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%r11
               	retq
               	movss	<rip>, %xmm0
               	callq	<addr>
               	cmpl	$0x3f800000, %eax       # imm = 0x3F800000
               	je	<addr>
               	movl	$0x10, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
