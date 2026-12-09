
fd_set_macros.x64:	file format elf64-x86-64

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
               	subq	$0x88, %rsp
               	leaq	(%rsp), %rcx
               	movl	$0x80, %edx
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm0, (%rsi)
               	addq	$0x20, %rax
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vzeroupper
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x80, %eax
               	jl	<addr>
               	movzbq	(%rsp), %rax
               	orl	$0x1, %eax
               	orl	$0x80, %eax
               	movb	%al, (%rsp)
               	orb	$0x1, 0x1(%rsp)
               	orb	$0x10, 0xc(%rsp)
               	testb	$0x1, %al
               	jne	<addr>
               	movl	$0x2, %eax
               	addq	$0x88, %rsp
               	retq
               	movzbq	(%rsp), %rax
               	testb	$0x2, %al
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x88, %rsp
               	retq
               	leaq	(%rsp), %rdx
               	movzbq	0x6(%rsp), %rcx
               	testb	$0x4, %cl
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x88, %rsp
               	retq
               	cmpl	$0x81, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x88, %rsp
               	retq
               	movzbq	0x1(%rsp), %rcx
               	cmpl	$0x1, %ecx
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x88, %rsp
               	retq
               	movzbq	0xc(%rsp), %rsi
               	cmpl	$0x10, %esi
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x88, %rsp
               	retq
               	andl	$0xffffff7f, %eax       # imm = 0xFFFFFF7F
               	movb	%al, (%rsp)
               	testb	$-0x80, %al
               	je	<addr>
               	movl	$0x15, %eax
               	addq	$0x88, %rsp
               	retq
               	testb	$0x1, %al
               	jne	<addr>
               	movl	$0x16, %eax
               	addq	$0x88, %rsp
               	retq
               	testb	$0x1, %cl
               	jne	<addr>
               	movl	$0x17, %eax
               	addq	$0x88, %rsp
               	retq
               	orl	$0x1, %eax
               	movb	%al, (%rsp)
               	movl	$0x80, %ecx
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm0, (%rsi)
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	movzbq	(%rsp), %rax
               	testb	$0x1, %al
               	je	<addr>
               	movl	$0x19, %eax
               	addq	$0x88, %rsp
               	retq
               	movzbq	0xc(%rsp), %rax
               	testb	$0x10, %al
               	je	<addr>
               	movl	$0x1a, %eax
               	addq	$0x88, %rsp
               	retq
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x88, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x88, %rsp
               	retq
