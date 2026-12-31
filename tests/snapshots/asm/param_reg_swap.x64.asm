
param_reg_swap.x64:	file format elf64-x86-64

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

<core>:
               	movb	$0x4d, (%rdi)
               	retq

<main>:
               	subq	$0x48, %rsp
               	movl	$0x3020100, 0x10(%rsp)  # imm = 0x3020100
               	movl	$0x7060504, 0x14(%rsp)  # imm = 0x7060504
               	movl	$0xb0a0908, 0x18(%rsp)  # imm = 0xB0A0908
               	movl	$0xf0e0d0c, 0x1c(%rsp)  # imm = 0xF0E0D0C
               	leaq	0x20(%rsp), %rcx
               	xorl	%eax, %eax
               	vmovdqu	<rip>, %xmm0 # <addr>
               	leaq	(%rcx,%rax), %rdx
               	movups	%xmm0, (%rdx)
               	vpaddb	<rip>, %xmm0, %xmm0 # <addr>
               	addq	$0x10, %rax
               	cmpq	$0x20, %rax
               	jne	<addr>
               	leaq	0x8(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	leaq	<rip>, %rcx # <addr>
               	callq	<addr>
               	movzbq	0x8(%rsp), %rax
               	addq	$0x48, %rsp
               	retq
