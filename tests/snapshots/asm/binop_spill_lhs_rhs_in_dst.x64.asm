
binop_spill_lhs_rhs_in_dst.x64:	file format elf64-x86-64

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

<sum_at_high>:
               	movslq	%esi, %rsi
               	movslq	%edx, %rdx
               	movl	(%rdi,%rdx,4), %r8d
               	xorl	%eax, %eax
               	cmpl	%edx, %esi
               	jg	<addr>
               	movl	(%rdi,%rsi,4), %ecx
               	addl	%ecx, %eax
               	incq	%rsi
               	nopl	(%rax,%rax)
               	cmpl	%edx, %esi
               	jle	<addr>
               	addl	%r8d, %eax
               	retq

<main>:
               	subq	$0x28, %rsp
               	movabsq	$0x70000000c, %rax      # imm = 0x70000000C
               	movq	%rax, 0x8(%rsp)
               	movabsq	$0x50000000f, %rax      # imm = 0x50000000F
               	movq	%rax, 0x10(%rsp)
               	movl	$0xa, 0x18(%rsp)
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movl	0x8(%rsp,%rcx,4), %esi
               	addl	%esi, %eax
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x4, %ecx
               	jle	<addr>
               	addl	$0xa, %eax
               	addq	$0x28, %rsp
               	retq
