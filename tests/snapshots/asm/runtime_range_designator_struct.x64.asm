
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
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	leaq	0x10(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm14, 0x10(%rcx)
               	movups	%xmm14, 0x20(%rcx)
               	movups	%xmm14, 0x30(%rcx)
               	addl	$0x1, <rip> # <addr>
               	movl	$0xd, 0x10(%rsp)
               	movq	$0x9, 0x18(%rsp)
               	leaq	0x10(%rcx), %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x20(%rcx), %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	movl	$0x5, 0x40(%rsp)
               	movq	$0x6, 0x48(%rsp)
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x65, %eax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	$0x1, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	leaq	0x30(%rsp), %rdx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdx)
               	movups	%xmm14, 0x10(%rdx)
               	addl	$0x1, <rip> # <addr>
               	movabsq	$0x50000001d, %rcx      # imm = 0x50000001D
               	movq	%rcx, 0x30(%rsp)
               	movq	0x30(%rsp), %rcx
               	movq	%rcx, 0x38(%rsp)
               	movq	%rcx, 0x40(%rsp)
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x6a, %eax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x58, %rsp
               	retq
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdx, %rcx
               	nopw	(%rax,%rax)
               	cmpl	$0x1d, (%rcx)
               	jne	<addr>
               	cmpl	$0x5, 0x4(%rcx)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	cmpl	$0x0, 0x48(%rsp)
               	jne	<addr>
               	cmpl	$0x0, 0x4c(%rsp)
               	je	<addr>
               	movl	$0xc, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0xb, %eax
               	jmp	<addr>
               	leaq	0x10(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x4, %rdx
               	addq	%rdx, %rcx
               	cmpl	$0xd, (%rcx)
               	jne	<addr>
               	cmpq	$0x9, 0x8(%rcx)
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x3, %eax
               	jl	<addr>
               	cmpl	$0x5, 0x40(%rsp)
               	jne	<addr>
               	cmpq	$0x6, 0x48(%rsp)
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	leaq	(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm14, 0x40(%rax)
               	addl	$0x1, <rip> # <addr>
               	movl	$0xd, 0x10(%rsp)
               	movq	$0x9, 0x18(%rsp)
               	leaq	0x20(%rax), %rdx
               	leaq	0x10(%rax), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	addq	$0x30, %rax
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movl	$0x5, 0x40(%rsp)
               	movq	$0x6, 0x48(%rsp)
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x67, %eax
               	jmp	<addr>
               	cmpl	$0x0, (%rsp)
               	jne	<addr>
               	leaq	(%rsp), %rdx
               	cmpq	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rdx, %rcx
               	cmpl	$0xd, (%rcx)
               	jne	<addr>
               	cmpq	$0x9, 0x8(%rcx)
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %eax
               	jle	<addr>
               	cmpl	$0x5, 0x40(%rsp)
               	jne	<addr>
               	cmpq	$0x6, 0x48(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	jmp	<addr>
               	leaq	0x20(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	addl	$0x1, <rip> # <addr>
               	movl	$0xd, 0x20(%rsp)
               	movq	$0x1, 0x28(%rsp)
               	leaq	0x10(%rax), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x20(%rax), %rdx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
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
               	je	<addr>
               	movl	$0x6, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
