
copies_that_read_what_they_write.x64:	file format elf64-x86-64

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

<next_element>:
               	movq	$0x3, 0x10(%rdi)
               	movq	$0x4, 0x18(%rdi)
               	leaq	0x10(%rdi), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movq	$0x0, 0x18(%rdi)
               	movq	$0x0, 0x10(%rdi)
               	imulq	$0x64, (%rdi), %rax
               	addq	0x8(%rdi), %rax
               	retq

<down>:
               	movq	$0xd, 0x18(%rdi)
               	movq	$0xb, (%rdi)
               	movq	$0xc, 0x8(%rdi)
               	movq	$0xd, 0x10(%rdi)
               	retq

<up>:
               	movq	$0xa, (%rdi)
               	movq	$0xa, 0x8(%rdi)
               	movq	$0xb, 0x10(%rdi)
               	movq	$0xc, 0x18(%rdi)
               	retq

<main>:
               	subq	$0x50, %rsp
               	pushq	%rbx
               	leaq	0x10(%rsp), %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	cmpq	$0x130, %rax            # imm = 0x130
               	je	<addr>
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movl	$0x1, %ebx
               	leaq	0x30(%rsp), %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	cmpq	$0xb, 0x30(%rsp)
               	jne	<addr>
               	cmpq	$0xc, 0x38(%rsp)
               	jne	<addr>
               	cmpq	$0xd, 0x40(%rsp)
               	jne	<addr>
               	cmpq	$0xd, 0x48(%rsp)
               	je	<addr>
               	movq	0x30(%rsp), %rsi
               	movq	0x38(%rsp), %rdx
               	movq	0x40(%rsp), %rcx
               	movq	0x48(%rsp), %r8
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %ebx
               	leaq	0x30(%rsp), %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	cmpq	$0xa, 0x30(%rsp)
               	jne	<addr>
               	cmpq	$0xa, 0x38(%rsp)
               	jne	<addr>
               	cmpq	$0xb, 0x40(%rsp)
               	jne	<addr>
               	cmpq	$0xc, 0x48(%rsp)
               	je	<addr>
               	movq	0x30(%rsp), %rsi
               	movq	0x38(%rsp), %rdx
               	movq	0x40(%rsp), %rcx
               	movq	0x48(%rsp), %r8
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %ebx
               	movq	%rbx, %rax
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq
               	xorl	%ebx, %ebx
               	jmp	<addr>
