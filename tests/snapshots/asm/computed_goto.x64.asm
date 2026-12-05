
computed_goto.x64:	file format elf64-x86-64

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

<interp>:
               	subq	$0x28, %rsp
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, 0x8(%rsp)
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, 0x10(%rsp)
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, 0x18(%rsp)
               	movl	$0x1, %ecx
               	movslq	(%rdi), %rsi
               	movq	0x8(%rsp,%rsi,8), %rdx
               	jmpq	*%rdx
               	leaq	0x1(%rcx), %rdx
               	movl	(%rdi,%rcx,4), %esi
               	addq	%rsi, %rax
               	leaq	0x1(%rdx), %r8
               	movslq	0x4(%rdi,%rcx,4), %rcx
               	movq	0x8(%rsp,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	leaq	0x1(%rcx), %rdx
               	movl	(%rdi,%rcx,4), %esi
               	subq	%rsi, %rax
               	leaq	0x1(%rdx), %r8
               	movslq	0x4(%rdi,%rcx,4), %rcx
               	movq	0x8(%rsp,%rcx,8), %rdx
               	movq	%r8, %rcx
               	jmpq	*%rdx
               	addq	$0x28, %rsp
               	retq

<main>:
               	subq	$0x28, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movq	0x10(%rax), %r10
               	movq	%r10, 0x10(%rdi)
               	movl	0x18(%rax), %r10d
               	movl	%r10d, 0x18(%rdi)
               	callq	<addr>
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
