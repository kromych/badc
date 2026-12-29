
constant_vectors.x64:	file format elf64-x86-64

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

<integers>:
               	subq	$0x68, %rsp
               	leaq	%cs:(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x18(%rsp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x10(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm4
               	vpaddb	%xmm4, %xmm0, %xmm4
               	movups	%xmm4, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm4
               	vpaddb	%xmm4, %xmm0, %xmm4
               	movups	%xmm4, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm4
               	vpsubb	%xmm0, %xmm4, %xmm4
               	movups	%xmm4, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm4
               	vpsubb	%xmm0, %xmm4, %xmm4
               	movups	%xmm4, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm4
               	vpsubb	%xmm4, %xmm0, %xmm4
               	movups	%xmm4, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm4
               	vpsubb	%xmm4, %xmm0, %xmm4
               	movups	%xmm4, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x20(%rsp), %rcx
               	leaq	(%rsp), %rdx
               	vpextrb	$0x0, %xmm0, %eax
               	imull	$0xf, %eax, %eax
               	movb	%al, (%rsp)
               	vpextrb	$0x1, %xmm0, %eax
               	imull	$0xe, %eax, %eax
               	movb	%al, 0x1(%rsp)
               	vpextrb	$0x2, %xmm0, %eax
               	imull	$0xd, %eax, %eax
               	movb	%al, 0x2(%rsp)
               	vpextrb	$0x3, %xmm0, %eax
               	imull	$0xc, %eax, %eax
               	movb	%al, 0x3(%rsp)
               	vpextrb	$0x4, %xmm0, %eax
               	imull	$0xb, %eax, %eax
               	movb	%al, 0x4(%rsp)
               	vpextrb	$0x5, %xmm0, %eax
               	imull	$0xa, %eax, %eax
               	movb	%al, 0x5(%rsp)
               	vpextrb	$0x6, %xmm0, %eax
               	leal	(%rax,%rax,8), %eax
               	movb	%al, 0x6(%rsp)
               	vpextrb	$0x7, %xmm0, %eax
               	shll	$0x3, %eax
               	movb	%al, 0x7(%rsp)
               	vpextrb	$0x8, %xmm0, %eax
               	imull	$0x7, %eax, %eax
               	movb	%al, 0x8(%rsp)
               	vpextrb	$0x9, %xmm0, %eax
               	imull	$0x6, %eax, %eax
               	movb	%al, 0x9(%rsp)
               	vpextrb	$0xa, %xmm0, %eax
               	leal	(%rax,%rax,4), %eax
               	movb	%al, 0xa(%rsp)
               	vpextrb	$0xb, %xmm0, %eax
               	shll	$0x2, %eax
               	movb	%al, 0xb(%rsp)
               	vpextrb	$0xc, %xmm0, %eax
               	leal	(%rax,%rax,2), %eax
               	movb	%al, 0xc(%rsp)
               	vpextrb	$0xd, %xmm0, %eax
               	shll	%eax
               	movb	%al, 0xd(%rsp)
               	vpextrb	$0xe, %xmm0, %eax
               	movb	%al, 0xe(%rsp)
               	xorl	%eax, %eax
               	movb	%al, 0xf(%rsp)
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x30(%rsp), %rcx
               	leaq	(%rsp), %rsi
               	movzbq	0x10(%rsp), %rdx
               	vpextrb	$0x0, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, (%rsp)
               	movzbq	0x11(%rsp), %rdx
               	vpextrb	$0x1, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0x1(%rsp)
               	movzbq	0x12(%rsp), %rdx
               	vpextrb	$0x2, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0x2(%rsp)
               	movzbq	0x13(%rsp), %rdx
               	vpextrb	$0x3, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0x3(%rsp)
               	movzbq	0x14(%rsp), %rdx
               	vpextrb	$0x4, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0x4(%rsp)
               	movzbq	0x15(%rsp), %rdx
               	vpextrb	$0x5, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0x5(%rsp)
               	movzbq	0x16(%rsp), %rdx
               	vpextrb	$0x6, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0x6(%rsp)
               	movzbq	0x17(%rsp), %rdx
               	vpextrb	$0x7, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0x7(%rsp)
               	movzbq	0x18(%rsp), %rdx
               	vpextrb	$0x8, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0x8(%rsp)
               	movzbq	0x19(%rsp), %rdx
               	vpextrb	$0x9, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0x9(%rsp)
               	movzbq	0x1a(%rsp), %rdx
               	vpextrb	$0xa, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0xa(%rsp)
               	movzbq	0x1b(%rsp), %rdx
               	vpextrb	$0xb, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0xb(%rsp)
               	movzbq	0x1c(%rsp), %rdx
               	vpextrb	$0xc, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0xc(%rsp)
               	movzbq	0x1d(%rsp), %rdx
               	vpextrb	$0xd, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0xd(%rsp)
               	movzbq	0x1e(%rsp), %rdx
               	vpextrb	$0xe, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0xe(%rsp)
               	movzbq	0x1f(%rsp), %rdx
               	vpextrb	$0xf, %xmm0, %edi
               	imull	%edi, %edx
               	movb	%dl, 0xf(%rsp)
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rcx)
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x18(%rsp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x10(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm4
               	vpaddb	%xmm4, %xmm0, %xmm4
               	movups	%xmm4, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm4
               	vpaddb	%xmm4, %xmm0, %xmm4
               	movups	%xmm4, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm4
               	vpsubb	%xmm0, %xmm4, %xmm4
               	movups	%xmm4, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm4
               	vpsubb	%xmm0, %xmm4, %xmm4
               	movups	%xmm4, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm4
               	vpsubb	%xmm4, %xmm0, %xmm4
               	movups	%xmm4, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm4
               	vpsubb	%xmm4, %xmm0, %xmm4
               	movups	%xmm4, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0x20(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vpextrb	$0x0, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, (%rsp)
               	vpextrb	$0x1, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0x1(%rsp)
               	vpextrb	$0x2, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0x2(%rsp)
               	vpextrb	$0x3, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0x3(%rsp)
               	vpextrb	$0x4, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0x4(%rsp)
               	vpextrb	$0x5, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0x5(%rsp)
               	vpextrb	$0x6, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0x6(%rsp)
               	vpextrb	$0x7, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0x7(%rsp)
               	vpextrb	$0x8, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0x8(%rsp)
               	vpextrb	$0x9, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0x9(%rsp)
               	vpextrb	$0xa, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0xa(%rsp)
               	vpextrb	$0xb, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0xb(%rsp)
               	vpextrb	$0xc, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0xc(%rsp)
               	vpextrb	$0xd, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0xd(%rsp)
               	vpextrb	$0xe, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0xe(%rsp)
               	vpextrb	$0xf, %xmm0, %edx
               	imull	$0x7, %edx, %edx
               	movb	%dl, 0xf(%rsp)
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x30(%rsp), %rcx
               	leaq	(%rsp), %rdx
               	movzbq	0x10(%rsp), %rax
               	vpextrb	$0x0, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, (%rsp)
               	movzbq	0x11(%rsp), %rax
               	vpextrb	$0x1, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0x1(%rsp)
               	movzbq	0x12(%rsp), %rax
               	vpextrb	$0x2, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0x2(%rsp)
               	movzbq	0x13(%rsp), %rax
               	vpextrb	$0x3, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0x3(%rsp)
               	movzbq	0x14(%rsp), %rax
               	vpextrb	$0x4, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0x4(%rsp)
               	movzbq	0x15(%rsp), %rax
               	vpextrb	$0x5, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0x5(%rsp)
               	movzbq	0x16(%rsp), %rax
               	vpextrb	$0x6, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0x6(%rsp)
               	movzbq	0x17(%rsp), %rax
               	vpextrb	$0x7, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0x7(%rsp)
               	movzbq	0x18(%rsp), %rax
               	vpextrb	$0x8, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0x8(%rsp)
               	movzbq	0x19(%rsp), %rax
               	vpextrb	$0x9, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0x9(%rsp)
               	movzbq	0x1a(%rsp), %rax
               	vpextrb	$0xa, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0xa(%rsp)
               	movzbq	0x1b(%rsp), %rax
               	vpextrb	$0xb, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0xb(%rsp)
               	movzbq	0x1c(%rsp), %rax
               	vpextrb	$0xc, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0xc(%rsp)
               	movzbq	0x1d(%rsp), %rax
               	vpextrb	$0xd, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0xd(%rsp)
               	movzbq	0x1e(%rsp), %rax
               	vpextrb	$0xe, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0xe(%rsp)
               	movzbq	0x1f(%rsp), %rax
               	vpextrb	$0xf, %xmm0, %esi
               	imull	%esi, %eax
               	movb	%al, 0xf(%rsp)
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x10(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovd	%xmm1, %ecx
               	vpextrd	$0x1, %xmm1, %eax
               	shll	%eax
               	vpextrd	$0x2, %xmm1, %edx
               	leal	(%rdx,%rdx,2), %edx
               	vpextrd	$0x3, %xmm1, %esi
               	imull	$0x89abcdef, %esi, %esi # imm = 0x89ABCDEF
               	movl	%ecx, 0x30(%rsp)
               	movl	%eax, 0x34(%rsp)
               	movl	%edx, 0x38(%rsp)
               	movl	%esi, 0x3c(%rsp)
               	movl	0x20(%rsp), %eax
               	vmovd	%xmm1, %ecx
               	imull	%ecx, %eax
               	movl	0x24(%rsp), %ecx
               	vpextrd	$0x1, %xmm1, %edx
               	imull	%edx, %ecx
               	movl	0x28(%rsp), %edx
               	vpextrd	$0x2, %xmm1, %esi
               	imull	%esi, %edx
               	movl	0x2c(%rsp), %esi
               	vpextrd	$0x3, %xmm1, %r9d
               	imull	%r9d, %esi
               	movl	%eax, (%rsp)
               	movl	%ecx, 0x4(%rsp)
               	movl	%edx, 0x8(%rsp)
               	movl	%esi, 0xc(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rcx
               	movzbq	(%rsp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0x10(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x10(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovd	%xmm1, %eax
               	imull	$0x12345, %eax, %eax    # imm = 0x12345
               	vpextrd	$0x1, %xmm1, %ecx
               	imull	$0x12345, %ecx, %ecx    # imm = 0x12345
               	vpextrd	$0x2, %xmm1, %edx
               	imull	$0x12345, %edx, %edx    # imm = 0x12345
               	vpextrd	$0x3, %xmm1, %esi
               	imull	$0x12345, %esi, %esi    # imm = 0x12345
               	movl	%eax, 0x30(%rsp)
               	movl	%ecx, 0x34(%rsp)
               	movl	%edx, 0x38(%rsp)
               	movl	%esi, 0x3c(%rsp)
               	movl	0x20(%rsp), %eax
               	vmovd	%xmm1, %ecx
               	imull	%ecx, %eax
               	movl	0x24(%rsp), %ecx
               	vpextrd	$0x1, %xmm1, %edx
               	imull	%edx, %ecx
               	movl	0x28(%rsp), %edx
               	vpextrd	$0x2, %xmm1, %esi
               	imull	%esi, %edx
               	movl	0x2c(%rsp), %esi
               	vpextrd	$0x3, %xmm1, %r9d
               	imull	%r9d, %esi
               	movl	%eax, (%rsp)
               	movl	%ecx, 0x4(%rsp)
               	movl	%edx, 0x8(%rsp)
               	movl	%esi, 0xc(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rcx
               	movzbq	(%rsp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x10(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovd	%xmm1, %eax
               	imull	$-0x1, %eax, %eax
               	vpextrd	$0x1, %xmm1, %ecx
               	imull	$-0x1, %ecx, %ecx
               	vpextrd	$0x2, %xmm1, %edx
               	imull	$-0x1, %edx, %edx
               	vpextrd	$0x3, %xmm1, %esi
               	imull	$-0x1, %esi, %esi
               	movl	%eax, 0x30(%rsp)
               	movl	%ecx, 0x34(%rsp)
               	movl	%edx, 0x38(%rsp)
               	movl	%esi, 0x3c(%rsp)
               	movl	0x20(%rsp), %eax
               	vmovd	%xmm1, %ecx
               	imull	%ecx, %eax
               	movl	0x24(%rsp), %ecx
               	vpextrd	$0x1, %xmm1, %edx
               	imull	%edx, %ecx
               	movl	0x28(%rsp), %edx
               	vpextrd	$0x2, %xmm1, %esi
               	imull	%esi, %edx
               	movl	0x2c(%rsp), %esi
               	vpextrd	$0x3, %xmm1, %r9d
               	imull	%r9d, %esi
               	movl	%eax, (%rsp)
               	movl	%ecx, 0x4(%rsp)
               	movl	%edx, 0x8(%rsp)
               	movl	%esi, 0xc(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rcx
               	movzbq	(%rsp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0x10(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %cs:0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x10(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	$0x0, 0x30(%rsp)
               	movq	$0x0, 0x38(%rsp)
               	movl	0x20(%rsp), %ecx
               	vmovd	%xmm1, %edx
               	imull	%edx, %ecx
               	movl	0x24(%rsp), %edx
               	vpextrd	$0x1, %xmm1, %esi
               	imull	%esi, %edx
               	movl	0x28(%rsp), %esi
               	vpextrd	$0x2, %xmm1, %edi
               	imull	%edi, %esi
               	movl	0x2c(%rsp), %edi
               	vpextrd	$0x3, %xmm1, %r10d
               	imull	%r10d, %edi
               	movl	%ecx, (%rsp)
               	movl	%edx, 0x4(%rsp)
               	movl	%esi, 0x8(%rsp)
               	movl	%edi, 0xc(%rsp)
               	movzbq	0x30(%rsp,%rax), %rcx
               	movzbq	(%rsp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0x10(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x10(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubq	%xmm2, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubq	%xmm2, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovq	%xmm2, %rax
               	movabsq	$0x123456789abcdef, %rcx # imm = 0x123456789ABCDEF
               	imulq	%rax, %rcx
               	xorl	%eax, %eax
               	movq	%rcx, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movq	0x20(%rsp), %rcx
               	vmovq	%xmm2, %rdx
               	imulq	%rdx, %rcx
               	movq	0x28(%rsp), %rdx
               	vpextrq	$0x1, %xmm2, %r8
               	imulq	%r8, %rdx
               	movq	%rcx, (%rsp)
               	movq	%rdx, 0x8(%rsp)
               	movzbq	0x30(%rsp,%rax), %rcx
               	movzbq	(%rsp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x10(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubq	%xmm2, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubq	%xmm2, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	vpextrq	$0x1, %xmm2, %rcx
               	movabsq	$0x123456789abcdef, %r11 # imm = 0x123456789ABCDEF
               	imulq	%r11, %rcx
               	movq	%rax, 0x30(%rsp)
               	movq	%rcx, 0x38(%rsp)
               	movq	0x20(%rsp), %rcx
               	vmovq	%xmm2, %rdx
               	imulq	%rdx, %rcx
               	movq	0x28(%rsp), %rdx
               	vpextrq	$0x1, %xmm2, %r8
               	imulq	%r8, %rdx
               	movq	%rcx, (%rsp)
               	movq	%rdx, 0x8(%rsp)
               	movzbq	0x30(%rsp,%rax), %rcx
               	movzbq	(%rsp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x10(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubq	%xmm2, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubq	%xmm2, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovq	%xmm2, %rax
               	movq	%rax, %rcx
               	negq	%rcx
               	xorl	%eax, %eax
               	movq	%rcx, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movq	0x20(%rsp), %rcx
               	vmovq	%xmm2, %rdx
               	imulq	%rdx, %rcx
               	movq	0x28(%rsp), %rdx
               	vpextrq	$0x1, %xmm2, %r8
               	imulq	%r8, %rdx
               	movq	%rcx, (%rsp)
               	movq	%rdx, 0x8(%rsp)
               	movzbq	0x30(%rsp,%rax), %rcx
               	movzbq	(%rsp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x10(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x10(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpaddq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubq	%xmm2, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubq	%xmm2, %xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x10(%rsp), %xmm0
               	vpsubq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vpsubq	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, (%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x30(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovq	%xmm2, %rax
               	movabsq	$0xff00ff00ff00ff, %rcx # imm = 0xFF00FF00FF00FF
               	imulq	%rax, %rcx
               	xorl	%eax, %eax
               	movq	%rcx, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movq	0x20(%rsp), %rcx
               	vmovq	%xmm2, %rdx
               	imulq	%rdx, %rcx
               	movq	0x28(%rsp), %rdx
               	vpextrq	$0x1, %xmm2, %r8
               	imulq	%r8, %rdx
               	movq	%rcx, (%rsp)
               	movq	%rdx, 0x8(%rsp)
               	movzbq	0x30(%rsp,%rax), %rcx
               	movzbq	(%rsp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	%cs:0x40(%rsp), %rcx
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x48(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x48(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsd	0x40(%rsp), %xmm0
               	vpaddw	%xmm0, %xmm3, %xmm0
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	vpaddw	%xmm0, %xmm3, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x50(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsd	0x40(%rsp), %xmm0
               	vpsubw	%xmm3, %xmm0, %xmm0
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	vpsubw	%xmm3, %xmm0, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x50(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsd	0x40(%rsp), %xmm0
               	vpsubw	%xmm0, %xmm3, %xmm0
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	vpsubw	%xmm0, %xmm3, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x50(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsd	0x40(%rsp), %xmm0
               	vpmullw	%xmm3, %xmm0, %xmm0
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	vpmullw	%xmm3, %xmm0, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x50(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	%cs:0x40(%rsp), %rcx
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x48(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x48(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsd	0x40(%rsp), %xmm0
               	vpaddw	%xmm0, %xmm3, %xmm0
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	vpaddw	%xmm0, %xmm3, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x50(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsd	0x40(%rsp), %xmm0
               	vpsubw	%xmm3, %xmm0, %xmm0
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	vpsubw	%xmm3, %xmm0, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x50(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsd	0x40(%rsp), %xmm0
               	vpsubw	%xmm0, %xmm3, %xmm0
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	vpsubw	%xmm0, %xmm3, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x50(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movsd	0x40(%rsp), %xmm0
               	vpmullw	%xmm3, %xmm0, %xmm0
               	movsd	%xmm0, 0x50(%rsp)
               	movsd	0x48(%rsp), %xmm0
               	vpmullw	%xmm3, %xmm0, %xmm0
               	movsd	%xmm0, 0x58(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x50(%rsp,%rax), %rsi
               	movzbq	0x58(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xc, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xc, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xc, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xc, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xc, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xb, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xb, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xb, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xb, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xb, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xa, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xa, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xa, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xa, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0xa, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x9, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x9, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x9, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x9, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x9, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x7, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x6, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x5, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x5, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x5, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x5, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x5, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x4, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x3, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x68, %rsp
               	retq

<wide>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	leaq	%cs:(%rsp), %rcx
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x38(%rsp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%rsp), %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vmovups	0x20(%rsp), %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%rsp), %ymm1
               	vpsubd	%ymm0, %ymm1, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vmovups	0x20(%rsp), %ymm1
               	vpsubd	%ymm0, %ymm1, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%rsp), %ymm1
               	vpsubd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vmovups	0x20(%rsp), %ymm1
               	vpsubd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovd	%xmm0, %edi
               	vpextrd	$0x1, %xmm0, %eax
               	shll	%eax
               	vpextrd	$0x2, %xmm0, %ecx
               	leal	(%rcx,%rcx,2), %r8d
               	vpextrd	$0x3, %xmm0, %ecx
               	shll	$0x2, %ecx
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovd	%xmm1, %r9d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x1, %xmm1, %edx
               	shll	%edx
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x2, %xmm1, %esi
               	leal	(%rsi,%rsi,2), %r10d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x3, %xmm1, %esi
               	shll	$0x2, %esi
               	movl	%edi, 0x40(%rsp)
               	movl	%eax, 0x44(%rsp)
               	movl	%r8d, 0x48(%rsp)
               	movl	%ecx, 0x4c(%rsp)
               	movl	%r9d, 0x50(%rsp)
               	movl	%edx, 0x54(%rsp)
               	movl	%r10d, 0x58(%rsp)
               	movl	%esi, 0x5c(%rsp)
               	movl	0x20(%rsp), %eax
               	vmovd	%xmm0, %ecx
               	imull	%ecx, %eax
               	movl	0x24(%rsp), %ecx
               	vpextrd	$0x1, %xmm0, %edx
               	imull	%edx, %ecx
               	movl	0x28(%rsp), %edx
               	vpextrd	$0x2, %xmm0, %esi
               	imull	%esi, %edx
               	movl	0x2c(%rsp), %esi
               	vpextrd	$0x3, %xmm0, %edi
               	imull	%edi, %esi
               	movl	0x30(%rsp), %edi
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovd	%xmm1, %r8d
               	imull	%r8d, %edi
               	movl	0x34(%rsp), %r8d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x1, %xmm1, %r9d
               	imull	%r9d, %r8d
               	movl	0x38(%rsp), %r9d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x2, %xmm1, %r10d
               	imull	%r10d, %r9d
               	movl	0x3c(%rsp), %r10d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x3, %xmm1, %r11d
               	imull	%r11d, %r10d
               	movl	%eax, 0x60(%rsp)
               	movl	%ecx, 0x64(%rsp)
               	movl	%edx, 0x68(%rsp)
               	movl	%esi, 0x6c(%rsp)
               	movl	%edi, 0x70(%rsp)
               	movl	%r8d, 0x74(%rsp)
               	movl	%r9d, 0x78(%rsp)
               	movl	%r10d, 0x7c(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	leaq	(%rsp), %rcx
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x38(%rsp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%rsp), %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vmovups	0x20(%rsp), %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%rsp), %ymm1
               	vpsubd	%ymm0, %ymm1, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vmovups	0x20(%rsp), %ymm1
               	vpsubd	%ymm0, %ymm1, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%rsp), %ymm1
               	vpsubd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vmovups	0x20(%rsp), %ymm1
               	vpsubd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovd	%xmm0, %esi
               	vpextrd	$0x1, %xmm0, %eax
               	shll	%eax
               	vpextrd	$0x2, %xmm0, %ecx
               	leal	(%rcx,%rcx,2), %edi
               	vpextrd	$0x3, %xmm0, %ecx
               	shll	$0x2, %ecx
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovd	%xmm1, %edx
               	leal	(%rdx,%rdx,4), %r8d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x1, %xmm1, %edx
               	imull	$0x6, %edx, %r9d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x2, %xmm1, %edx
               	imull	$0x7, %edx, %r10d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x3, %xmm1, %edx
               	shll	$0x3, %edx
               	movl	%esi, 0x40(%rsp)
               	movl	%eax, 0x44(%rsp)
               	movl	%edi, 0x48(%rsp)
               	movl	%ecx, 0x4c(%rsp)
               	movl	%r8d, 0x50(%rsp)
               	movl	%r9d, 0x54(%rsp)
               	movl	%r10d, 0x58(%rsp)
               	movl	%edx, 0x5c(%rsp)
               	movl	0x20(%rsp), %eax
               	vmovd	%xmm0, %ecx
               	imull	%ecx, %eax
               	movl	0x24(%rsp), %ecx
               	vpextrd	$0x1, %xmm0, %edx
               	imull	%edx, %ecx
               	movl	0x28(%rsp), %edx
               	vpextrd	$0x2, %xmm0, %esi
               	imull	%esi, %edx
               	movl	0x2c(%rsp), %esi
               	vpextrd	$0x3, %xmm0, %edi
               	imull	%edi, %esi
               	movl	0x30(%rsp), %edi
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovd	%xmm1, %r8d
               	imull	%r8d, %edi
               	movl	0x34(%rsp), %r8d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x1, %xmm1, %r9d
               	imull	%r9d, %r8d
               	movl	0x38(%rsp), %r9d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x2, %xmm1, %r10d
               	imull	%r10d, %r9d
               	movl	0x3c(%rsp), %r10d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x3, %xmm1, %r11d
               	imull	%r11d, %r10d
               	movl	%eax, 0x60(%rsp)
               	movl	%ecx, 0x64(%rsp)
               	movl	%edx, 0x68(%rsp)
               	movl	%esi, 0x6c(%rsp)
               	movl	%edi, 0x70(%rsp)
               	movl	%r8d, 0x74(%rsp)
               	movl	%r9d, 0x78(%rsp)
               	movl	%r10d, 0x7c(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	leaq	(%rsp), %rcx
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x30(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x38(%rsp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%rsp), %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vmovups	0x20(%rsp), %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%rsp), %ymm1
               	vpsubd	%ymm0, %ymm1, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vmovups	0x20(%rsp), %ymm1
               	vpsubd	%ymm0, %ymm1, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovups	(%rsp), %ymm1
               	vpsubd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vmovups	0x20(%rsp), %ymm1
               	vpsubd	%ymm1, %ymm0, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovd	%xmm0, %eax
               	leal	(%rax,%rax,8), %eax
               	vpextrd	$0x1, %xmm0, %ecx
               	leal	(%rcx,%rcx,8), %ecx
               	vpextrd	$0x2, %xmm0, %edx
               	leal	(%rdx,%rdx,8), %edx
               	vpextrd	$0x3, %xmm0, %esi
               	leal	(%rsi,%rsi,8), %esi
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovd	%xmm1, %edi
               	leal	(%rdi,%rdi,8), %edi
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x1, %xmm1, %r8d
               	leal	(%r8,%r8,8), %r8d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x2, %xmm1, %r9d
               	leal	(%r9,%r9,8), %r9d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x3, %xmm1, %r10d
               	leal	(%r10,%r10,8), %r10d
               	movl	%eax, 0x40(%rsp)
               	movl	%ecx, 0x44(%rsp)
               	movl	%edx, 0x48(%rsp)
               	movl	%esi, 0x4c(%rsp)
               	movl	%edi, 0x50(%rsp)
               	movl	%r8d, 0x54(%rsp)
               	movl	%r9d, 0x58(%rsp)
               	movl	%r10d, 0x5c(%rsp)
               	movl	0x20(%rsp), %eax
               	vmovd	%xmm0, %ecx
               	imull	%ecx, %eax
               	movl	0x24(%rsp), %ecx
               	vpextrd	$0x1, %xmm0, %edx
               	imull	%edx, %ecx
               	movl	0x28(%rsp), %edx
               	vpextrd	$0x2, %xmm0, %esi
               	imull	%esi, %edx
               	movl	0x2c(%rsp), %esi
               	vpextrd	$0x3, %xmm0, %edi
               	imull	%edi, %esi
               	movl	0x30(%rsp), %edi
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovd	%xmm1, %r8d
               	imull	%r8d, %edi
               	movl	0x34(%rsp), %r8d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x1, %xmm1, %r9d
               	imull	%r9d, %r8d
               	movl	0x38(%rsp), %r9d
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x2, %xmm1, %r10d
               	imull	%r10d, %r9d
               	movl	0x3c(%rsp), %r10d
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrd	$0x3, %xmm0, %r11d
               	imull	%r11d, %r10d
               	movl	%eax, 0x60(%rsp)
               	movl	%ecx, 0x64(%rsp)
               	movl	%edx, 0x68(%rsp)
               	movl	%esi, 0x6c(%rsp)
               	movl	%edi, 0x70(%rsp)
               	movl	%r8d, 0x74(%rsp)
               	movl	%r9d, 0x78(%rsp)
               	movl	%r10d, 0x7c(%rsp)
               	xorl	%eax, %eax
               	vzeroupper
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x60(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	$0x17, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x17, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x17, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x17, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x17, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x16, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x16, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x16, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x16, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x16, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x15, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x15, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x15, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x15, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x15, %eax
               	leave
               	retq

<floats>:
               	subq	$0x48, %rsp
               	leaq	%cs:(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x18(%rsp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x10(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vaddpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vaddpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vsubpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vsubpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vsubpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vsubpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vmulpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vmulpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x18(%rsp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x10(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vaddpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vaddpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vsubpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vsubpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vsubpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vsubpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vmulpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vmulpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x10(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x18(%rsp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x10(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vaddpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vaddpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vsubpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vsubpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	%cs:0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vsubpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vsubpd	%xmm1, %xmm0, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rsp), %xmm1
               	vmulpd	%xmm0, %xmm1, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	movups	0x10(%rsp), %xmm1
               	vmulpd	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	0x30(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x21, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x21, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x21, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x21, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x21, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x20, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x20, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x20, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x20, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x20, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1f, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1f, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1f, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1f, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1f, %eax
               	addq	$0x48, %rsp
               	retq

<many>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpxor	<rip>, %xmm0, %xmm1
               	pslld	$0x3, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<many_lanes>:
               	xorl	%r9d, %r9d
               	cmpl	%edi, %r9d
               	jge	<addr>
               	movl	$0x1, %eax
               	leal	0x1(%rax), %ecx
               	leal	(%rax,%rax,2), %esi
               	imull	$0x7, %eax, %r8d
               	vmovd	%xmm0, %edx
               	xorl	%eax, %edx
               	vmovd	%xmm0, %eax
               	shll	$0x3, %eax
               	addl	%edx, %eax
               	movapd	%xmm0, %xmm1
               	vpinsrd	$0x0, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	xorl	%ecx, %eax
               	vpextrd	$0x1, %xmm0, %edx
               	shll	$0x3, %edx
               	addl	%edx, %eax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vpextrd	$0x2, %xmm0, %eax
               	xorl	%esi, %eax
               	vpextrd	$0x2, %xmm0, %edx
               	shll	$0x3, %edx
               	addl	%edx, %eax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x3, %xmm0, %eax
               	xorl	%r8d, %eax
               	vpextrd	$0x3, %xmm0, %edx
               	shll	$0x3, %edx
               	addl	%edx, %eax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	movq	%rcx, %rax
               	cmpl	$0x12, %eax
               	jbe	<addr>
               	incl	%r9d
               	cmpl	%edi, %r9d
               	jl	<addr>
               	retq

<main>:
               	subq	$0x38, %rsp
               	vmovdqu	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	vmovdqu	<rip>, %xmm2
               	vmovsd	<rip>, %xmm3
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm0
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	vzeroupper
               	addq	$0x38, %rsp
               	retq
               	vzeroupper
               	vmovdqu	<rip>, %xmm0
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	addq	$0x38, %rsp
               	retq
               	vmovdqu	<rip>, %xmm1
               	movups	%xmm1, 0x20(%rsp)
               	vmovaps	%xmm1, %xmm0
               	movl	$0x5, %edi
               	callq	<addr>
               	movups	0x20(%rsp), %xmm1
               	movups	%xmm0, (%rsp)
               	vmovaps	%xmm1, %xmm0
               	movl	$0x5, %edi
               	callq	<addr>
               	movups	%xmm0, 0x10(%rsp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x10(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x2a, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x29, %eax
               	addq	$0x38, %rsp
               	retq
