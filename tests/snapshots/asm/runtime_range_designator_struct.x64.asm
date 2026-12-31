
runtime_range_designator_struct.x64:	file format elf64-x86-64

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
               	subq	$0x58, %rsp
               	movl	$0x0, <rip> # <addr>
               	leaq	0x10(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	addl	$0x1, <rip> # <addr>
               	movl	$0xd, 0x10(%rsp)
               	movq	$0x9, 0x18(%rsp)
               	leaq	0x10(%rax), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x20(%rax), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movl	$0x5, 0x40(%rsp)
               	movl	$0x6, %eax
               	movq	%rax, 0x48(%rsp)
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x65, %eax
               	addq	$0x58, %rsp
               	retq
               	cmpl	$0xd, 0x10(%rsp)
               	jne	<addr>
               	cmpq	$0x9, 0x18(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	cmpl	$0xd, 0x20(%rsp)
               	jne	<addr>
               	cmpq	$0x9, 0x28(%rsp)
               	jne	<addr>
               	cmpl	$0xd, 0x30(%rsp)
               	jne	<addr>
               	cmpq	$0x9, 0x38(%rsp)
               	jne	<addr>
               	leaq	(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm14, 0x10(%rcx)
               	movups	%xmm14, 0x20(%rcx)
               	movups	%xmm14, 0x30(%rcx)
               	movups	%xmm14, 0x40(%rcx)
               	addl	$0x1, <rip> # <addr>
               	movl	$0xd, 0x10(%rsp)
               	movq	$0x9, 0x18(%rsp)
               	leaq	0x20(%rcx), %rsi
               	leaq	0x10(%rcx), %rdx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	addq	$0x30, %rcx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	movl	$0x5, 0x40(%rsp)
               	movq	%rax, 0x48(%rsp)
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x67, %eax
               	jmp	<addr>
               	cmpl	$0x0, (%rsp)
               	jne	<addr>
               	cmpq	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	cmpl	$0xd, 0x10(%rsp)
               	jne	<addr>
               	cmpq	$0x9, 0x18(%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	cmpl	$0xd, 0x20(%rsp)
               	jne	<addr>
               	cmpq	$0x9, 0x28(%rsp)
               	jne	<addr>
               	cmpl	$0xd, 0x30(%rsp)
               	jne	<addr>
               	cmpq	$0x9, 0x38(%rsp)
               	jne	<addr>
               	leaq	0x20(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm14, 0x10(%rcx)
               	movups	%xmm14, 0x20(%rcx)
               	addl	$0x1, <rip> # <addr>
               	movl	$0xd, 0x20(%rsp)
               	movq	$0x1, 0x28(%rsp)
               	leaq	0x10(%rcx), %rdx
               	leaq	0x20(%rcx), %rsi
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rsi)
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdx)
               	addl	$0x1, <rip> # <addr>
               	movl	$0x11, 0x30(%rsp)
               	movq	$0x2, 0x38(%rsp)
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x68, %eax
               	jmp	<addr>
               	cmpl	$0xd, 0x20(%rsp)
               	jne	<addr>
               	cmpq	$0x1, 0x28(%rsp)
               	jne	<addr>
               	cmpl	$0xd, 0x40(%rsp)
               	jne	<addr>
               	cmpq	$0x1, 0x48(%rsp)
               	jne	<addr>
               	movl	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	movl	$0x1, <rip> # <addr>
               	addq	$0x58, %rsp
               	retq
