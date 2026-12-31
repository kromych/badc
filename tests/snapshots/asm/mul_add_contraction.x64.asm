
mul_add_contraction.x64:	file format elf64-x86-64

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
               	xorl	%edx, %edx
               	leaq	<rip>, %r9 # <addr>
               	imulq	$0x18, %rdx, %rax
               	leaq	(%r9,%rax), %rcx
               	movl	(%rcx), %eax
               	movl	0x4(%rcx), %edi
               	movl	0x8(%rcx), %esi
               	imull	%edi, %eax
               	leal	(%rsi,%rax), %edi
               	movl	0xc(%rcx), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	%esi, %edi
               	subl	%eax, %edi
               	movl	0x10(%rcx), %r8d
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movl	%eax, %r10d
               	subl	%esi, %r10d
               	cmpl	0x14(%rcx), %r10d
               	jne	<addr>
               	movl	%edi, %ecx
               	xorl	%eax, %ecx
               	xorl	%r8d, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	nopl	(%rax)
               	cmpl	%r8d, %edi
               	jne	<addr>
               	incq	%rdx
               	cmpl	$0x7, %edx
               	jb	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0xf, %eax
               	retq
               	movl	$0xe, %eax
               	retq
               	movl	$0xd, %eax
               	retq
               	movl	$0xc, %eax
               	retq
               	movl	$0xb, %eax
               	retq
               	movl	$0xa, %eax
               	retq
