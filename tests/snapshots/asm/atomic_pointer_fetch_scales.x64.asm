
atomic_pointer_fetch_scales.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, 0x10(%rsp)
               	leaq	<rip>, %rsi # <addr>
               	movq	%rsi, 0x18(%rsp)
               	movq	%rcx, 0x20(%rsp)
               	movl	$0x5, %edi
               	movl	%edi, 0x28(%rsp)
               	leaq	0x10(%rsp), %rdx
               	movl	$0x4, %eax
               	movq	%rax, %r8
               	lock
               	xaddq	%r8, (%rdx)
               	cmpq	%rcx, %r8
               	jne	<addr>
               	movq	(%rdx), %r8
               	subq	%rcx, %r8
               	cmpq	$0x4, %r8
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x8, %r8d
               	lock
               	addq	%r8, (%rdx)
               	movq	(%rdx), %r10
               	leaq	0xc(%rcx), %r9
               	cmpq	%r9, %r10
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	%r9, (%rsp)
               	movq	%rax, %r10
               	negq	%r10
               	lock
               	xaddq	%r10, (%rdx)
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rsp), %r9
               	cmpq	%r9, %r10
               	jne	<addr>
               	movq	(%rdx), %r9
               	leaq	0x8(%rcx), %r10
               	cmpq	%r10, %r9
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x38, %rsp
               	retq
               	lock
               	subq	%r8, (%rdx)
               	movq	(%rdx), %r9
               	cmpq	%rcx, %r9
               	je	<addr>
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %r9
               	lock
               	addq	$0x48, (%r9)
               	movq	(%r9), %r9
               	addq	$0x48, %rsi
               	cmpq	%rsi, %r9
               	je	<addr>
               	movq	%rdi, %rax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x28(%rsp), %rsi
               	movl	$0x2, %edi
               	lock
               	xaddl	%edi, (%rsi)
               	cmpl	$0x5, %edi
               	jne	<addr>
               	movl	$0x1, %edi
               	negq	%rdi
               	lock
               	xaddl	%edi, (%rsi)
               	cmpl	$0x7, %edi
               	jne	<addr>
               	movl	(%rsi), %esi
               	cmpl	$0x6, %esi
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x20(%rsp), %rsi
               	lock
               	addq	%rax, (%rsi)
               	movq	0x20(%rsp), %rsi
               	subq	%rcx, %rsi
               	cmpq	$0x4, %rsi
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x38, %rsp
               	retq
               	lock
               	addq	%rax, (%rdx)
               	movq	(%rdx), %rax
               	addq	$0x4, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movq	%r8, %rax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
