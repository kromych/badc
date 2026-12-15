
libc_fp_classify.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	movl	$0x7f800000, 0x8(%rsp)  # imm = 0x7F800000
               	movl	0x8(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	movl	$0x9, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jne	<addr>
               	movl	$0x7fc00000, 0x8(%rsp)  # imm = 0x7FC00000
               	movl	0x8(%rsp), %eax
               	andl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	cmpl	$0x7f800000, %eax       # imm = 0x7F800000
               	jbe	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0xa, %eax
               	addq	$0x48, %rsp
               	retq
