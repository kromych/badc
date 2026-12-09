
inline_byte_access_leaf.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	imull	$0x7, %eax, %edx
               	incl	%edx
               	andl	$0xff, %edx
               	movb	%dl, (%rsp,%rax)
               	imull	$0xd, %eax, %esi
               	addl	$0x5, %esi
               	andl	$0xff, %esi
               	movb	%sil, 0x40(%rsp,%rax)
               	leal	0x1(%rax), %esi
               	imull	$0x7, %esi, %edi
               	incl	%edi
               	andl	$0xff, %edi
               	movb	%dil, 0x1(%rsp,%rax)
               	imull	$0xd, %esi, %esi
               	addl	$0x5, %esi
               	andl	$0xff, %esi
               	movb	%sil, 0x41(%rsp,%rax)
               	leal	0x2(%rax), %esi
               	imull	$0x7, %esi, %edi
               	incl	%edi
               	andl	$0xff, %edi
               	movb	%dil, 0x2(%rsp,%rax)
               	imull	$0xd, %esi, %esi
               	addl	$0x5, %esi
               	andl	$0xff, %esi
               	movb	%sil, 0x42(%rsp,%rax)
               	leal	0x3(%rax), %esi
               	imull	$0x7, %esi, %edi
               	incl	%edi
               	andl	$0xff, %edi
               	movb	%dil, 0x3(%rsp,%rax)
               	imull	$0xd, %esi, %ecx
               	addl	$0x5, %ecx
               	andl	$0xff, %ecx
               	movb	%cl, 0x43(%rsp,%rax)
               	addq	$0x4, %rax
               	nopw	(%rax,%rax)
               	cmpl	$0x40, %eax
               	jb	<addr>
               	movq	0x40(%rsp), %rax
               	movq	%rax, %rcx
               	bswapq	%rcx
               	movabsq	$0x5121f2c39465360, %r11 # imm = 0x5121F2C39465360
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x88, %rsp
               	retq
               	movl	0x40(%rsp), %ecx
               	cmpl	$0x2c1f1205, %ecx       # imm = 0x2C1F1205
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x88, %rsp
               	retq
               	movabsq	$0x807060504030201, %rdx # imm = 0x807060504030201
               	movq	%rdx, (%rsp)
               	movzbq	(%rsp), %rdx
               	cmpl	$0x1, %edx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rdx
               	cmpl	$0x8, %edx
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x88, %rsp
               	retq
               	bswapq	%rax
               	addq	%rcx, %rax
               	movabsq	$0x102030405060708, %r11 # imm = 0x102030405060708
               	xorq	%r11, %rax
               	bswapq	%rax
               	movq	%rax, (%rsp)
               	movq	0x8(%rsp), %rax
               	bswapq	%rax
               	movq	0x48(%rsp), %rcx
               	bswapq	%rcx
               	movl	0x44(%rsp), %edx
               	addq	%rdx, %rcx
               	xorq	%rcx, %rax
               	bswapq	%rax
               	movq	%rax, 0x8(%rsp)
               	movq	0x10(%rsp), %rax
               	bswapq	%rax
               	movq	0x50(%rsp), %rcx
               	bswapq	%rcx
               	movl	0x48(%rsp), %edx
               	addq	%rdx, %rcx
               	xorq	%rcx, %rax
               	bswapq	%rax
               	movq	%rax, 0x10(%rsp)
               	movq	0x18(%rsp), %rax
               	bswapq	%rax
               	movq	0x58(%rsp), %rcx
               	bswapq	%rcx
               	movl	0x4c(%rsp), %edx
               	addq	%rdx, %rcx
               	xorq	%rcx, %rax
               	bswapq	%rax
               	movq	%rax, 0x18(%rsp)
               	movq	0x20(%rsp), %rax
               	bswapq	%rax
               	movq	0x60(%rsp), %rcx
               	bswapq	%rcx
               	movl	0x50(%rsp), %edx
               	addq	%rdx, %rcx
               	xorq	%rcx, %rax
               	bswapq	%rax
               	movq	%rax, 0x20(%rsp)
               	movq	0x28(%rsp), %rax
               	bswapq	%rax
               	movq	0x68(%rsp), %rcx
               	bswapq	%rcx
               	movl	0x54(%rsp), %edx
               	addq	%rdx, %rcx
               	xorq	%rcx, %rax
               	bswapq	%rax
               	movq	%rax, 0x28(%rsp)
               	movq	0x30(%rsp), %rax
               	bswapq	%rax
               	movq	0x70(%rsp), %rcx
               	bswapq	%rcx
               	movl	0x58(%rsp), %edx
               	addq	%rdx, %rcx
               	xorq	%rcx, %rax
               	bswapq	%rax
               	movq	%rax, 0x30(%rsp)
               	movq	0x38(%rsp), %rax
               	bswapq	%rax
               	movq	0x78(%rsp), %rcx
               	bswapq	%rcx
               	movl	0x5c(%rsp), %edx
               	addq	%rdx, %rcx
               	xorq	%rcx, %rax
               	bswapq	%rax
               	movq	%rax, 0x38(%rsp)
               	movq	(%rsp), %rax
               	bswapq	%rax
               	movabsq	$0x4101c286063626d, %r11 # imm = 0x4101C286063626D
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x88, %rsp
               	retq
               	movl	$0x1, %edx
               	movq	%rdx, %rcx
               	shlq	$0x3, %rcx
               	imull	$0x7, %ecx, %eax
               	incl	%eax
               	andq	$0xff, %rax
               	shlq	$0x8, %rax
               	leal	0x1(%rcx), %esi
               	imull	$0x7, %esi, %esi
               	incl	%esi
               	andq	$0xff, %rsi
               	orq	%rsi, %rax
               	shlq	$0x8, %rax
               	leal	0x2(%rcx), %esi
               	imull	$0x7, %esi, %esi
               	incl	%esi
               	andq	$0xff, %rsi
               	orq	%rsi, %rax
               	shlq	$0x8, %rax
               	leal	0x3(%rcx), %esi
               	imull	$0x7, %esi, %esi
               	incl	%esi
               	andq	$0xff, %rsi
               	orq	%rsi, %rax
               	shlq	$0x8, %rax
               	leal	0x4(%rcx), %esi
               	imull	$0x7, %esi, %esi
               	incl	%esi
               	andq	$0xff, %rsi
               	orq	%rsi, %rax
               	shlq	$0x8, %rax
               	leal	0x5(%rcx), %esi
               	imull	$0x7, %esi, %esi
               	incl	%esi
               	andq	$0xff, %rsi
               	orq	%rsi, %rax
               	shlq	$0x8, %rax
               	leal	0x6(%rcx), %esi
               	imull	$0x7, %esi, %esi
               	incl	%esi
               	andq	$0xff, %rsi
               	orq	%rsi, %rax
               	shlq	$0x8, %rax
               	leal	0x7(%rcx), %esi
               	imull	$0x7, %esi, %esi
               	incl	%esi
               	andq	$0xff, %rsi
               	orq	%rsi, %rax
               	leaq	0x40(%rsp), %rsi
               	leaq	(%rsi,%rcx), %rdi
               	movq	(%rdi), %rdi
               	bswapq	%rdi
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	addq	%r8, %rsi
               	movl	(%rsi), %esi
               	leaq	(%rsp), %r8
               	addq	%r8, %rcx
               	movq	(%rcx), %rcx
               	bswapq	%rcx
               	addq	%rdi, %rsi
               	xorq	%rsi, %rax
               	cmpq	%rax, %rcx
               	jne	<addr>
               	incq	%rdx
               	cmpl	$0x8, %edx
               	jb	<addr>
               	xorl	%eax, %eax
               	addq	$0x88, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x88, %rsp
               	retq
