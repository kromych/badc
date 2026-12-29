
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
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	$0x0, 0x10(%rsp)
               	movq	$0x0, 0x18(%rsp)
               	movzbq	(%rcx), %rax
               	movb	%al, 0x10(%rsp)
               	movzbq	0x1(%rcx), %rax
               	movb	%al, 0x11(%rsp)
               	movzbq	0x2(%rcx), %rax
               	movb	%al, 0x12(%rsp)
               	movzbq	0x3(%rcx), %rax
               	movb	%al, 0x13(%rsp)
               	movzbq	0x4(%rcx), %rax
               	movb	%al, 0x14(%rsp)
               	movzbq	0x5(%rcx), %rax
               	movb	%al, 0x15(%rsp)
               	movzbq	0x6(%rcx), %rax
               	movb	%al, 0x16(%rsp)
               	movzbq	0x7(%rcx), %rax
               	movb	%al, 0x17(%rsp)
               	movq	%r8, %rdx
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	leaq	<rip>, %rcx # <addr>
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	leaq	0x20(%rsp), %rdx
               	leaq	0x40(%rbx), %rsi
               	leaq	0x40(%rdx), %rdi
               	cmpq	%rdx, %rsi
               	setbe	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rbx, %rdi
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
               	movzbq	%cs:0x20(%rsp,%rax), %rcx
               	movb	%cl, %cs:(%rbx,%rax)
               	incq	%rax
               	cmpl	$0x40, %eax
               	jb	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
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
               	vmovdqu	<rip>, %xmm0 # <addr>
               	leaq	(%rcx,%rax), %rdx
               	movups	%xmm0, (%rdx)
               	vpaddb	<rip>, %xmm0, %xmm0 # <addr>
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
