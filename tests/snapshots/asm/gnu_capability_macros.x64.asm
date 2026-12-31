
gnu_capability_macros.x64:	file format elf64-x86-64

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
               	subq	$0x68, %rsp
               	xorl	%edx, %edx
               	movb	%dl, 0x18(%rsp)
               	leaq	0x18(%rsp), %rax
               	movl	$0x1, %ecx
               	movq	%rcx, %rsi
               	xchgb	%sil, (%rax)
               	movsbq	%sil, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	cmpb	$0x1, 0x18(%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	%rcx, %rsi
               	xchgb	%sil, (%rax)
               	movsbq	%sil, %rsi
               	testl	%esi, %esi
               	jne	<addr>
               	movl	$0x5, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	%rdx, %r10
               	xchgb	%r10b, (%rax)
               	cmpb	$0x0, 0x18(%rsp)
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	movb	%cl, 0x20(%rsp)
               	movw	%cx, 0x28(%rsp)
               	movl	%ecx, 0x30(%rsp)
               	movq	%rcx, 0x38(%rsp)
               	leaq	0x20(%rsp), %rdi
               	movl	$0x2, %esi
               	movzbq	%cl, %rax
               	lock
               	cmpxchgb	%sil, (%rdi)
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpb	$0x2, 0x20(%rsp)
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x68, %rsp
               	retq
               	leaq	0x28(%rsp), %rdi
               	movzwl	%cx, %eax
               	lock		cmpxchgw	%si, (%rdi)
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpw	$0x2, 0x28(%rsp)
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x68, %rsp
               	retq
               	leaq	0x30(%rsp), %rdi
               	movl	%ecx, %eax
               	lock
               	cmpxchgl	%esi, (%rdi)
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x2, 0x30(%rsp)
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x68, %rsp
               	retq
               	leaq	0x38(%rsp), %rdi
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	$0x1, %rax
               	jne	<addr>
               	cmpq	$0x2, 0x38(%rsp)
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x68, %rsp
               	retq
               	leaq	(%rsp), %rax
               	movq	%rcx, (%rsp)
               	movq	%rdx, 0x8(%rsp)
               	leaq	0x40(%rsp), %rdi
               	movq	%rcx, 0x40(%rsp)
               	movq	%rdx, 0x48(%rsp)
               	leaq	0x50(%rsp), %rcx
               	movq	%rsi, 0x50(%rsp)
               	movq	%rdx, 0x58(%rsp)
               	movq	%rdi, %r10
               	movq	%r10, -0x40(%rsp)
               	movq	%rcx, %r10
               	movq	%rax, %r11
               	movq	%rbx, -0x48(%rsp)
               	movq	%rdx, -0x50(%rsp)
               	movq	(%r10), %rbx
               	movq	0x8(%r10), %rcx
               	movq	-0x40(%rsp), %r10
               	movq	(%r10), %rax
               	movq	0x8(%r10), %rdx
               	lock
               	cmpxchg16b	(%r11)
               	je	<addr>
               	movq	%rax, (%r10)
               	movq	%rdx, 0x8(%r10)
               	sete	%cl
               	movzbq	%cl, %r10
               	movq	-0x50(%rsp), %rdx
               	movq	-0x48(%rsp), %rbx
               	movq	%r10, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movq	(%rsp), %rax
               	movq	0x8(%rsp), %rcx
               	xorq	$0x2, %rax
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x68, %rsp
               	retq
               	movq	%rdx, %rax
               	addq	$0x68, %rsp
               	retq
