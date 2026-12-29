
atomic_rmw_ops.x64:	file format elf64-x86-64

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
               	movl	$0xa, %esi
               	movq	%rsi, 0x18(%rsp)
               	leaq	0x18(%rsp), %rcx
               	movl	$0x5, %edx
               	movq	%rdx, %rax
               	lock
               	xaddq	%rax, (%rcx)
               	cmpq	$0xa, %rax
               	jne	<addr>
               	movq	(%rcx), %rax
               	cmpq	$0xf, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x3, %edi
               	movq	%rdi, %rax
               	negq	%rax
               	lock
               	xaddq	%rax, (%rcx)
               	cmpq	$0xf, %rax
               	jne	<addr>
               	movq	(%rcx), %rax
               	cmpq	$0xc, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0xf0, %r8d
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	cmpq	$0xc, %rax
               	jne	<addr>
               	movq	(%rcx), %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rdi, %rax
               	addq	$0x38, %rsp
               	retq
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	orq	%rdx, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	movq	(%rcx), %rax
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x6, %edi
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	cmpq	$0x5, %rax
               	jne	<addr>
               	movq	(%rcx), %rax
               	cmpq	$0x3, %rax
               	je	<addr>
               	movq	%rdx, %rax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x63, %r9d
               	movq	%r9, %rax
               	xchgq	%rax, (%rcx)
               	cmpq	$0x3, %rax
               	jne	<addr>
               	movq	(%rcx), %rax
               	cmpq	$0x63, %rax
               	je	<addr>
               	movq	%rdi, %rax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x7, %r10d
               	movq	%r8, (%rsp)
               	movq	%r9, %rax
               	lock
               	cmpxchgq	%r10, (%rcx)
               	cmpq	$0x63, %rax
               	movq	(%rsp), %r8
               	jne	<addr>
               	movq	(%rcx), %rax
               	cmpq	$0x7, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x64, %eax
               	xorl	%r9d, %r9d
               	lock
               	cmpxchgq	%r9, (%rcx)
               	cmpq	$0x64, %rax
               	jne	<addr>
               	movl	$0x9, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	(%rcx), %rcx
               	cmpq	$0x7, %rcx
               	jne	<addr>
               	cmpq	$0x7, %rax
               	je	<addr>
               	movq	%rsi, %rax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x4, 0x20(%rsp)
               	leaq	0x20(%rsp), %rcx
               	movl	$0x1, %eax
               	lock
               	xaddl	%eax, (%rcx)
               	cmpl	$0x4, %eax
               	jne	<addr>
               	movl	(%rcx), %eax
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	$-0x1, %rsi
               	movl	%edx, %eax
               	lock
               	cmpxchgl	%esi, (%rcx)
               	cmpl	$0x5, %eax
               	jne	<addr>
               	movl	(%rcx), %eax
               	cmpl	$-0x1, %eax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0xc, 0x28(%rsp)
               	leaq	0x28(%rsp), %rcx
               	movl	(%rcx), %eax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rcx)
               	jne	<addr>
               	cmpl	$0xc, %eax
               	jne	<addr>
               	movl	(%rcx), %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	(%rcx), %eax
               	movq	%rax, %r10
               	orq	%rdx, %r10
               	lock
               	cmpxchgl	%r10d, (%rcx)
               	jne	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	(%rcx), %eax
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	(%rcx), %eax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgl	%r10d, (%rcx)
               	jne	<addr>
               	cmpl	$0x5, %eax
               	jne	<addr>
               	movl	(%rcx), %eax
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	%r9, %rax
               	addq	$0x38, %rsp
               	retq
               	movl	$0xc, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	%r10, %rax
               	addq	$0x38, %rsp
               	retq
