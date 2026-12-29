
counted_loops_close_on_their_step.x64:	file format elf64-x86-64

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

<post64>:
               	xorl	%eax, %eax
               	subq	$0x1, %rsi
               	jb	<addr>
               	leaq	(%rax,%rax,4), %rax
               	incq	%rdi
               	movzbq	-0x1(%rdi), %rcx
               	addq	%rcx, %rax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<post32>:
               	xorl	%eax, %eax
               	subl	$0x1, %esi
               	jb	<addr>
               	leal	(%rax,%rax,4), %eax
               	incq	%rdi
               	movzbq	-0x1(%rdi), %rcx
               	addl	%ecx, %eax
               	subl	$0x1, %esi
               	jae	<addr>
               	retq

<post_int>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	subq	$0x1, %rsi
               	jb	<addr>
               	incq	%rdi
               	movzbq	-0x1(%rdi), %rcx
               	movq	%rsi, %rdx
               	andq	$0x7, %rdx
               	shlxq	%rdx, %rcx, %rcx
               	xorl	%ecx, %eax
               	subq	$0x1, %rsi
               	jae	<addr>
               	retq

<pre64>:
               	xorl	%eax, %eax
               	leaq	(%rax,%rax,4), %rax
               	incq	%rdi
               	movzbq	-0x1(%rdi), %rcx
               	addq	%rcx, %rax
               	subq	$0x1, %rsi
               	jne	<addr>
               	retq

<pre32>:
               	xorl	%eax, %eax
               	subl	$0x1, %esi
               	je	<addr>
               	leal	(%rax,%rax,4), %eax
               	incq	%rdi
               	movzbq	-0x1(%rdi), %rcx
               	addl	%ecx, %eax
               	subl	$0x1, %esi
               	jne	<addr>
               	retq

<kept>:
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	leaq	-0x40(%rsi), %r8
               	cmpq	$0x7fffffbf, %r8        # imm = 0x7FFFFFBF
               	ja	<addr>
               	movq	%rsi, %rcx
               	andq	$-0x20, %rcx
               	xorl	%eax, %eax
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rdi,%rax), %r8
               	vmovups	(%r8), %ymm2
               	vpsadbw	%ymm1, %ymm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	andq	$0x1f, %rsi
               	vzeroupper
               	leaq	(%rdi,%rcx), %r8
               	subq	$0x1, %rsi
               	jb	<addr>
               	movzbq	(%r8), %r8
               	addq	%r8, %rax
               	incq	%rcx
               	leaq	(%rdi,%rcx), %r8
               	subq	$0x1, %rsi
               	jae	<addr>
               	movq	%rsi, (%rdx)
               	retq

<reference>:
               	subq	$0x18, %rsp
               	movq	$0x0, 0x8(%rsp)
               	movq	$0x0, (%rsp)
               	jmp	<addr>
               	movq	0x8(%rsp), %rax
               	leaq	(%rax,%rax,4), %rax
               	movq	(%rsp), %rcx
               	movzbq	(%rdi,%rcx), %rcx
               	addq	%rcx, %rax
               	movq	%rax, 0x8(%rsp)
               	movq	(%rsp), %rax
               	incq	%rax
               	movq	%rax, (%rsp)
               	movq	(%rsp), %rax
               	cmpq	%rsi, %rax
               	jb	<addr>
               	movq	0x8(%rsp), %rax
               	addq	$0x18, %rsp
               	retq

<negatives>:
               	cmpq	$-0x7, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpq	$-0xfff, %rdi           # imm = 0xF001
               	setne	%al
               	movzbq	%al, %rax
               	shll	%eax
               	addl	%eax, %ecx
               	cmpq	$-0x1000, %rdi          # imm = 0xF000
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x2, %eax
               	addl	%eax, %ecx
               	cmpl	$-0x1, %esi
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x3, %eax
               	addl	%eax, %ecx
               	cmpq	$-0x64, %rdi
               	setl	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	addl	%ecx, %eax
               	retq

<main>:
               	subq	$0xe8, %rsp
               	xorl	%eax, %eax
               	imull	$0x1d, %eax, %edx
               	addl	$0x3, %edx
               	movb	%dl, 0x18(%rsp,%rax)
               	leal	0x1(%rax), %edx
               	imull	$0x1d, %edx, %edx
               	addl	$0x3, %edx
               	movb	%dl, 0x19(%rsp,%rax)
               	leal	0x2(%rax), %edx
               	imull	$0x1d, %edx, %edx
               	addl	$0x3, %edx
               	movb	%dl, 0x1a(%rsp,%rax)
               	leal	0x3(%rax), %edx
               	imull	$0x1d, %edx, %edx
               	addl	$0x3, %edx
               	movb	%dl, 0x1b(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0xc8, %eax
               	jl	<addr>
               	leaq	0x18(%rsp), %rdi
               	movl	$0xc8, %esi
               	callq	<addr>
               	movq	%rax, 0x8(%rsp)
               	leaq	0x18(%rsp), %rdi
               	movl	$0xc8, %esi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	cmpq	%r10, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	movzbq	0x18(%rsp), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	movl	$0xc8, %esi
               	callq	<addr>
               	movq	%rax, 0x8(%rsp)
               	leaq	0x18(%rsp), %rdi
               	movl	$0xc8, %esi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	cmpl	%r10d, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	movl	$0xc8, %esi
               	callq	<addr>
               	movq	%rax, 0x8(%rsp)
               	leaq	0x18(%rsp), %rdi
               	movl	$0xc8, %esi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	cmpq	%r10, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	movzbq	0x18(%rsp), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	movl	$0xc8, %esi
               	callq	<addr>
               	movq	%rax, 0x8(%rsp)
               	leaq	0x18(%rsp), %rdi
               	movl	$0xc7, %esi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	cmpl	%r10d, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0xe8, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0xe8, %rsp
               	retq
               	movzbq	0x18(%rsp), %rax
               	shll	$0x4, %eax
               	movzbq	0x19(%rsp), %rcx
               	shll	$0x3, %ecx
               	xorl	%ecx, %eax
               	movzbq	0x1a(%rsp), %rcx
               	shll	$0x2, %ecx
               	xorl	%ecx, %eax
               	movzbq	0x1b(%rsp), %rcx
               	shll	%ecx
               	xorl	%ecx, %eax
               	movzbq	0x1c(%rsp), %rcx
               	xorl	%ecx, %eax
               	movzbq	0x1d(%rsp), %rcx
               	shll	$0x7, %ecx
               	xorl	%ecx, %eax
               	movzbq	0x1e(%rsp), %rcx
               	shll	$0x6, %ecx
               	xorl	%ecx, %eax
               	movzbq	0x1f(%rsp), %rcx
               	shll	$0x5, %ecx
               	xorl	%ecx, %eax
               	movzbq	0x20(%rsp), %rcx
               	shll	$0x4, %ecx
               	xorl	%ecx, %eax
               	movzbq	0x21(%rsp), %rcx
               	shll	$0x3, %ecx
               	xorl	%ecx, %eax
               	movzbq	0x22(%rsp), %rcx
               	shll	$0x2, %ecx
               	xorl	%ecx, %eax
               	movzbq	0x23(%rsp), %rcx
               	shll	%ecx
               	xorl	%ecx, %eax
               	movzbq	0x24(%rsp), %rcx
               	movl	%eax, %r10d
               	xorl	%ecx, %r10d
               	movq	%r10, 0x8(%rsp)
               	leaq	0x18(%rsp), %rdi
               	movl	$0xd, %esi
               	callq	<addr>
               	cmpl	0x8(%rsp), %eax
               	jne	<addr>
               	leaq	0x18(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0xe8, %rsp
               	retq
               	movq	$0x1, 0x10(%rsp)
               	leaq	0x18(%rsp), %rdi
               	movl	$0xa, %esi
               	leaq	0x10(%rsp), %rdx
               	callq	<addr>
               	movzbq	0x18(%rsp), %rcx
               	movzbq	0x19(%rsp), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x1a(%rsp), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x1b(%rsp), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x1c(%rsp), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x1d(%rsp), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x1e(%rsp), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x1f(%rsp), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x20(%rsp), %rdx
               	addq	%rdx, %rcx
               	movzbq	0x21(%rsp), %rdx
               	addq	%rdx, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0xe8, %rsp
               	retq
               	cmpq	$-0x1, 0x10(%rsp)
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0xe8, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0xe8, %rsp
               	retq
