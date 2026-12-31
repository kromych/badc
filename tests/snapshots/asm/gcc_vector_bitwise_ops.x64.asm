
gcc_vector_bitwise_ops.x64:	file format elf64-x86-64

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

<same16>:
               	vpextrb	$0x0, %xmm0, %eax
               	movzbq	(%rdi), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	xorl	%eax, %eax
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	movzbq	0x1(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	movzbq	0x2(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	movzbq	0x3(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	movzbq	0x4(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	movzbq	0x5(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	movzbq	0x6(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	movzbq	0x7(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x8, %xmm0, %eax
               	movzbq	0x8(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0x9, %xmm0, %eax
               	movzbq	0x9(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xa, %xmm0, %eax
               	movzbq	0xa(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xb, %xmm0, %eax
               	movzbq	0xb(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xc, %xmm0, %eax
               	movzbq	0xc(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xd, %xmm0, %eax
               	movzbq	0xd(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xe, %xmm0, %eax
               	movzbq	0xe(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %eax
               	movzbq	0xf(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movl	$0x1, %eax
               	retq

<main>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movb	$-0x1, 0x10(%rsp)
               	movb	$0x0, 0x20(%rsp)
               	movb	$-0x1, 0x30(%rsp)
               	movb	$-0x2, 0x11(%rsp)
               	movb	$0x1, 0x21(%rsp)
               	movb	$-0x1, 0x31(%rsp)
               	movb	$-0x3, 0x12(%rsp)
               	movb	$0x2, 0x22(%rsp)
               	movb	$-0x1, 0x32(%rsp)
               	movb	$-0x4, 0x13(%rsp)
               	movb	$0x3, 0x23(%rsp)
               	movb	$-0x1, 0x33(%rsp)
               	movb	$0x4, 0x14(%rsp)
               	movb	$0x0, 0x24(%rsp)
               	movb	$0x4, 0x34(%rsp)
               	movb	$0x5, 0x15(%rsp)
               	movb	$0x0, 0x25(%rsp)
               	movb	$0x5, 0x35(%rsp)
               	movb	$0x6, 0x16(%rsp)
               	movb	$0x0, 0x26(%rsp)
               	movb	$0x6, 0x36(%rsp)
               	movb	$0x7, 0x17(%rsp)
               	movb	$0x0, 0x27(%rsp)
               	movb	$0x7, 0x37(%rsp)
               	movb	$-0x8, 0x18(%rsp)
               	movb	$0x0, 0x28(%rsp)
               	movb	$-0x8, 0x38(%rsp)
               	movb	$-0x7, 0x19(%rsp)
               	movb	$0x0, 0x29(%rsp)
               	movb	$-0x7, 0x39(%rsp)
               	movb	$-0x6, 0x1a(%rsp)
               	movb	$0x0, 0x2a(%rsp)
               	movb	$-0x6, 0x3a(%rsp)
               	movb	$-0x5, 0x1b(%rsp)
               	movb	$0x0, 0x2b(%rsp)
               	movb	$-0x5, 0x3b(%rsp)
               	movb	$0x3, 0x1c(%rsp)
               	movb	$0xc, 0x2c(%rsp)
               	movb	$0xf, 0x3c(%rsp)
               	movb	$0x2, 0x1d(%rsp)
               	movb	$0xd, 0x2d(%rsp)
               	movb	$0xf, 0x3d(%rsp)
               	movb	$0x1, 0x1e(%rsp)
               	movb	$0xe, 0x2e(%rsp)
               	movb	$0xf, 0x3e(%rsp)
               	movb	$0x0, 0x1f(%rsp)
               	movb	$0xf, 0x2f(%rsp)
               	movb	$0xf, 0x3f(%rsp)
               	movups	(%rsp), %xmm0
               	vpxor	<rip>, %xmm0, %xmm0
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	movups	(%rsp), %xmm0
               	vpand	<rip>, %xmm0, %xmm0
               	leaq	0x20(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
               	movups	(%rsp), %xmm0
               	vpor	<rip>, %xmm0, %xmm0
               	leaq	0x30(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x3, %eax
               	addq	$0x48, %rsp
               	retq
               	movups	(%rsp), %xmm0
               	vpxor	<rip>, %xmm0, %xmm0
               	vpxor	<rip>, %xmm0, %xmm0
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x4, %eax
               	addq	$0x48, %rsp
               	retq
               	movups	(%rsp), %xmm0
               	vpxor	<rip>, %xmm0, %xmm0
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x5, %eax
               	addq	$0x48, %rsp
               	retq
               	movups	(%rsp), %xmm0
               	vpand	<rip>, %xmm0, %xmm0
               	leaq	0x20(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x6, %eax
               	addq	$0x48, %rsp
               	retq
               	movups	(%rsp), %xmm0
               	vpor	<rip>, %xmm0, %xmm0
               	leaq	0x30(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x7, %eax
               	addq	$0x48, %rsp
               	retq
               	movups	(%rsp), %xmm0
               	vpxor	<rip>, %xmm0, %xmm0
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x8, %eax
               	addq	$0x48, %rsp
               	retq
               	vmovdqu	<rip>, %xmm0
               	vpxor	<rip>, %xmm0, %xmm0
               	vpextrb	$0x0, %xmm0, %eax
               	cmpq	$0xc9, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x48, %rsp
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	cmpq	$0xcf, %rax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	cmpq	$0xc9, %rax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	cmpq	$0xd3, %rax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	cmpq	$0xd9, %rax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	cmpq	$0xe7, %rax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	cmpq	$0xe9, %rax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	cmpq	$0xf3, %rax
               	jne	<addr>
               	vpextrb	$0x8, %xmm0, %eax
               	cmpq	$0xf9, %rax
               	jne	<addr>
               	vpextrb	$0x9, %xmm0, %eax
               	cmpq	$0xff, %rax
               	jne	<addr>
               	vpextrb	$0xa, %xmm0, %eax
               	cmpq	$0xf9, %rax
               	jne	<addr>
               	vpextrb	$0xb, %xmm0, %eax
               	cmpq	$0xf3, %rax
               	jne	<addr>
               	vpextrb	$0xc, %xmm0, %eax
               	cmpq	$0xe9, %rax
               	jne	<addr>
               	vpextrb	$0xd, %xmm0, %eax
               	cmpq	$0xe7, %rax
               	jne	<addr>
               	vpextrb	$0xe, %xmm0, %eax
               	cmpq	$0xd9, %rax
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %eax
               	cmpq	$0xd3, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
