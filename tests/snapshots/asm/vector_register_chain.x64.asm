
vector_register_chain.x64:	file format elf64-x86-64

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

<block_sum>:
               	movzbq	(%rdi), %rax
               	movzbq	0x1(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0x2(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0x3(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0x4(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0x5(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0x6(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0x7(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0x8(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0x9(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0xa(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0xb(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0xc(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0xd(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0xe(%rdi), %rcx
               	addl	%ecx, %eax
               	movzbq	0xf(%rdi), %rcx
               	addl	%ecx, %eax
               	retq

<syndrome>:
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdx, %rbx
               	movq	%r8, %r14
               	movq	%rcx, %rbp
               	movabsq	$0x1d1d1d1d1d1d1d1d, %rax # imm = 0x1D1D1D1D1D1D1D1D
               	movq	%rax, 0x50(%rsp)
               	movq	%rax, 0x58(%rsp)
               	leaq	0x50(%rsp), %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm2
               	movq	0x18(%rbx), %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm3
               	movq	0x10(%rbx), %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	movapd	%xmm3, %xmm5
               	pxor	%xmm4, %xmm5
               	movapd	%xmm3, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm3, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm2, %xmm0
               	pxor	%xmm0, %xmm1
               	movapd	%xmm1, %xmm3
               	pxor	%xmm4, %xmm3
               	movq	0x8(%rbx), %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	pxor	%xmm4, %xmm5
               	movapd	%xmm3, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm3, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm2, %xmm0
               	pxor	%xmm0, %xmm1
               	movapd	%xmm1, %xmm3
               	pxor	%xmm4, %xmm3
               	movq	(%rbx), %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	movapd	%xmm5, %xmm14
               	pxor	%xmm4, %xmm14
               	movups	%xmm14, 0x40(%rsp)
               	movapd	%xmm3, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm3, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm2, %xmm0
               	pxor	%xmm0, %xmm1
               	pxor	%xmm4, %xmm1
               	movq	0x18(%rbx), %rdi
               	movups	%xmm2, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	callq	<addr>
               	movq	%rax, %rdx
               	movups	0x30(%rsp), %xmm2
               	movups	0x20(%rsp), %xmm1
               	movq	%rbp, %rax
               	movups	0x40(%rsp), %xmm0
               	movdqu	%xmm0, (%rax)
               	movq	%r14, %rax
               	movapd	%xmm1, %xmm0
               	movdqu	%xmm0, (%rax)
               	movq	%xmm1, %rcx
               	andl	$0xff, %ecx
               	leal	(%rdx,%rcx), %r15d
               	movq	0x18(%rbx), %rax
               	addq	$0x10, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm3
               	movq	0x10(%rbx), %rax
               	addq	$0x10, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	movapd	%xmm3, %xmm5
               	pxor	%xmm4, %xmm5
               	movapd	%xmm3, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm3, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm2, %xmm0
               	pxor	%xmm0, %xmm1
               	movapd	%xmm1, %xmm3
               	pxor	%xmm4, %xmm3
               	movq	0x8(%rbx), %rax
               	addq	$0x10, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	pxor	%xmm4, %xmm5
               	movapd	%xmm3, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm3, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm2, %xmm0
               	pxor	%xmm0, %xmm1
               	movapd	%xmm1, %xmm3
               	pxor	%xmm4, %xmm3
               	movq	(%rbx), %rax
               	addq	$0x10, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	movapd	%xmm5, %xmm14
               	pxor	%xmm4, %xmm14
               	movups	%xmm14, 0x40(%rsp)
               	movapd	%xmm3, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm3, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm2, %xmm0
               	pxor	%xmm0, %xmm1
               	pxor	%xmm4, %xmm1
               	movq	0x18(%rbx), %rax
               	leaq	0x10(%rax), %rdi
               	movups	%xmm2, 0x30(%rsp)
               	movups	%xmm1, 0x20(%rsp)
               	callq	<addr>
               	movups	0x30(%rsp), %xmm2
               	movups	0x20(%rsp), %xmm1
               	leal	(%r15,%rax), %ecx
               	leaq	0x10(%rbp), %rax
               	movups	0x40(%rsp), %xmm0
               	movdqu	%xmm0, (%rax)
               	leaq	0x10(%r14), %rax
               	movapd	%xmm1, %xmm0
               	movdqu	%xmm0, (%rax)
               	movq	%xmm1, %rax
               	andl	$0xff, %eax
               	leal	(%rcx,%rax), %r15d
               	movq	0x18(%rbx), %rax
               	addq	$0x20, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm3
               	movq	0x10(%rbx), %rax
               	addq	$0x20, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	movapd	%xmm3, %xmm5
               	pxor	%xmm4, %xmm5
               	movapd	%xmm3, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm3, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm2, %xmm0
               	pxor	%xmm0, %xmm1
               	movapd	%xmm1, %xmm3
               	pxor	%xmm4, %xmm3
               	movq	0x8(%rbx), %rax
               	addq	$0x20, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	pxor	%xmm4, %xmm5
               	movapd	%xmm3, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm3, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm2, %xmm0
               	pxor	%xmm0, %xmm1
               	movapd	%xmm1, %xmm3
               	pxor	%xmm4, %xmm3
               	movq	(%rbx), %rax
               	addq	$0x20, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	movapd	%xmm5, %xmm14
               	pxor	%xmm4, %xmm14
               	movups	%xmm14, 0x40(%rsp)
               	movapd	%xmm3, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm3, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm2, %xmm0
               	pxor	%xmm0, %xmm1
               	pxor	%xmm4, %xmm1
               	movq	0x18(%rbx), %rax
               	leaq	0x20(%rax), %rdi
               	movups	%xmm1, 0x30(%rsp)
               	callq	<addr>
               	movups	0x30(%rsp), %xmm1
               	leal	(%r15,%rax), %ecx
               	leaq	0x20(%rbp), %rax
               	movups	0x40(%rsp), %xmm0
               	movdqu	%xmm0, (%rax)
               	leaq	0x20(%r14), %rax
               	movapd	%xmm1, %xmm0
               	movdqu	%xmm0, (%rax)
               	movq	%xmm1, %rax
               	andl	$0xff, %eax
               	addl	%ecx, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq

<main>:
               	subq	$0x90, %rsp
               	pushq	%rbx
               	xorl	%r8d, %r8d
               	leaq	<rip>, %r9 # <addr>
               	imulq	$0x30, %r8, %rcx
               	addq	%r9, %rcx
               	movq	%rcx, 0x10(%rsp,%r8,8)
               	xorl	%eax, %eax
               	leal	0x3(%r8), %edx
               	imull	$0xb, %r8d, %esi
               	movl	%eax, %edi
               	imull	%edx, %edi
               	imull	$0x25, %edi, %edi
               	addl	%esi, %edi
               	addl	$0x5, %edi
               	movb	%dil, (%rcx,%rax)
               	leal	0x1(%rax), %edi
               	imull	%edx, %edi
               	imull	$0x25, %edi, %edi
               	addl	%esi, %edi
               	addl	$0x5, %edi
               	movb	%dil, 0x1(%rcx,%rax)
               	leal	0x2(%rax), %edi
               	imull	%edx, %edi
               	imull	$0x25, %edi, %edi
               	addl	%esi, %edi
               	addl	$0x5, %edi
               	movb	%dil, 0x2(%rcx,%rax)
               	leal	0x3(%rax), %edi
               	imull	%edx, %edi
               	imull	$0x25, %edi, %edi
               	addl	%esi, %edi
               	addl	$0x5, %edi
               	movb	%dil, 0x3(%rcx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x30, %eax
               	jl	<addr>
               	incq	%r8
               	cmpl	$0x4, %r8d
               	jl	<addr>
               	xorl	%edi, %edi
               	leaq	<rip>, %rcx # <addr>
               	movq	%rdi, %rax
               	movzbq	0x90(%rcx,%rax), %rsi
               	movzbq	0x60(%rcx,%rax), %r8
               	xorl	%esi, %r8d
               	movl	%esi, %edx
               	shll	%edx
               	movl	$0x1d, %r9d
               	testb	$-0x80, %sil
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %edx
               	andl	$0xff, %edx
               	movzbq	0x60(%rcx,%rax), %rsi
               	xorl	%esi, %edx
               	movzbq	0x30(%rcx,%rax), %rsi
               	xorl	%esi, %r8d
               	movl	%edx, %esi
               	shll	%esi
               	movl	$0x1d, %r9d
               	testb	$-0x80, %dl
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %esi
               	andl	$0xff, %esi
               	movzbq	0x30(%rcx,%rax), %rdx
               	xorl	%edx, %esi
               	movzbq	(%rcx,%rax), %rdx
               	xorl	%edx, %r8d
               	movl	%esi, %edx
               	shll	%edx
               	movl	$0x1d, %r9d
               	testb	$-0x80, %sil
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %edx
               	andl	$0xff, %edx
               	movzbq	(%rcx,%rax), %rsi
               	xorl	%esi, %edx
               	movb	%r8b, 0x30(%rsp,%rax)
               	movb	%dl, 0x60(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x30, %eax
               	jl	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x90(%rax), %rdi
               	callq	<addr>
               	movzbq	0x60(%rsp), %rcx
               	leal	(%rax,%rcx), %ebx
               	leaq	<rip>, %rax # <addr>
               	leaq	0xa0(%rax), %rdi
               	callq	<addr>
               	movzbq	0x70(%rsp), %rcx
               	addl	%ecx, %eax
               	addl	%eax, %ebx
               	leaq	<rip>, %rax # <addr>
               	leaq	0xb0(%rax), %rdi
               	callq	<addr>
               	movzbq	0x80(%rsp), %rcx
               	addl	%ecx, %eax
               	addl	%eax, %ebx
               	movl	$0x4, %edi
               	movl	$0x30, %esi
               	leaq	0x10(%rsp), %rdx
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %r8 # <addr>
               	callq	<addr>
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movzbq	(%rdx,%rcx), %rdi
               	movzbq	0x30(%rsp,%rcx), %r8
               	cmpl	%r8d, %edi
               	jne	<addr>
               	movzbq	%cs:(%rsi,%rcx), %rdi
               	movzbq	%cs:0x60(%rsp,%rcx), %r8
               	cmpl	%r8d, %edi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x30, %ecx
               	jl	<addr>
               	cmpl	%ebx, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	movl	$0x2a, %eax
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x90, %rsp
               	retq
