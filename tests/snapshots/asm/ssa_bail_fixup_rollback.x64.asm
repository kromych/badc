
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
               	subq	$0x60, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movl	$0x40, %eax
               	movq	%r8, %rbp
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
               	leaq	0x30(%rsp), %rcx
               	leaq	0x40(%rcx), %r14
               	movq	%rbp, %rdx
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	leaq	<rip>, %rcx # <addr>
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	leaq	0x30(%rsp), %rdx
               	leaq	0x40(%rbx), %rsi
               	cmpq	%rdx, %rsi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rbx, %r14
               	setbe	%dil
               	movzbq	%dil, %rdi
               	orq	%rdi, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rsi
               	vmovups	(%rsi), %ymm0
               	leaq	(%rbx,%rax), %rsi
               	vmovups	%ymm0, (%rsi)
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	movzbq	0x30(%rsp,%rax), %rcx
               	movb	%cl, (%rbx,%rax)
               	incq	%rax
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
               	addq	$0x60, %rsp
               	retq

<main>:
               	subq	$0x78, %rsp
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	0x10(%rsp), %rcx
               	xorl	%eax, %eax
               	movabsq	$0x706050403020100, %r11 # imm = 0x706050403020100
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %xmm0
               	movabsq	$0xf0e0d0c0b0a0908, %r11 # imm = 0xF0E0D0C0B0A0908
               	vmovq	%r11, %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	movl	$0x10, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %xmm1
               	leaq	(%rcx,%rax), %rdx
               	movups	%xmm0, (%rdx)
               	vpaddb	%xmm1, %xmm0, %xmm0
               	addq	$0x10, %rax
               	cmpq	$0x20, %rax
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
