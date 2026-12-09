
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
               	subq	$0x50, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdx, %r12
               	movq	%r8, %r15
               	movq	%rcx, %r14
               	movabsq	$0x1d1d1d1d1d1d1d1d, %rax # imm = 0x1D1D1D1D1D1D1D1D
               	movq	%rax, 0x60(%rsp)
               	movq	%rax, 0x68(%rsp)
               	leaq	0x60(%rsp), %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm5
               	xorl	%ebx, %ebx
               	movups	%xmm5, 0x50(%rsp)
               	movq	%rbx, %r13
               	movq	0x18(%r12), %rax
               	addq	%rbx, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm2
               	movl	$0x2, %esi
               	movapd	%xmm2, %xmm3
               	movq	(%r12,%rsi,8), %rax
               	addq	%rbx, %rax
               	movdqu	(%rax), %xmm0
               	movapd	%xmm0, %xmm4
               	pxor	%xmm4, %xmm3
               	movapd	%xmm2, %xmm1
               	pxor	%xmm0, %xmm0
               	pcmpgtb	%xmm1, %xmm0
               	movapd	%xmm2, %xmm1
               	paddb	%xmm1, %xmm1
               	pand	%xmm5, %xmm0
               	pxor	%xmm0, %xmm1
               	movapd	%xmm1, %xmm2
               	pxor	%xmm4, %xmm2
               	decq	%rsi
               	testl	%esi, %esi
               	jge	<addr>
               	movq	0x18(%r12), %rax
               	leaq	(%rax,%rbx), %rdi
               	movups	%xmm2, 0x40(%rsp)
               	movups	%xmm3, 0x30(%rsp)
               	callq	<addr>
               	movups	0x50(%rsp), %xmm5
               	movups	0x40(%rsp), %xmm2
               	movups	0x30(%rsp), %xmm3
               	leal	(%r13,%rax), %ecx
               	leaq	(%r14,%rbx), %rax
               	movapd	%xmm3, %xmm0
               	movdqu	%xmm0, (%rax)
               	leaq	(%r15,%rbx), %rax
               	movapd	%xmm2, %xmm0
               	movdqu	%xmm0, (%rax)
               	movq	%xmm2, %rax
               	andl	$0xff, %eax
               	leal	(%rcx,%rax), %r13d
               	addq	$0x10, %rbx
               	cmpl	$0x30, %ebx
               	jl	<addr>
               	movq	%r13, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x50, %rsp
               	retq

<main>:
               	subq	$0x88, %rsp
               	pushq	%r12
               	pushq	%rbx
               	xorl	%r9d, %r9d
               	leaq	<rip>, %r10 # <addr>
               	imulq	$0x30, %r9, %rcx
               	leaq	(%r10,%rcx), %rsi
               	movq	%rsi, 0x10(%rsp,%r9,8)
               	xorl	%eax, %eax
               	leal	0x3(%r9), %ecx
               	imull	$0xb, %r9d, %edx
               	imulq	$0x30, %r9, %rdi
               	addq	%r10, %rdi
               	movl	%eax, %r8d
               	imull	%ecx, %r8d
               	imull	$0x25, %r8d, %r8d
               	addl	%edx, %r8d
               	addl	$0x5, %r8d
               	andl	$0xff, %r8d
               	movb	%r8b, (%rsi,%rax)
               	leal	0x1(%rax), %r8d
               	imull	%ecx, %r8d
               	imull	$0x25, %r8d, %r8d
               	addl	%edx, %r8d
               	addl	$0x5, %r8d
               	andl	$0xff, %r8d
               	movb	%r8b, 0x1(%rsi,%rax)
               	leal	0x2(%rax), %r8d
               	imull	%ecx, %r8d
               	imull	$0x25, %r8d, %r8d
               	addl	%edx, %r8d
               	addl	$0x5, %r8d
               	andl	$0xff, %r8d
               	movb	%r8b, 0x2(%rdi,%rax)
               	leal	0x3(%rax), %r8d
               	imull	%ecx, %r8d
               	imull	$0x25, %r8d, %r8d
               	addl	%edx, %r8d
               	addl	$0x5, %r8d
               	andl	$0xff, %r8d
               	movb	%r8b, 0x3(%rdi,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x30, %eax
               	jl	<addr>
               	incq	%r9
               	nopl	(%rax)
               	cmpl	$0x4, %r9d
               	jl	<addr>
               	xorl	%edi, %edi
               	leaq	<rip>, %r8 # <addr>
               	leaq	0x90(%r8), %r11
               	leaq	0x60(%r8), %r9
               	leaq	0x30(%r8), %r10
               	movq	%rdi, %rax
               	movzbq	(%r11,%rax), %rdx
               	movzbq	(%r9,%rax), %rsi
               	xorl	%edx, %esi
               	movl	%edx, %ecx
               	shll	%ecx
               	movl	$0x1d, %ebx
               	testb	$-0x80, %dl
               	cmoveq	%rdi, %rbx
               	xorl	%ebx, %ecx
               	andl	$0xff, %ecx
               	movzbq	(%r9,%rax), %rdx
               	xorl	%edx, %ecx
               	movzbq	(%r10,%rax), %rdx
               	xorl	%edx, %esi
               	movl	%ecx, %edx
               	shll	%edx
               	movl	$0x1d, %ebx
               	testb	$-0x80, %cl
               	cmoveq	%rdi, %rbx
               	xorl	%ebx, %edx
               	andl	$0xff, %edx
               	movzbq	(%r10,%rax), %rcx
               	xorl	%ecx, %edx
               	movzbq	(%r8,%rax), %rcx
               	xorl	%ecx, %esi
               	movl	%edx, %ecx
               	shll	%ecx
               	movl	$0x1d, %ebx
               	xorl	%r12d, %r12d
               	testb	$-0x80, %dl
               	cmoveq	%r12, %rbx
               	xorl	%ebx, %ecx
               	andl	$0xff, %ecx
               	movzbq	(%r8,%rax), %rdx
               	xorl	%edx, %ecx
               	movb	%sil, 0x30(%rsp,%rax)
               	movb	%cl, 0x60(%rsp,%rax)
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
               	movzbq	(%rsi,%rcx), %rdi
               	movzbq	0x60(%rsp,%rcx), %r8
               	nopw	(%rax,%rax)
               	cmpl	%r8d, %edi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x30, %ecx
               	jl	<addr>
               	cmpl	%ebx, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	movl	$0x2a, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
