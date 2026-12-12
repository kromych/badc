
an_and_assign_of_a_complement_clears_the_bits.x64:	file format elf64-x86-64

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

<clear_bit>:
               	andq	$-0x9, <rip> # <addr>
               	retq

<clear_mask>:
               	andq	$-0x31, (%rdi)
               	retq

<clear_at>:
               	andl	$0xffff0ff0, 0x4(%rdi)  # imm = 0xFFFF0FF0
               	retq

<main>:
               	subq	$0x28, %rsp
               	movl	$0x3, %edi
               	callq	<addr>
               	cmpq	$0xf7, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	movq	$0xf0, 0x8(%rsp)
               	leaq	0x8(%rsp), %rdi
               	movl	$0x30, %esi
               	callq	<addr>
               	cmpq	$0xc0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	movl	0x8(%rax), %r10d
               	movl	%r10d, 0x8(%rdi)
               	movl	$0x1, %esi
               	movl	$0xf00f, %edx           # imm = 0xF00F
               	callq	<addr>
               	cmpl	$0xff0, 0x14(%rsp)      # imm = 0xFF0
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
