
anon_bitfield_reserves_bits.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rcx
               	xorl	%eax, %eax
               	movq	$0x1, (%rsp)
               	movabsq	$0x5566778811223344, %rdx # imm = 0x5566778811223344
               	movq	%rdx, 0x8(%rsp)
               	leaq	0x8(%rcx), %rdx
               	subq	%rcx, %rdx
               	cmpq	$0x8, %rdx
               	je	<addr>
               	movl	$0x18, %eax
               	addq	$0x18, %rsp
               	retq
               	addq	$0x18, %rsp
               	retq
