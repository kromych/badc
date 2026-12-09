
addr_of_array_lvalue.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	leaq	0x10(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	addq	$0xc, %rax
               	movq	%rax, 0x38(%rsp)
               	movl	$0x2a, <rip> # <addr>
               	movl	$0x7, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x4, %eax
               	jne	<addr>
               	cmpl	$0x4, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x3, 0x18(%rsp)
               	jne	<addr>
               	cmpl	$0x2, 0x14(%rsp)
               	jne	<addr>
               	cmpl	$0x6, 0x30(%rsp)
               	jne	<addr>
               	cmpl	$0x4, 0x28(%rsp)
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	0x38(%rsp), %rax
               	cmpl	$0x5, 0x10(%rax)
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x3, 0x8(%rax)
               	jne	<addr>
               	cmpl	$0x4, 0xc(%rax)
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x4, 0xc(%rax)
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x2a, 0x5c(%rax)
               	jne	<addr>
               	cmpl	$0x7, 0x2c(%rax)
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2a, <rip> # <addr>
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	movl	0x8(%rcx), %r10d
               	movl	%r10d, 0x8(%rax)
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	movq	<rip>, %rcx # <addr>
               	addl	(%rcx), %eax
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	$0x1a, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x17, %eax
               	xorl	%ecx, %ecx
               	cmpl	$0x2a, <rip> # <addr>
               	cmoveq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x13, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x48, %rsp
               	retq
