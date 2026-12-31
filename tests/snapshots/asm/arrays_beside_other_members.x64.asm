
arrays_beside_other_members.x64:	file format elf64-x86-64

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

<fill>:
               	subq	$0x38, %rsp
               	movl	$0x0, 0x28(%rsp)
               	movslq	0x28(%rsp), %rax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	leal	(%rax,%rax,4), %edx
               	movl	%edx, 0x8(%rsp,%rax,4)
               	addl	$0x1, 0x28(%rsp)
               	movslq	0x28(%rsp), %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	0x8(%rsp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	addq	$0x38, %rsp
               	retq

<main>:
               	subq	$0x28, %rsp
               	leaq	(%rsp), %rdi
               	movl	$0x5, %esi
               	callq	<addr>
               	movl	(%rsp), %eax
               	shll	%eax
               	addl	0x4(%rsp), %eax
               	shll	%eax
               	addl	0x8(%rsp), %eax
               	shll	%eax
               	addl	0xc(%rsp), %eax
               	shll	%eax
               	addl	0x10(%rsp), %eax
               	shll	%eax
               	addl	0x14(%rsp), %eax
               	shll	%eax
               	addl	0x18(%rsp), %eax
               	shll	%eax
               	addl	0x1c(%rsp), %eax
               	movslq	%eax, %rdx
               	cmpl	$0x4d3, %edx            # imm = 0x4D3
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	setne	%al
               	movzbq	%al, %rax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x4d3, %ecx            # imm = 0x4D3
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
