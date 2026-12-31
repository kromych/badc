
typeof_row_bounds.x64:	file format elf64-x86-64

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
               	subq	$0x38, %rsp
               	leaq	(%rsp), %rdx
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %rcx      # imm = 0x100000000
               	movq	%rcx, (%rsp)
               	movabsq	$0x300000002, %rcx      # imm = 0x300000002
               	movq	%rcx, 0x8(%rsp)
               	movabsq	$0xb0000000a, %rcx      # imm = 0xB0000000A
               	movq	%rcx, 0x10(%rsp)
               	movabsq	$0xd0000000c, %rcx      # imm = 0xD0000000C
               	movq	%rcx, 0x18(%rsp)
               	movabsq	$0x1500000014, %rcx     # imm = 0x1500000014
               	movq	%rcx, 0x20(%rsp)
               	movabsq	$0x1700000016, %rcx     # imm = 0x1700000016
               	movq	%rcx, 0x28(%rsp)
               	leaq	0x10(%rdx), %rcx
               	subq	%rdx, %rcx
               	sarq	$0x2, %rcx
               	cmpq	$0x4, %rcx
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x38, %rsp
               	retq
               	addq	$0x38, %rsp
               	retq
