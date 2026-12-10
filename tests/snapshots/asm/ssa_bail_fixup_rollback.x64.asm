
ssa_bail_fixup_rollback.x64:	file format elf64-x86-64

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

<core>:
               	movb	$0x4d, (%rdi)
               	retq

<stream_xor>:
               	subq	$0x58, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movl	$0x40, %eax
               	movq	%r8, %r14
               	movq	$0x0, 0x20(%rsp)
               	movq	$0x0, 0x28(%rsp)
               	movzbq	(%rcx), %rdx
               	movb	%dl, 0x20(%rsp)
               	movzbq	0x1(%rcx), %rdx
               	movb	%dl, 0x21(%rsp)
               	movzbq	0x2(%rcx), %rdx
               	movb	%dl, 0x22(%rsp)
               	movzbq	0x3(%rcx), %rdx
               	movb	%dl, 0x23(%rsp)
               	movzbq	0x4(%rcx), %rdx
               	movb	%dl, 0x24(%rsp)
               	movzbq	0x5(%rcx), %rdx
               	movb	%dl, 0x25(%rsp)
               	movzbq	0x6(%rcx), %rdx
               	movb	%dl, 0x26(%rsp)
               	movzbq	0x7(%rcx), %rcx
               	movb	%cl, 0x27(%rsp)
               	movl	$0x40, %ebp
               	andq	$-0x20, %rbp
               	leaq	0x30(%rsp), %rcx
               	leaq	(%rcx,%rbp), %r15
               	movq	%r14, %rdx
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	leaq	<rip>, %rcx # <addr>
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	cmpl	$0x40, %ecx
               	jb	<addr>
               	leaq	0x30(%rsp), %rcx
               	leaq	(%rbx,%rbp), %rdx
               	cmpq	%rcx, %rdx
               	setbe	%dl
               	movzbq	%dl, %rdx
               	cmpq	%rbx, %r15
               	setbe	%sil
               	movzbq	%sil, %rsi
               	orq	%rsi, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rcx,%rax), %rdx
               	vmovups	(%rdx), %ymm0
               	leaq	(%rbx,%rax), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rax
               	cmpq	%rbp, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rbp, %rax
               	cmpl	$0x40, %eax
               	jae	<addr>
               	movzbq	0x30(%rsp,%rax), %rcx
               	movb	%cl, (%rbx,%rax)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x40, %eax
               	jb	<addr>
               	xorl	%eax, %eax
               	addq	$0x40, %rbx
               	cmpl	$0x40, %eax
               	jae	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x58, %rsp
               	retq

<main>:
               	subq	$0x78, %rsp
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	movl	$0x20, %ecx
               	leaq	0x10(%rsp), %rdx
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vpinsrb	$0x1, %esi, %xmm0, %xmm0
               	movl	$0x2, %esi
               	vpinsrb	$0x2, %esi, %xmm0, %xmm0
               	movl	$0x3, %esi
               	vpinsrb	$0x3, %esi, %xmm0, %xmm0
               	movl	$0x4, %esi
               	vpinsrb	$0x4, %esi, %xmm0, %xmm0
               	movl	$0x5, %esi
               	vpinsrb	$0x5, %esi, %xmm0, %xmm0
               	movl	$0x6, %esi
               	vpinsrb	$0x6, %esi, %xmm0, %xmm0
               	movl	$0x7, %esi
               	vpinsrb	$0x7, %esi, %xmm0, %xmm0
               	movl	$0x8, %esi
               	vpinsrb	$0x8, %esi, %xmm0, %xmm0
               	movl	$0x9, %esi
               	vpinsrb	$0x9, %esi, %xmm0, %xmm0
               	movl	$0xa, %esi
               	vpinsrb	$0xa, %esi, %xmm0, %xmm0
               	movl	$0xb, %esi
               	vpinsrb	$0xb, %esi, %xmm0, %xmm0
               	movl	$0xc, %esi
               	vpinsrb	$0xc, %esi, %xmm0, %xmm0
               	movl	$0xd, %esi
               	vpinsrb	$0xd, %esi, %xmm0, %xmm0
               	movl	$0xe, %esi
               	vpinsrb	$0xe, %esi, %xmm0, %xmm0
               	movl	$0xf, %esi
               	vpinsrb	$0xf, %esi, %xmm0, %xmm0
               	movl	$0x10, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %xmm1
               	leaq	(%rdx,%rax), %rsi
               	movups	%xmm0, (%rsi)
               	vpaddb	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	0x30(%rsp), %rdi
               	xorl	%esi, %esi
               	movl	$0x40, %edx
               	leaq	0x8(%rsp), %rcx
               	leaq	0x10(%rsp), %r8
               	callq	<addr>
               	movzbq	0x30(%rsp), %rax
               	xorl	%ecx, %ecx
               	movl	$0x1, %edx
               	cmpl	$0x4d, %eax
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	addq	$0x78, %rsp
               	retq
