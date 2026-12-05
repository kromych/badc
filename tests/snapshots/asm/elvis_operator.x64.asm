
elvis_operator.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	movl	%eax, (%rsp)
               	movl	$0x5, 0x8(%rsp)
               	movslq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpl	$0x5, %ecx
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movslq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpl	$0x63, %ecx
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1, <rip> # <addr>
               	movl	$0x1, <rip> # <addr>
               	movslq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpl	$0x5, %ecx
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	movslq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpl	$0x5, %ecx
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	movslq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpl	$0x5, %ecx
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	movslq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	addq	$0x18, %rsp
               	retq
               	movslq	0x8(%rsp), %rcx
               	movl	$0x63, %edx
               	testq	%rcx, %rcx
               	cmoveq	%rdx, %rcx
               	jmp	<addr>
               	movslq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movl	0x8(%rsp), %ecx
               	jmp	<addr>
