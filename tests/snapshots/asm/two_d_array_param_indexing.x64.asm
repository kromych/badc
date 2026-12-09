
two_d_array_param_indexing.x64:	file format elf64-x86-64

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
               	subq	$0x408, %rsp            # imm = 0x408
               	xorl	%eax, %eax
               	leaq	(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	addq	%rcx, %rdx
               	movl	$0x0, (%rdx)
               	leaq	0x1(%rax), %rdx
               	shlq	$0x2, %rdx
               	addq	%rdx, %rcx
               	movl	$0x0, (%rcx)
               	leaq	0x2(%rax), %rcx
               	leaq	(%rsp), %rdx
               	shlq	$0x2, %rcx
               	addq	%rdx, %rcx
               	movl	$0x0, (%rcx)
               	leaq	0x3(%rax), %rcx
               	shlq	$0x2, %rcx
               	addq	%rcx, %rdx
               	movw	$0x0, (%rdx)
               	leaq	(%rsp), %rdx
               	addq	%rdx, %rcx
               	movw	$0x0, 0x2(%rcx)
               	addq	$0x4, %rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jl	<addr>
               	movl	$0x101234, 0x14(%rsp)   # imm = 0x101234
               	xorl	%eax, %eax
               	leaq	0x388(%rsp), %rcx
               	imulq	$0xc, %rax, %rdx
               	addq	%rdx, %rcx
               	imull	$0x64, %eax, %edx
               	movl	%edx, (%rcx)
               	leal	0x1(%rdx), %esi
               	movl	%esi, 0x4(%rcx)
               	addl	$0x2, %edx
               	movl	%edx, 0x8(%rcx)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0xa, %eax
               	jl	<addr>
               	movl	0x3dc(%rsp), %eax
               	movl	0x3e0(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	0x3e4(%rsp), %ecx
               	addl	%ecx, %eax
               	cmpl	$0x837, %eax            # imm = 0x837
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x408, %rsp            # imm = 0x408
               	retq
               	xorl	%eax, %eax
               	leaq	0x3e0(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	leal	0x41(%rax), %esi
               	movb	%sil, 0x3e0(%rsp,%rdx)
               	addq	%rdx, %rcx
               	leal	0x42(%rax), %edx
               	movb	%dl, 0x1(%rcx)
               	leal	0x43(%rax), %edx
               	movb	%dl, 0x2(%rcx)
               	leal	0x44(%rax), %edx
               	movb	%dl, 0x3(%rcx)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsbq	0x3ec(%rsp), %rax
               	movsbq	0x3ed(%rsp), %rcx
               	addl	%ecx, %eax
               	movsbq	0x3ee(%rsp), %rcx
               	addl	%ecx, %eax
               	movsbq	0x3ef(%rsp), %rcx
               	addl	%ecx, %eax
               	cmpl	$0x116, %eax            # imm = 0x116
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x408, %rsp            # imm = 0x408
               	retq
               	xorl	%eax, %eax
               	addq	$0x408, %rsp            # imm = 0x408
               	retq
