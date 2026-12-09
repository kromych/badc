
gcc_vector_arith_ops.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x60, %rsp
               	subq	$0x180, %rsp            # imm = 0x180
               	andq	$-0x20, %rsp
               	leaq	0x60(%rsp), %rdx
               	leaq	<rip>, %rax
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdx)
               	leaq	0x70(%rsp), %rsi
               	leaq	<rip>, %rax
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rsi)
               	leaq	0x80(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x90(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0xa0(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0xb0(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0xc0(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0xd0(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0xe0(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0xf0(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x100(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x110(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x120(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x130(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x140(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x150(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	-0x38(%rbp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	-0x30(%rbp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	0x20(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpaddb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rcx
               	movzbq	0x70(%rsp,%rax), %r8
               	addl	%r8d, %ecx
               	andl	$0xff, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	nopw	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpsubb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rcx
               	movzbq	0x70(%rsp,%rax), %rsi
               	subl	%esi, %ecx
               	andl	$0xff, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rax
               	movzbq	0x70(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rax
               	movzbq	0x71(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rax
               	movzbq	0x72(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rax
               	movzbq	0x73(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rax
               	movzbq	0x74(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rax
               	movzbq	0x75(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rax
               	movzbq	0x76(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rax
               	movzbq	0x77(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rax
               	movzbq	0x78(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rax
               	movzbq	0x79(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rax
               	movzbq	0x7a(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rax
               	movzbq	0x7b(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rax
               	movzbq	0x7c(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rax
               	movzbq	0x7d(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rax
               	movzbq	0x7e(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rax
               	movzbq	0x7f(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x160(%rsp), %rax
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rcx
               	movzbq	0x70(%rsp,%rax), %rsi
               	imull	%esi, %ecx
               	andl	$0xff, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x160(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rax
               	movzbq	0x70(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rax
               	movzbq	0x71(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rax
               	movzbq	0x72(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rax
               	movzbq	0x73(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rax
               	movzbq	0x74(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rax
               	movzbq	0x75(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rax
               	movzbq	0x76(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rax
               	movzbq	0x77(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rax
               	movzbq	0x78(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rax
               	movzbq	0x79(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rax
               	movzbq	0x7a(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rax
               	movzbq	0x7b(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rax
               	movzbq	0x7c(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rax
               	movzbq	0x7d(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rax
               	movzbq	0x7e(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rax
               	movzbq	0x7f(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movb	%al, 0x4f(%rsp)
               	leaq	0x160(%rsp), %rax
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movzbq	0x60(%rsp,%rcx), %rax
               	movzbq	0x70(%rsp,%rcx), %rdi
               	cltd
               	idivl	%edi
               	andl	$0xff, %eax
               	movb	%al, -0x10(%rbp,%rcx)
               	incq	%rcx
               	vzeroupper
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x160(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rdi
               	movzbq	0x70(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdi
               	movzbq	0x71(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdi
               	movzbq	0x72(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdi
               	movzbq	0x73(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdi
               	movzbq	0x74(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdi
               	movzbq	0x75(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdi
               	movzbq	0x76(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdi
               	movzbq	0x77(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdi
               	movzbq	0x78(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdi
               	movzbq	0x79(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdi
               	movzbq	0x7a(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdi
               	movzbq	0x7b(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdi
               	movzbq	0x7c(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdi
               	movzbq	0x7d(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdi
               	movzbq	0x7e(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdi
               	movzbq	0x7f(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x160(%rsp), %rax
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movzbq	0x60(%rsp,%rcx), %rdi
               	movzbq	0x70(%rsp,%rcx), %r8
               	movl	%edi, %eax
               	cltd
               	idivl	%r8d
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rcx)
               	incq	%rcx
               	vzeroupper
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x160(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpand	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	movzbq	0x70(%rsp,%rax), %rsi
               	andl	%esi, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpor	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	movzbq	0x70(%rsp,%rax), %rsi
               	orl	%esi, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	movzbq	0x70(%rsp,%rax), %rsi
               	xorl	%esi, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x80(%rsp), %xmm0
               	movups	0x90(%rsp), %xmm1
               	vpaddb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movsbq	0x80(%rsp,%rax), %rdx
               	movsbq	0x90(%rsp,%rax), %rsi
               	addl	%esi, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x80(%rsp), %xmm0
               	movups	0x90(%rsp), %xmm1
               	vpsubb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movsbq	0x80(%rsp,%rax), %rdx
               	movsbq	0x90(%rsp,%rax), %rsi
               	subl	%esi, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rdx
               	movsbq	0x80(%rsp), %rax
               	movsbq	0x90(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x40(%rsp)
               	movsbq	0x81(%rsp), %rax
               	movsbq	0x91(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x41(%rsp)
               	movsbq	0x82(%rsp), %rax
               	movsbq	0x92(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x42(%rsp)
               	movsbq	0x83(%rsp), %rax
               	movsbq	0x93(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x43(%rsp)
               	movsbq	0x84(%rsp), %rax
               	movsbq	0x94(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x44(%rsp)
               	movsbq	0x85(%rsp), %rax
               	movsbq	0x95(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x45(%rsp)
               	movsbq	0x86(%rsp), %rax
               	movsbq	0x96(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x46(%rsp)
               	movsbq	0x87(%rsp), %rax
               	movsbq	0x97(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x47(%rsp)
               	movsbq	0x88(%rsp), %rax
               	movsbq	0x98(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x48(%rsp)
               	movsbq	0x89(%rsp), %rax
               	movsbq	0x99(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x49(%rsp)
               	movsbq	0x8a(%rsp), %rax
               	movsbq	0x9a(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4a(%rsp)
               	movsbq	0x8b(%rsp), %rax
               	movsbq	0x9b(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4b(%rsp)
               	movsbq	0x8c(%rsp), %rax
               	movsbq	0x9c(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4c(%rsp)
               	movsbq	0x8d(%rsp), %rax
               	movsbq	0x9d(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4d(%rsp)
               	movsbq	0x8e(%rsp), %rax
               	movsbq	0x9e(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4e(%rsp)
               	movsbq	0x8f(%rsp), %rax
               	movsbq	0x9f(%rsp), %rsi
               	imull	%esi, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x160(%rsp), %rax
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movsbq	0x80(%rsp,%rax), %rdx
               	movsbq	0x90(%rsp,%rax), %rsi
               	imull	%esi, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x160(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rcx
               	movsbq	0x80(%rsp), %rax
               	movsbq	0x90(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x40(%rsp)
               	movsbq	0x81(%rsp), %rax
               	movsbq	0x91(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x41(%rsp)
               	movsbq	0x82(%rsp), %rax
               	movsbq	0x92(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x42(%rsp)
               	movsbq	0x83(%rsp), %rax
               	movsbq	0x93(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x43(%rsp)
               	movsbq	0x84(%rsp), %rax
               	movsbq	0x94(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x44(%rsp)
               	movsbq	0x85(%rsp), %rax
               	movsbq	0x95(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x45(%rsp)
               	movsbq	0x86(%rsp), %rax
               	movsbq	0x96(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x46(%rsp)
               	movsbq	0x87(%rsp), %rax
               	movsbq	0x97(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x47(%rsp)
               	movsbq	0x88(%rsp), %rax
               	movsbq	0x98(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x48(%rsp)
               	movsbq	0x89(%rsp), %rax
               	movsbq	0x99(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x49(%rsp)
               	movsbq	0x8a(%rsp), %rax
               	movsbq	0x9a(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4a(%rsp)
               	movsbq	0x8b(%rsp), %rax
               	movsbq	0x9b(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4b(%rsp)
               	movsbq	0x8c(%rsp), %rax
               	movsbq	0x9c(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4c(%rsp)
               	movsbq	0x8d(%rsp), %rax
               	movsbq	0x9d(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4d(%rsp)
               	movsbq	0x8e(%rsp), %rax
               	movsbq	0x9e(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4e(%rsp)
               	movsbq	0x8f(%rsp), %rax
               	movsbq	0x9f(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4f(%rsp)
               	leaq	0x160(%rsp), %rax
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movsbq	0x80(%rsp,%rcx), %rax
               	movsbq	0x90(%rsp,%rcx), %rdi
               	cltd
               	idivl	%edi
               	movb	%al, -0x10(%rbp,%rcx)
               	incq	%rcx
               	vzeroupper
               	nopw	(%rax,%rax)
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x160(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rcx
               	movsbq	0x80(%rsp), %rdi
               	movsbq	0x90(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x40(%rsp)
               	movsbq	0x81(%rsp), %rdi
               	movsbq	0x91(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x41(%rsp)
               	movsbq	0x82(%rsp), %rdi
               	movsbq	0x92(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x42(%rsp)
               	movsbq	0x83(%rsp), %rdi
               	movsbq	0x93(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x43(%rsp)
               	movsbq	0x84(%rsp), %rdi
               	movsbq	0x94(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x44(%rsp)
               	movsbq	0x85(%rsp), %rdi
               	movsbq	0x95(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x45(%rsp)
               	movsbq	0x86(%rsp), %rdi
               	movsbq	0x96(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x46(%rsp)
               	movsbq	0x87(%rsp), %rdi
               	movsbq	0x97(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x47(%rsp)
               	movsbq	0x88(%rsp), %rdi
               	movsbq	0x98(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x48(%rsp)
               	movsbq	0x89(%rsp), %rdi
               	movsbq	0x99(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x49(%rsp)
               	movsbq	0x8a(%rsp), %rdi
               	movsbq	0x9a(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x4a(%rsp)
               	movsbq	0x8b(%rsp), %rdi
               	movsbq	0x9b(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x4b(%rsp)
               	movsbq	0x8c(%rsp), %rdi
               	movsbq	0x9c(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x4c(%rsp)
               	movsbq	0x8d(%rsp), %rdi
               	movsbq	0x9d(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x4d(%rsp)
               	movsbq	0x8e(%rsp), %rdi
               	movsbq	0x9e(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x4e(%rsp)
               	movsbq	0x8f(%rsp), %rdi
               	movsbq	0x9f(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x160(%rsp), %rax
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movsbq	0x80(%rsp,%rcx), %rdi
               	movsbq	0x90(%rsp,%rcx), %r8
               	movl	%edi, %eax
               	cltd
               	idivl	%r8d
               	movb	%dl, -0x10(%rbp,%rcx)
               	incq	%rcx
               	vzeroupper
               	nop
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x160(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x80(%rsp), %xmm0
               	movups	0x90(%rsp), %xmm1
               	vpand	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movsbq	0x80(%rsp,%rax), %rdx
               	movsbq	0x90(%rsp,%rax), %rsi
               	andl	%esi, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xa0(%rsp), %xmm0
               	movups	0xb0(%rsp), %xmm1
               	vpaddw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzwq	0xa0(%rsp,%rax,2), %rdx
               	movzwq	0xb0(%rsp,%rax,2), %rsi
               	addl	%esi, %edx
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movw	%dx, -0x10(%rbp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xa0(%rsp), %xmm0
               	movups	0xb0(%rsp), %xmm1
               	vpsubw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzwq	0xa0(%rsp,%rax,2), %rcx
               	movzwq	0xb0(%rsp,%rax,2), %rsi
               	subl	%esi, %ecx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, -0x10(%rbp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xa0(%rsp), %xmm0
               	movups	0xb0(%rsp), %xmm1
               	vpmullw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzwq	0xa0(%rsp,%rax,2), %rcx
               	movzwq	0xb0(%rsp,%rax,2), %rsi
               	imull	%esi, %ecx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, -0x10(%rbp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movzwq	0xa0(%rsp), %rax
               	movzwq	0xb0(%rsp), %rcx
               	xorl	%edx, %edx
               	divl	%ecx
               	movq	%rax, %rcx
               	movzwq	0xa2(%rsp), %rax
               	movzwq	0xb2(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movq	%rax, %rsi
               	movzwq	0xa4(%rsp), %rax
               	movzwq	0xb4(%rsp), %rdi
               	xorl	%edx, %edx
               	divl	%edi
               	movq	%rax, %rdi
               	movzwq	0xa6(%rsp), %rax
               	movzwq	0xb6(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movq	%rax, %r8
               	movzwq	0xa8(%rsp), %rax
               	movzwq	0xb8(%rsp), %r9
               	xorl	%edx, %edx
               	divl	%r9d
               	movq	%rax, %r9
               	movzwq	0xaa(%rsp), %rax
               	movzwq	0xba(%rsp), %r10
               	xorl	%edx, %edx
               	divl	%r10d
               	movq	%rax, %r10
               	movzwq	0xac(%rsp), %rax
               	movzwq	0xbc(%rsp), %r11
               	xorl	%edx, %edx
               	divl	%r11d
               	movq	%rax, %r11
               	movzwq	0xae(%rsp), %rax
               	movzwq	0xbe(%rsp), %rdx
               	movq	%r10, -0x50(%rbp)
               	movq	%rdx, %r10
               	xorl	%edx, %edx
               	divl	%r10d
               	movw	%cx, 0x40(%rsp)
               	movw	%si, 0x42(%rsp)
               	movw	%di, 0x44(%rsp)
               	movw	%r8w, 0x46(%rsp)
               	movw	%r9w, 0x48(%rsp)
               	movq	-0x50(%rbp), %r10
               	movw	%r10w, 0x4a(%rsp)
               	movw	%r11w, 0x4c(%rsp)
               	movw	%ax, 0x4e(%rsp)
               	xorl	%ecx, %ecx
               	movzwq	0xa0(%rsp,%rcx,2), %rax
               	movzwq	0xb0(%rsp,%rcx,2), %rdi
               	cltd
               	idivl	%edi
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movw	%ax, -0x10(%rbp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nop
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movzwq	0xa0(%rsp), %rcx
               	movzwq	0xb0(%rsp), %rsi
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%esi
               	movq	%rdx, %rcx
               	movzwq	0xa2(%rsp), %rsi
               	movzwq	0xb2(%rsp), %rdi
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%edi
               	movq	%rdx, %rsi
               	movzwq	0xa4(%rsp), %rdi
               	movzwq	0xb4(%rsp), %r8
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movq	%rdx, %rdi
               	movzwq	0xa6(%rsp), %r8
               	movzwq	0xb6(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movq	%rdx, %r8
               	movzwq	0xa8(%rsp), %r9
               	movzwq	0xb8(%rsp), %r10
               	movl	%r9d, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	movq	%rdx, %r9
               	movzwq	0xaa(%rsp), %r10
               	movzwq	0xba(%rsp), %r11
               	movl	%r10d, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	movq	%rdx, %r10
               	movzwq	0xac(%rsp), %r11
               	movzwq	0xbc(%rsp), %rax
               	movq	%r10, -0x50(%rbp)
               	movq	%rax, %r10
               	movl	%r11d, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	movq	%rdx, %r11
               	movzwq	0xae(%rsp), %rax
               	movzwq	0xbe(%rsp), %rdx
               	movq	%rdx, %r10
               	xorl	%edx, %edx
               	divl	%r10d
               	movw	%cx, 0x40(%rsp)
               	movw	%si, 0x42(%rsp)
               	movw	%di, 0x44(%rsp)
               	movw	%r8w, 0x46(%rsp)
               	movw	%r9w, 0x48(%rsp)
               	movq	-0x50(%rbp), %r10
               	movw	%r10w, 0x4a(%rsp)
               	movw	%r11w, 0x4c(%rsp)
               	movw	%dx, 0x4e(%rsp)
               	xorl	%ecx, %ecx
               	movzwq	0xa0(%rsp,%rcx,2), %rdi
               	movzwq	0xb0(%rsp,%rcx,2), %r8
               	movl	%edi, %eax
               	cltd
               	idivl	%r8d
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movw	%dx, -0x10(%rbp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xc0(%rsp), %xmm0
               	movups	0xd0(%rsp), %xmm1
               	vpaddw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movswq	0xc0(%rsp,%rax,2), %rdx
               	movswq	0xd0(%rsp,%rax,2), %rsi
               	addl	%esi, %edx
               	movw	%dx, -0x10(%rbp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xc0(%rsp), %xmm0
               	movups	0xd0(%rsp), %xmm1
               	vpsubw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movswq	0xc0(%rsp,%rax,2), %rdx
               	movswq	0xd0(%rsp,%rax,2), %rsi
               	subl	%esi, %edx
               	movw	%dx, -0x10(%rbp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopw	(%rax,%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xc0(%rsp), %xmm0
               	movups	0xd0(%rsp), %xmm1
               	vpmullw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movswq	0xc0(%rsp,%rax,2), %rdx
               	movswq	0xd0(%rsp,%rax,2), %rsi
               	imull	%esi, %edx
               	movw	%dx, -0x10(%rbp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax,%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movswq	0xc0(%rsp), %rax
               	movswq	0xd0(%rsp), %rcx
               	cqto
               	idivq	%rcx
               	movq	%rax, %rcx
               	movswq	0xc2(%rsp), %rax
               	movswq	0xd2(%rsp), %rsi
               	cqto
               	idivq	%rsi
               	movq	%rax, %rsi
               	movswq	0xc4(%rsp), %rax
               	movswq	0xd4(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movq	%rax, %rdi
               	movswq	0xc6(%rsp), %rax
               	movswq	0xd6(%rsp), %r8
               	cqto
               	idivq	%r8
               	movq	%rax, %r8
               	movswq	0xc8(%rsp), %rax
               	movswq	0xd8(%rsp), %r9
               	cqto
               	idivq	%r9
               	movq	%rax, %r9
               	movswq	0xca(%rsp), %rax
               	movswq	0xda(%rsp), %r10
               	cqto
               	idivq	%r10
               	movq	%rax, %r10
               	movswq	0xcc(%rsp), %rax
               	movswq	0xdc(%rsp), %r11
               	cqto
               	idivq	%r11
               	movq	%rax, %r11
               	movswq	0xce(%rsp), %rax
               	movswq	0xde(%rsp), %rdx
               	movq	%r10, -0x50(%rbp)
               	movq	%rdx, %r10
               	cqto
               	idivq	%r10
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, 0x40(%rsp)
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	movw	%si, 0x42(%rsp)
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	movw	%di, 0x44(%rsp)
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movw	%r8w, 0x46(%rsp)
               	andl	$0xffff, %r9d           # imm = 0xFFFF
               	movw	%r9w, 0x48(%rsp)
               	movq	-0x50(%rbp), %r10
               	andl	$0xffff, %r10d          # imm = 0xFFFF
               	movw	%r10w, 0x4a(%rsp)
               	andl	$0xffff, %r11d          # imm = 0xFFFF
               	movw	%r11w, 0x4c(%rsp)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movw	%ax, 0x4e(%rsp)
               	xorl	%ecx, %ecx
               	movswq	0xc0(%rsp,%rcx,2), %rax
               	movswq	0xd0(%rsp,%rcx,2), %rdi
               	cltd
               	idivl	%edi
               	movw	%ax, -0x10(%rbp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movswq	0xc0(%rsp), %rcx
               	movswq	0xd0(%rsp), %rsi
               	movq	%rcx, %rax
               	cqto
               	idivq	%rsi
               	movq	%rdx, %rcx
               	movswq	0xc2(%rsp), %rsi
               	movswq	0xd2(%rsp), %rdi
               	movq	%rsi, %rax
               	cqto
               	idivq	%rdi
               	movq	%rdx, %rsi
               	movswq	0xc4(%rsp), %rdi
               	movswq	0xd4(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movq	%rdx, %rdi
               	movswq	0xc6(%rsp), %r8
               	movswq	0xd6(%rsp), %r9
               	movq	%r8, %rax
               	cqto
               	idivq	%r9
               	movq	%rdx, %r8
               	movswq	0xc8(%rsp), %r9
               	movswq	0xd8(%rsp), %r10
               	movq	%r9, %rax
               	cqto
               	idivq	%r10
               	movq	%rdx, %r9
               	movswq	0xca(%rsp), %r10
               	movswq	0xda(%rsp), %r11
               	movq	%r10, %rax
               	cqto
               	idivq	%r11
               	movq	%rdx, %r10
               	movswq	0xcc(%rsp), %r11
               	movswq	0xdc(%rsp), %rax
               	movq	%r10, -0x50(%rbp)
               	movq	%rax, %r10
               	movq	%r11, %rax
               	cqto
               	idivq	%r10
               	movq	%rdx, %r11
               	movswq	0xce(%rsp), %rax
               	movswq	0xde(%rsp), %rdx
               	movq	%rdx, %r10
               	cqto
               	idivq	%r10
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, 0x40(%rsp)
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	movw	%si, 0x42(%rsp)
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	movw	%di, 0x44(%rsp)
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movw	%r8w, 0x46(%rsp)
               	andl	$0xffff, %r9d           # imm = 0xFFFF
               	movw	%r9w, 0x48(%rsp)
               	movq	-0x50(%rbp), %r10
               	andl	$0xffff, %r10d          # imm = 0xFFFF
               	movw	%r10w, 0x4a(%rsp)
               	andl	$0xffff, %r11d          # imm = 0xFFFF
               	movw	%r11w, 0x4c(%rsp)
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movw	%dx, 0x4e(%rsp)
               	xorl	%ecx, %ecx
               	movswq	0xc0(%rsp,%rcx,2), %rdi
               	movswq	0xd0(%rsp,%rcx,2), %r8
               	movl	%edi, %eax
               	cltd
               	idivl	%r8d
               	movw	%dx, -0x10(%rbp,%rcx,2)
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xe0(%rsp), %xmm0
               	movups	0xf0(%rsp), %xmm1
               	vpaddd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movl	0xe0(%rsp,%rax,4), %edx
               	movl	0xf0(%rsp,%rax,4), %esi
               	addl	%esi, %edx
               	movl	%edx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xe0(%rsp), %xmm0
               	movups	0xf0(%rsp), %xmm1
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movl	0xe0(%rsp,%rax,4), %edx
               	movl	0xf0(%rsp,%rax,4), %esi
               	subl	%esi, %edx
               	movl	%edx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	0xe0(%rsp), %eax
               	movl	0xf0(%rsp), %edx
               	imull	%edx, %eax
               	movl	0xe4(%rsp), %edx
               	movl	0xf4(%rsp), %esi
               	imull	%esi, %edx
               	movl	0xe8(%rsp), %esi
               	movl	0xf8(%rsp), %edi
               	imull	%edi, %esi
               	movl	0xec(%rsp), %edi
               	movl	0xfc(%rsp), %r10d
               	imull	%r10d, %edi
               	movl	%eax, 0x40(%rsp)
               	movl	%edx, 0x44(%rsp)
               	movl	%esi, 0x48(%rsp)
               	movl	%edi, 0x4c(%rsp)
               	xorl	%eax, %eax
               	movl	0xe0(%rsp,%rax,4), %edx
               	movl	0xf0(%rsp,%rax,4), %esi
               	imull	%esi, %edx
               	movl	%edx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	0xe0(%rsp), %eax
               	movl	0xf0(%rsp), %ecx
               	xorl	%edx, %edx
               	divl	%ecx
               	movq	%rax, %rcx
               	movl	0xe4(%rsp), %eax
               	movl	0xf4(%rsp), %edi
               	xorl	%edx, %edx
               	divl	%edi
               	movq	%rax, %rdi
               	movl	0xe8(%rsp), %eax
               	movl	0xf8(%rsp), %r10d
               	xorl	%edx, %edx
               	divl	%r10d
               	movq	%rax, %r10
               	movl	0xec(%rsp), %eax
               	movl	0xfc(%rsp), %r11d
               	xorl	%edx, %edx
               	divl	%r11d
               	movl	%ecx, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%r10d, 0x48(%rsp)
               	movl	%eax, 0x4c(%rsp)
               	xorl	%ecx, %ecx
               	movl	0xe0(%rsp,%rcx,4), %eax
               	movl	0xf0(%rsp,%rcx,4), %edi
               	xorl	%edx, %edx
               	divl	%edi
               	movl	%eax, -0x10(%rbp,%rcx,4)
               	incq	%rcx
               	nopl	(%rax)
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	0xe0(%rsp), %ecx
               	movl	0xf0(%rsp), %edi
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%edi
               	movq	%rdx, %rcx
               	movl	0xe4(%rsp), %edi
               	movl	0xf4(%rsp), %r8d
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movq	%rdx, %rdi
               	movl	0xe8(%rsp), %r8d
               	movl	0xf8(%rsp), %r11d
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r11d
               	movq	%rdx, %r8
               	movl	0xec(%rsp), %r11d
               	movl	0xfc(%rsp), %eax
               	movq	%r10, -0x50(%rbp)
               	movq	%rax, %r10
               	movl	%r11d, %eax
               	xorl	%edx, %edx
               	divl	%r10d
               	movl	%ecx, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%r8d, 0x48(%rsp)
               	movl	%edx, 0x4c(%rsp)
               	xorl	%ecx, %ecx
               	movq	-0x50(%rbp), %r10
               	movl	0xe0(%rsp,%rcx,4), %edi
               	movl	0xf0(%rsp,%rcx,4), %r8d
               	movl	%edi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movl	%edx, -0x10(%rbp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x100(%rsp), %xmm0
               	movups	0x110(%rsp), %xmm1
               	vpaddd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movl	0x100(%rsp,%rax,4), %edx
               	movl	0x110(%rsp,%rax,4), %esi
               	addl	%esi, %edx
               	movl	%edx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x100(%rsp), %xmm0
               	movups	0x110(%rsp), %xmm1
               	vpsubd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movl	0x100(%rsp,%rax,4), %edx
               	movl	0x110(%rsp,%rax,4), %esi
               	subl	%esi, %edx
               	movl	%edx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	0x100(%rsp), %eax
               	movl	0x110(%rsp), %edx
               	imull	%edx, %eax
               	movl	0x104(%rsp), %edx
               	movl	0x114(%rsp), %esi
               	imull	%esi, %edx
               	movl	0x108(%rsp), %esi
               	movl	0x118(%rsp), %edi
               	imull	%edi, %esi
               	movl	0x10c(%rsp), %edi
               	movl	0x11c(%rsp), %r10d
               	imull	%r10d, %edi
               	movl	%eax, 0x40(%rsp)
               	movl	%edx, 0x44(%rsp)
               	movl	%esi, 0x48(%rsp)
               	movl	%edi, 0x4c(%rsp)
               	xorl	%eax, %eax
               	movl	0x100(%rsp,%rax,4), %edx
               	movl	0x110(%rsp,%rax,4), %esi
               	imull	%esi, %edx
               	movl	%edx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movslq	0x100(%rsp), %rax
               	movslq	0x110(%rsp), %rcx
               	cqto
               	idivq	%rcx
               	movq	%rax, %rcx
               	movslq	0x104(%rsp), %rax
               	movslq	0x114(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movq	%rax, %rdi
               	movslq	0x108(%rsp), %rax
               	movslq	0x118(%rsp), %r10
               	cqto
               	idivq	%r10
               	movq	%rax, %r10
               	movslq	0x10c(%rsp), %rax
               	movslq	0x11c(%rsp), %r11
               	cqto
               	idivq	%r11
               	movl	%ecx, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%r10d, 0x48(%rsp)
               	movl	%eax, 0x4c(%rsp)
               	xorl	%ecx, %ecx
               	movl	0x100(%rsp,%rcx,4), %eax
               	movl	0x110(%rsp,%rcx,4), %edi
               	cltd
               	idivl	%edi
               	movl	%eax, -0x10(%rbp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movslq	0x100(%rsp), %rcx
               	movslq	0x110(%rsp), %rdi
               	movq	%rcx, %rax
               	cqto
               	idivq	%rdi
               	movq	%rdx, %rcx
               	movslq	0x104(%rsp), %rdi
               	movslq	0x114(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movq	%rdx, %rdi
               	movslq	0x108(%rsp), %r8
               	movslq	0x118(%rsp), %r11
               	movq	%r8, %rax
               	cqto
               	idivq	%r11
               	movq	%rdx, %r8
               	movslq	0x10c(%rsp), %r11
               	movslq	0x11c(%rsp), %rax
               	movq	%r10, -0x50(%rbp)
               	movq	%rax, %r10
               	movq	%r11, %rax
               	cqto
               	idivq	%r10
               	movl	%ecx, 0x40(%rsp)
               	movl	%edi, 0x44(%rsp)
               	movl	%r8d, 0x48(%rsp)
               	movl	%edx, 0x4c(%rsp)
               	xorl	%ecx, %ecx
               	movq	-0x50(%rbp), %r10
               	movl	0x100(%rsp,%rcx,4), %edi
               	movl	0x110(%rsp,%rcx,4), %r8d
               	movl	%edi, %eax
               	cltd
               	idivl	%r8d
               	movl	%edx, -0x10(%rbp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax,%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x120(%rsp), %xmm0
               	movups	0x130(%rsp), %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movq	0x120(%rsp,%rax,8), %rdx
               	movq	0x130(%rsp,%rax,8), %rsi
               	addq	%rsi, %rdx
               	movq	%rdx, -0x10(%rbp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x120(%rsp), %xmm0
               	movups	0x130(%rsp), %xmm1
               	vpsubq	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movq	0x120(%rsp,%rax,8), %rdx
               	movq	0x130(%rsp,%rax,8), %rsi
               	subq	%rsi, %rdx
               	movq	%rdx, -0x10(%rbp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	0x120(%rsp), %rax
               	movq	0x130(%rsp), %rdx
               	imulq	%rdx, %rax
               	movq	0x128(%rsp), %rdx
               	movq	0x138(%rsp), %rsi
               	imulq	%rsi, %rdx
               	movq	%rax, 0x40(%rsp)
               	movq	%rdx, 0x48(%rsp)
               	xorl	%eax, %eax
               	movq	0x120(%rsp,%rax,8), %rdx
               	movq	0x130(%rsp,%rax,8), %rsi
               	imulq	%rsi, %rdx
               	movq	%rdx, -0x10(%rbp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	0x120(%rsp), %rax
               	movq	0x130(%rsp), %rcx
               	xorl	%edx, %edx
               	divq	%rcx
               	movq	%rax, %rcx
               	movq	0x128(%rsp), %rax
               	movq	0x138(%rsp), %rdi
               	xorl	%edx, %edx
               	divq	%rdi
               	movq	%rcx, 0x40(%rsp)
               	movq	%rax, 0x48(%rsp)
               	xorl	%ecx, %ecx
               	movq	0x120(%rsp,%rcx,8), %rax
               	movq	0x130(%rsp,%rcx,8), %rdi
               	xorl	%edx, %edx
               	divq	%rdi
               	movq	%rax, -0x10(%rbp,%rcx,8)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	0x120(%rsp), %rcx
               	movq	0x130(%rsp), %rdi
               	movq	%rcx, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	movq	%rdx, %rcx
               	movq	0x128(%rsp), %rdi
               	movq	0x138(%rsp), %r8
               	movq	%rdi, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	movq	%rcx, 0x40(%rsp)
               	movq	%rdx, 0x48(%rsp)
               	xorl	%ecx, %ecx
               	movq	0x120(%rsp,%rcx,8), %rdi
               	movq	0x130(%rsp,%rcx,8), %r8
               	movq	%rdi, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	movq	%rdx, -0x10(%rbp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x140(%rsp), %xmm0
               	movups	0x150(%rsp), %xmm1
               	vpaddq	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movq	0x140(%rsp,%rax,8), %rdx
               	movq	0x150(%rsp,%rax,8), %rsi
               	addq	%rsi, %rdx
               	movq	%rdx, -0x10(%rbp,%rax,8)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x140(%rsp), %xmm0
               	movups	0x150(%rsp), %xmm1
               	vpsubq	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movq	0x140(%rsp,%rax,8), %rdx
               	movq	0x150(%rsp,%rax,8), %rsi
               	subq	%rsi, %rdx
               	movq	%rdx, -0x10(%rbp,%rax,8)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	0x140(%rsp), %rax
               	movq	0x150(%rsp), %rdx
               	imulq	%rdx, %rax
               	movq	0x148(%rsp), %rdx
               	movq	0x158(%rsp), %rsi
               	imulq	%rsi, %rdx
               	movq	%rax, 0x40(%rsp)
               	movq	%rdx, 0x48(%rsp)
               	xorl	%eax, %eax
               	movq	0x140(%rsp,%rax,8), %rdx
               	movq	0x150(%rsp,%rax,8), %rsi
               	imulq	%rsi, %rdx
               	movq	%rdx, -0x10(%rbp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	0x140(%rsp), %rax
               	movq	0x150(%rsp), %rcx
               	cqto
               	idivq	%rcx
               	movq	%rax, %rcx
               	movq	0x148(%rsp), %rax
               	movq	0x158(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movq	%rcx, 0x40(%rsp)
               	movq	%rax, 0x48(%rsp)
               	xorl	%ecx, %ecx
               	movq	0x140(%rsp,%rcx,8), %rax
               	movq	0x150(%rsp,%rcx,8), %rdi
               	cqto
               	idivq	%rdi
               	movq	%rax, -0x10(%rbp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	0x140(%rsp), %rcx
               	movq	0x150(%rsp), %rdi
               	movq	%rcx, %rax
               	cqto
               	idivq	%rdi
               	movq	%rdx, %rcx
               	movq	0x148(%rsp), %rdi
               	movq	0x158(%rsp), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movq	%rcx, 0x40(%rsp)
               	movq	%rdx, 0x48(%rsp)
               	xorl	%ecx, %ecx
               	movq	0x140(%rsp,%rcx,8), %rdi
               	movq	0x150(%rsp,%rcx,8), %r8
               	movq	%rdi, %rax
               	cqto
               	idivq	%r8
               	movq	%rdx, -0x10(%rbp,%rcx,8)
               	incq	%rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movsd	-0x38(%rbp), %xmm0
               	movsd	-0x30(%rbp), %xmm1
               	vpaddb	%xmm1, %xmm0, %xmm0
               	movsd	%xmm0, -0x28(%rbp)
               	xorl	%eax, %eax
               	movzbq	-0x38(%rbp,%rax), %rcx
               	movzbq	-0x30(%rbp,%rax), %rsi
               	addl	%esi, %ecx
               	andl	$0xff, %ecx
               	movb	%cl, -0x8(%rbp,%rax)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	-0x28(%rbp,%rax), %rsi
               	movzbq	-0x8(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movzbq	-0x38(%rbp), %rax
               	movzbq	-0x30(%rbp), %rcx
               	imull	%ecx, %eax
               	movzbq	-0x37(%rbp), %rcx
               	movzbq	-0x2f(%rbp), %rdx
               	imull	%edx, %ecx
               	movzbq	-0x36(%rbp), %rdx
               	movzbq	-0x2e(%rbp), %rsi
               	imull	%esi, %edx
               	movzbq	-0x35(%rbp), %rsi
               	movzbq	-0x2d(%rbp), %rdi
               	imull	%edi, %esi
               	movzbq	-0x34(%rbp), %rdi
               	movzbq	-0x2c(%rbp), %r8
               	imull	%r8d, %edi
               	movzbq	-0x33(%rbp), %r8
               	movzbq	-0x2b(%rbp), %r9
               	imull	%r9d, %r8d
               	movzbq	-0x32(%rbp), %r9
               	movzbq	-0x2a(%rbp), %r10
               	imull	%r10d, %r9d
               	movzbq	-0x31(%rbp), %r10
               	movzbq	-0x29(%rbp), %r11
               	imull	%r11d, %r10d
               	andl	$0xff, %eax
               	movb	%al, -0x28(%rbp)
               	andl	$0xff, %ecx
               	movb	%cl, -0x27(%rbp)
               	andl	$0xff, %edx
               	movb	%dl, -0x26(%rbp)
               	andl	$0xff, %esi
               	movb	%sil, -0x25(%rbp)
               	andl	$0xff, %edi
               	movb	%dil, -0x24(%rbp)
               	andl	$0xff, %r8d
               	movb	%r8b, -0x23(%rbp)
               	andl	$0xff, %r9d
               	movb	%r9b, -0x22(%rbp)
               	andl	$0xff, %r10d
               	movb	%r10b, -0x21(%rbp)
               	xorl	%eax, %eax
               	movzbq	-0x38(%rbp,%rax), %rcx
               	movzbq	-0x30(%rbp,%rax), %rsi
               	imull	%esi, %ecx
               	andl	$0xff, %ecx
               	movb	%cl, -0x8(%rbp,%rax)
               	incq	%rax
               	nop
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	-0x28(%rbp,%rax), %rsi
               	movzbq	-0x8(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	(%rsp), %rcx
               	leaq	0x20(%rsp), %rdx
               	vmovups	(%rsp), %ymm0
               	vmovups	0x20(%rsp), %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	movl	$0x20, %esi
               	leaq	-0x20(%rbp), %rdi
               	xorl	%eax, %eax
               	leaq	(%rcx,%rax), %r8
               	movups	(%r8), %xmm0
               	leaq	(%rdx,%rax), %r8
               	movups	(%r8), %xmm1
               	vpaddd	%xmm1, %xmm0, %xmm0
               	leaq	(%rdi,%rax), %r8
               	movups	%xmm0, (%r8)
               	addq	$0x10, %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	leaq	-0x20(%rbp), %rcx
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x20(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	leaq	(%rsp), %rdx
               	leaq	0x20(%rsp), %rsi
               	vmovups	(%rsp), %ymm0
               	vmovups	0x20(%rsp), %ymm1
               	vpsubd	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vzeroupper
               	movl	$0x20, %edi
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	movups	(%r8), %xmm0
               	leaq	(%rsi,%rax), %r8
               	movups	(%r8), %xmm1
               	vpsubd	%xmm1, %xmm0, %xmm0
               	leaq	(%rcx,%rax), %r8
               	movups	%xmm0, (%r8)
               	addq	$0x10, %rax
               	cmpq	%rdi, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x20(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x20, %eax
               	jl	<addr>
               	leaq	0x160(%rsp), %rdx
               	leaq	<rip>, %rax
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdx)
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rax
               	movb	%al, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rax
               	shll	%eax
               	movb	%al, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rax
               	shll	$0x3, %eax
               	movb	%al, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rax
               	shll	$0x4, %eax
               	movb	%al, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rax
               	shll	$0x5, %eax
               	movb	%al, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rax
               	shll	$0x6, %eax
               	movb	%al, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rax
               	shll	$0x7, %eax
               	movb	%al, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rax
               	movb	%al, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rax
               	shll	%eax
               	movb	%al, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rax
               	shll	$0x3, %eax
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rax
               	shll	$0x4, %eax
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rax
               	shll	$0x5, %eax
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rax
               	shll	$0x6, %eax
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rax
               	shll	$0x7, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rcx
               	movzbq	0x160(%rsp,%rax), %rdi
               	shlxq	%rdi, %rcx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rax
               	movzbq	0x60(%rsp), %rdx
               	movzbq	0x160(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	movzbq	0x161(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	movzbq	0x162(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	movzbq	0x163(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	movzbq	0x164(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	movzbq	0x165(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	movzbq	0x166(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	movzbq	0x167(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	movzbq	0x168(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	movzbq	0x169(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	movzbq	0x16a(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	movzbq	0x16b(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	movzbq	0x16c(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	movzbq	0x16d(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	movzbq	0x16e(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	movzbq	0x16f(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rdx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdx)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	movzbq	0x160(%rsp,%rax), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movswq	0xc0(%rsp), %rax
               	movswq	(%rsp), %rcx
               	sarxq	%rcx, %rax, %rax
               	movswq	0xc2(%rsp), %rcx
               	movswq	0x2(%rsp), %rdx
               	sarxq	%rdx, %rcx, %rcx
               	movswq	0xc4(%rsp), %rdx
               	movswq	0x4(%rsp), %rsi
               	sarxq	%rsi, %rdx, %rdx
               	movswq	0xc6(%rsp), %rsi
               	movswq	0x6(%rsp), %rdi
               	sarxq	%rdi, %rsi, %rsi
               	movswq	0xc8(%rsp), %rdi
               	movswq	0x8(%rsp), %r8
               	sarxq	%r8, %rdi, %rdi
               	movswq	0xca(%rsp), %r8
               	movswq	0xa(%rsp), %r9
               	sarxq	%r9, %r8, %r8
               	movswq	0xcc(%rsp), %r9
               	movswq	0xc(%rsp), %r10
               	sarxq	%r10, %r9, %r9
               	movswq	0xce(%rsp), %r10
               	movswq	0xe(%rsp), %r11
               	sarxq	%r11, %r10, %r10
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movw	%ax, 0x40(%rsp)
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, 0x42(%rsp)
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movw	%dx, 0x44(%rsp)
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	movw	%si, 0x46(%rsp)
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	movw	%di, 0x48(%rsp)
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movw	%r8w, 0x4a(%rsp)
               	andl	$0xffff, %r9d           # imm = 0xFFFF
               	movw	%r9w, 0x4c(%rsp)
               	andl	$0xffff, %r10d          # imm = 0xFFFF
               	movw	%r10w, 0x4e(%rsp)
               	xorl	%eax, %eax
               	movswq	0xc0(%rsp,%rax,2), %rdx
               	movswq	(%rsp,%rax,2), %rsi
               	sarxq	%rsi, %rdx, %rdx
               	movw	%dx, -0x10(%rbp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movswq	0xc0(%rsp), %rax
               	movswq	(%rsp), %rcx
               	shlxq	%rcx, %rax, %rax
               	movswq	0xc2(%rsp), %rcx
               	movswq	0x2(%rsp), %rdx
               	shlxq	%rdx, %rcx, %rcx
               	movswq	0xc4(%rsp), %rdx
               	movswq	0x4(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movswq	0xc6(%rsp), %rsi
               	movswq	0x6(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movswq	0xc8(%rsp), %rdi
               	movswq	0x8(%rsp), %r8
               	shlxq	%r8, %rdi, %rdi
               	movswq	0xca(%rsp), %r8
               	movswq	0xa(%rsp), %r9
               	shlxq	%r9, %r8, %r8
               	movswq	0xcc(%rsp), %r9
               	movswq	0xc(%rsp), %r10
               	shlxq	%r10, %r9, %r9
               	movswq	0xce(%rsp), %r10
               	movswq	0xe(%rsp), %r11
               	shlxq	%r11, %r10, %r10
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movw	%ax, 0x40(%rsp)
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, 0x42(%rsp)
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movw	%dx, 0x44(%rsp)
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	movw	%si, 0x46(%rsp)
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	movw	%di, 0x48(%rsp)
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movw	%r8w, 0x4a(%rsp)
               	andl	$0xffff, %r9d           # imm = 0xFFFF
               	movw	%r9w, 0x4c(%rsp)
               	andl	$0xffff, %r10d          # imm = 0xFFFF
               	movw	%r10w, 0x4e(%rsp)
               	xorl	%eax, %eax
               	movswq	0xc0(%rsp,%rax,2), %rdx
               	movswq	(%rsp,%rax,2), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movw	%dx, -0x10(%rbp,%rax,2)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x100(%rsp), %xmm0
               	vpsrad	$0x3, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movslq	0x100(%rsp,%rax,4), %rdx
               	sarq	$0x3, %rdx
               	movl	%edx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0xe0(%rsp), %xmm0
               	vpsrld	$0x3, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movl	0xe0(%rsp,%rax,4), %edx
               	shrq	$0x3, %rdx
               	movl	%edx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nop
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rdx
               	movsbq	0x80(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x40(%rsp)
               	movsbq	0x81(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x41(%rsp)
               	movsbq	0x82(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x42(%rsp)
               	movsbq	0x83(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x43(%rsp)
               	movsbq	0x84(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x44(%rsp)
               	movsbq	0x85(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x45(%rsp)
               	movsbq	0x86(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x46(%rsp)
               	movsbq	0x87(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x47(%rsp)
               	movsbq	0x88(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x48(%rsp)
               	movsbq	0x89(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x49(%rsp)
               	movsbq	0x8a(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x4a(%rsp)
               	movsbq	0x8b(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x4b(%rsp)
               	movsbq	0x8c(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x4c(%rsp)
               	movsbq	0x8d(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x4d(%rsp)
               	movsbq	0x8e(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x4e(%rsp)
               	movsbq	0x8f(%rsp), %rax
               	shll	$0x2, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movsbq	0x80(%rsp,%rax), %rdx
               	shll	$0x2, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	nopw	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rax
               	movzbq	0x60(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rdx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdx)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	subl	$0x40, %edx
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rax
               	movzbq	0x60(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	addl	$0x64, %edx
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rdx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdx)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	addl	$0x64, %edx
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x7, %eax
               	leaq	0x40(%rsp), %rdi
               	movzbq	0x60(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	imull	%eax, %edx
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	imull	$0x7, %edx, %edx
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopw	(%rax,%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rdx
               	movzbq	0x60(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rax
               	imulq	$0x24924925, %rax, %rax # imm = 0x24924925
               	shrq	$0x20, %rax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	imulq	$0x24924925, %rdx, %rdx # imm = 0x24924925
               	shrq	$0x20, %rdx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rsi
               	movzbq	0x60(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rsi), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rcx
               	imulq	$0x24924925, %rcx, %rsi # imm = 0x24924925
               	shrq	$0x20, %rsi
               	imull	$0x7, %esi, %esi
               	subl	%esi, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0xf, %eax
               	leaq	0x40(%rsp), %rdi
               	movzbq	0x60(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	andl	$0xf, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	nopl	(%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0xf0, %eax
               	leaq	0x40(%rsp), %rdi
               	movzbq	0x60(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	orl	%eax, %edx
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	orl	$0xf0, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x55, %eax
               	leaq	0x40(%rsp), %rdi
               	movzbq	0x60(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	xorl	%eax, %edx
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	xorl	$0x55, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rax
               	movsbq	0x80(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x40(%rsp)
               	movsbq	0x81(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x41(%rsp)
               	movsbq	0x82(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x42(%rsp)
               	movsbq	0x83(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x43(%rsp)
               	movsbq	0x84(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x44(%rsp)
               	movsbq	0x85(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x45(%rsp)
               	movsbq	0x86(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x46(%rsp)
               	movsbq	0x87(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x47(%rsp)
               	movsbq	0x88(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x48(%rsp)
               	movsbq	0x89(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x49(%rsp)
               	movsbq	0x8a(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x4a(%rsp)
               	movsbq	0x8b(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x4b(%rsp)
               	movsbq	0x8c(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x4c(%rsp)
               	movsbq	0x8d(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x4d(%rsp)
               	movsbq	0x8e(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x4e(%rsp)
               	movsbq	0x8f(%rsp), %rdx
               	subl	$0x64, %edx
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rdx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdx)
               	xorl	%eax, %eax
               	movsbq	0x80(%rsp,%rax), %rdx
               	subl	$0x64, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rcx
               	movsbq	0x80(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x40(%rsp)
               	movsbq	0x81(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x41(%rsp)
               	movsbq	0x82(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x42(%rsp)
               	movsbq	0x83(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x43(%rsp)
               	movsbq	0x84(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x44(%rsp)
               	movsbq	0x85(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x45(%rsp)
               	movsbq	0x86(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x46(%rsp)
               	movsbq	0x87(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x47(%rsp)
               	movsbq	0x88(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x48(%rsp)
               	movsbq	0x89(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x49(%rsp)
               	movsbq	0x8a(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x4a(%rsp)
               	movsbq	0x8b(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x4b(%rsp)
               	movsbq	0x8c(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x4c(%rsp)
               	movsbq	0x8d(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x4d(%rsp)
               	movsbq	0x8e(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x4e(%rsp)
               	movsbq	0x8f(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movsbq	0x80(%rsp,%rax), %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	sarq	$0x20, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rdx
               	movsbq	0x80(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x40(%rsp)
               	movsbq	0x81(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x41(%rsp)
               	movsbq	0x82(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x42(%rsp)
               	movsbq	0x83(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x43(%rsp)
               	movsbq	0x84(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x44(%rsp)
               	movsbq	0x85(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x45(%rsp)
               	movsbq	0x86(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x46(%rsp)
               	movsbq	0x87(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x47(%rsp)
               	movsbq	0x88(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x48(%rsp)
               	movsbq	0x89(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x49(%rsp)
               	movsbq	0x8a(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x4a(%rsp)
               	movsbq	0x8b(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x4b(%rsp)
               	movsbq	0x8c(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x4c(%rsp)
               	movsbq	0x8d(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x4d(%rsp)
               	movsbq	0x8e(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x4e(%rsp)
               	movsbq	0x8f(%rsp), %rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	leal	(%rax,%rax,2), %eax
               	subl	%eax, %ecx
               	movb	%cl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movsbq	0x80(%rsp,%rax), %rdx
               	imulq	$0x55555556, %rdx, %rcx # imm = 0x55555556
               	sarq	$0x20, %rcx
               	movq	%rcx, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	subl	%ecx, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax,%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x3e8, %eax            # imm = 0x3E8
               	movzwq	0xa0(%rsp), %rcx
               	imull	%eax, %ecx
               	movzwq	0xa2(%rsp), %rdx
               	imull	%eax, %edx
               	movzwq	0xa4(%rsp), %rsi
               	imull	%eax, %esi
               	movzwq	0xa6(%rsp), %rdi
               	imull	%eax, %edi
               	movzwq	0xa8(%rsp), %r8
               	imull	%eax, %r8d
               	movzwq	0xaa(%rsp), %r9
               	imull	%eax, %r9d
               	movzwq	0xac(%rsp), %r10
               	imull	%eax, %r10d
               	movzwq	0xae(%rsp), %r11
               	imull	%eax, %r11d
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, 0x40(%rsp)
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	movw	%dx, 0x42(%rsp)
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	movw	%si, 0x44(%rsp)
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	movw	%di, 0x46(%rsp)
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movw	%r8w, 0x48(%rsp)
               	andl	$0xffff, %r9d           # imm = 0xFFFF
               	movw	%r9w, 0x4a(%rsp)
               	andl	$0xffff, %r10d          # imm = 0xFFFF
               	movw	%r10w, 0x4c(%rsp)
               	andl	$0xffff, %r11d          # imm = 0xFFFF
               	movw	%r11w, 0x4e(%rsp)
               	xorl	%eax, %eax
               	movzwq	0xa0(%rsp,%rax,2), %rcx
               	imull	$0x3e8, %ecx, %ecx      # imm = 0x3E8
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, -0x10(%rbp,%rax,2)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x7, %eax
               	movq	0x140(%rsp), %rdx
               	imulq	%rax, %rdx
               	movq	0x148(%rsp), %rsi
               	imulq	%rax, %rsi
               	movq	%rdx, 0x40(%rsp)
               	movq	%rsi, 0x48(%rsp)
               	xorl	%eax, %eax
               	movq	0x140(%rsp,%rax,8), %rdx
               	imulq	$0x7, %rdx, %rdx
               	movq	%rdx, -0x10(%rbp,%rax,8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x40, %eax
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rsi
               	subl	%esi, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movl	$0x40, %ecx
               	movzbq	0x60(%rsp,%rax), %rsi
               	subl	%esi, %ecx
               	andl	$0xff, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x64, %eax
               	leaq	0x40(%rsp), %rdx
               	movsbq	0x80(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x40(%rsp)
               	movsbq	0x81(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x41(%rsp)
               	movsbq	0x82(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x42(%rsp)
               	movsbq	0x83(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x43(%rsp)
               	movsbq	0x84(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x44(%rsp)
               	movsbq	0x85(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x45(%rsp)
               	movsbq	0x86(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x46(%rsp)
               	movsbq	0x87(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x47(%rsp)
               	movsbq	0x88(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x48(%rsp)
               	movsbq	0x89(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x49(%rsp)
               	movsbq	0x8a(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4a(%rsp)
               	movsbq	0x8b(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4b(%rsp)
               	movsbq	0x8c(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4c(%rsp)
               	movsbq	0x8d(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4d(%rsp)
               	movsbq	0x8e(%rsp), %rsi
               	movl	%eax, %r8d
               	subl	%esi, %r8d
               	movb	%r8b, 0x4e(%rsp)
               	movsbq	0x8f(%rsp), %rsi
               	subl	%esi, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movl	$0x64, %edx
               	movsbq	0x80(%rsp,%rax), %rsi
               	subl	%esi, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0xfa, %ecx
               	leaq	0x40(%rsp), %rdi
               	movzbq	0x70(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x40(%rsp)
               	movzbq	0x71(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x41(%rsp)
               	movzbq	0x72(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x42(%rsp)
               	movzbq	0x73(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x43(%rsp)
               	movzbq	0x74(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x44(%rsp)
               	movzbq	0x75(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x45(%rsp)
               	movzbq	0x76(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x46(%rsp)
               	movzbq	0x77(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x47(%rsp)
               	movzbq	0x78(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x48(%rsp)
               	movzbq	0x79(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x49(%rsp)
               	movzbq	0x7a(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x7b(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x7c(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x7d(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x7e(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x7f(%rsp), %r9
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movl	$0xfa, %eax
               	movzbq	0x70(%rsp,%rcx), %rdi
               	cltd
               	idivl	%edi
               	andl	$0xff, %eax
               	movb	%al, -0x10(%rbp,%rcx)
               	incq	%rcx
               	vzeroupper
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nop
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0xfa, %ecx
               	leaq	0x40(%rsp), %rdi
               	movzbq	0x70(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x71(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x72(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x73(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x74(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x75(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x76(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x77(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x78(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x79(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x7a(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x7b(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x7c(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x7d(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x7e(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x7f(%rsp), %r8
               	movl	%ecx, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movl	$0xfa, %edi
               	movzbq	0x70(%rsp,%rcx), %r8
               	movl	%edi, %eax
               	cltd
               	idivl	%r8d
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rcx)
               	incq	%rcx
               	vzeroupper
               	nopw	(%rax,%rax)
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0xf, %eax
               	leaq	0x40(%rsp), %rdi
               	movzbq	0x70(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x71(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x72(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x73(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x74(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x75(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x76(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x77(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x78(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x79(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x7a(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x7b(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x7c(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x7d(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x7e(%rsp), %rdx
               	andl	%eax, %edx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x7f(%rsp), %rdx
               	andl	%edx, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x70(%rsp,%rax), %rdx
               	andl	$0xf, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x3, %eax
               	leaq	0x40(%rsp), %rdx
               	movzbq	0x160(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x40(%rsp)
               	movzbq	0x161(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x41(%rsp)
               	movzbq	0x162(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x42(%rsp)
               	movzbq	0x163(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x43(%rsp)
               	movzbq	0x164(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x44(%rsp)
               	movzbq	0x165(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x45(%rsp)
               	movzbq	0x166(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x46(%rsp)
               	movzbq	0x167(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x47(%rsp)
               	movzbq	0x168(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x48(%rsp)
               	movzbq	0x169(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x49(%rsp)
               	movzbq	0x16a(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4a(%rsp)
               	movzbq	0x16b(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4b(%rsp)
               	movzbq	0x16c(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4c(%rsp)
               	movzbq	0x16d(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4d(%rsp)
               	movzbq	0x16e(%rsp), %rsi
               	shlxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4e(%rsp)
               	movzbq	0x16f(%rsp), %rsi
               	shlxq	%rsi, %rax, %rax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movl	$0x3, %edx
               	movzbq	0x160(%rsp,%rax), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movl	$0x80, %eax
               	leaq	0x40(%rsp), %rdx
               	movzbq	0x160(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x40(%rsp)
               	movzbq	0x161(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x41(%rsp)
               	movzbq	0x162(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x42(%rsp)
               	movzbq	0x163(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x43(%rsp)
               	movzbq	0x164(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x44(%rsp)
               	movzbq	0x165(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x45(%rsp)
               	movzbq	0x166(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x46(%rsp)
               	movzbq	0x167(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x47(%rsp)
               	movzbq	0x168(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x48(%rsp)
               	movzbq	0x169(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x49(%rsp)
               	movzbq	0x16a(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4a(%rsp)
               	movzbq	0x16b(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4b(%rsp)
               	movzbq	0x16c(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4c(%rsp)
               	movzbq	0x16d(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4d(%rsp)
               	movzbq	0x16e(%rsp), %rsi
               	shrxq	%rsi, %rax, %rsi
               	movb	%sil, 0x4e(%rsp)
               	movzbq	0x16f(%rsp), %rsi
               	shrxq	%rsi, %rax, %rax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movl	$0x80, %edx
               	movzbq	0x160(%rsp,%rax), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	$-0x7, %rcx
               	movslq	0x110(%rsp), %rdi
               	movq	%rcx, %rax
               	cqto
               	idivq	%rdi
               	movq	%rax, %rdi
               	movslq	0x114(%rsp), %r9
               	movq	%rcx, %rax
               	cqto
               	idivq	%r9
               	movq	%rax, %r9
               	movslq	0x118(%rsp), %r10
               	movq	%rcx, %rax
               	cqto
               	idivq	%r10
               	movq	%rax, %r10
               	movslq	0x11c(%rsp), %r11
               	movq	%rcx, %rax
               	cqto
               	idivq	%r11
               	movl	%edi, 0x40(%rsp)
               	movl	%r9d, 0x44(%rsp)
               	movl	%r10d, 0x48(%rsp)
               	movl	%eax, 0x4c(%rsp)
               	xorl	%ecx, %ecx
               	movq	$-0x7, %rax
               	movl	0x110(%rsp,%rcx,4), %edi
               	cltd
               	idivl	%edi
               	movl	%eax, -0x10(%rbp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	$-0x7, %rcx
               	movslq	0x110(%rsp), %rdi
               	movq	%rcx, %rax
               	cqto
               	idivq	%rdi
               	movq	%rdx, %rdi
               	movslq	0x114(%rsp), %r8
               	movq	%rcx, %rax
               	cqto
               	idivq	%r8
               	movq	%rdx, %r8
               	movslq	0x118(%rsp), %r10
               	movq	%rcx, %rax
               	cqto
               	idivq	%r10
               	movq	%rdx, %r10
               	movslq	0x11c(%rsp), %r11
               	movq	%rcx, %rax
               	cqto
               	idivq	%r11
               	movl	%edi, 0x40(%rsp)
               	movl	%r8d, 0x44(%rsp)
               	movl	%r10d, 0x48(%rsp)
               	movl	%edx, 0x4c(%rsp)
               	xorl	%ecx, %ecx
               	movq	$-0x7, %rdi
               	movl	0x110(%rsp,%rcx,4), %r8d
               	movl	%edi, %eax
               	cltd
               	idivl	%r8d
               	movl	%edx, -0x10(%rbp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rdx
               	movzbq	0x60(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	imulq	$0x55555556, %rdx, %rdx # imm = 0x55555556
               	shrq	$0x20, %rdx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movslq	0x100(%rsp), %rax
               	movl	$0x92492493, %r11d      # imm = 0x92492493
               	imulq	%r11, %rax
               	sarq	$0x22, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addl	%eax, %ecx
               	movslq	0x104(%rsp), %rax
               	movl	$0x92492493, %r11d      # imm = 0x92492493
               	imulq	%r11, %rax
               	sarq	$0x22, %rax
               	movq	%rax, %rsi
               	shrq	$0x3f, %rsi
               	addl	%eax, %esi
               	movslq	0x108(%rsp), %rax
               	movl	$0x92492493, %r11d      # imm = 0x92492493
               	imulq	%r11, %rax
               	sarq	$0x22, %rax
               	movq	%rax, %r8
               	shrq	$0x3f, %r8
               	addl	%eax, %r8d
               	movslq	0x10c(%rsp), %rax
               	movl	$0x92492493, %r11d      # imm = 0x92492493
               	imulq	%r11, %rax
               	sarq	$0x22, %rax
               	movq	%rax, %r9
               	shrq	$0x3f, %r9
               	addl	%r9d, %eax
               	movl	%ecx, 0x40(%rsp)
               	movl	%esi, 0x44(%rsp)
               	movl	%r8d, 0x48(%rsp)
               	movl	%eax, 0x4c(%rsp)
               	xorl	%eax, %eax
               	movl	$0x92492493, %r8d       # imm = 0x92492493
               	movslq	0x100(%rsp,%rax,4), %rcx
               	imulq	%r8, %rcx
               	sarq	$0x22, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x3f, %rsi
               	addl	%esi, %ecx
               	movl	%ecx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movups	0x60(%rsp), %xmm0
               	movq	%rax, %xmm14
               	vpsubb	%xmm0, %xmm14, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	movzbq	0x60(%rsp,%rax), %rdx
               	negl	%edx
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movups	0x80(%rsp), %xmm0
               	movq	%rax, %xmm14
               	vpsubb	%xmm0, %xmm14, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	movsbq	0x80(%rsp,%rax), %rdx
               	negl	%edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movups	0x100(%rsp), %xmm0
               	movq	%rax, %xmm14
               	vpsubd	%xmm0, %xmm14, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	movl	0x100(%rsp,%rax,4), %edx
               	negl	%edx
               	movl	%edx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	movups	0x60(%rsp), %xmm1
               	vpxor	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rcx
               	notl	%ecx
               	andl	$0xff, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	movups	0x140(%rsp), %xmm1
               	vpxor	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movq	0x140(%rsp,%rax,8), %rdx
               	notq	%rdx
               	movq	%rdx, -0x10(%rbp,%rax,8)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rax
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpaddb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpaddb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	nopl	(%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rax
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpsubb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpsubb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	nopl	(%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rsi
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rax
               	movzbq	0x70(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rax
               	movzbq	0x71(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rax
               	movzbq	0x72(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rax
               	movzbq	0x73(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rax
               	movzbq	0x74(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rax
               	movzbq	0x75(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rax
               	movzbq	0x76(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rax
               	movzbq	0x77(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rax
               	movzbq	0x78(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rax
               	movzbq	0x79(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rax
               	movzbq	0x7a(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rax
               	movzbq	0x7b(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rax
               	movzbq	0x7c(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rax
               	movzbq	0x7d(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rax
               	movzbq	0x7e(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rax
               	movzbq	0x7f(%rsp), %rdx
               	imull	%edx, %eax
               	movb	%al, 0x4f(%rsp)
               	leaq	(%rsp), %rdx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rdx)
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rsi), %xmm14
               	vmovups	%xmm14, (%rcx)
               	leaq	0x40(%rsp), %rsi
               	movzbq	0x60(%rsp), %rax
               	movzbq	0x70(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x40(%rsp)
               	movzbq	0x21(%rsp), %rax
               	movzbq	0x71(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x41(%rsp)
               	movzbq	0x22(%rsp), %rax
               	movzbq	0x72(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x42(%rsp)
               	movzbq	0x23(%rsp), %rax
               	movzbq	0x73(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x43(%rsp)
               	movzbq	0x24(%rsp), %rax
               	movzbq	0x74(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x44(%rsp)
               	movzbq	0x25(%rsp), %rax
               	movzbq	0x75(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x45(%rsp)
               	movzbq	0x26(%rsp), %rax
               	movzbq	0x76(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x46(%rsp)
               	movzbq	0x27(%rsp), %rax
               	movzbq	0x77(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x47(%rsp)
               	movzbq	0x28(%rsp), %rax
               	movzbq	0x78(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x48(%rsp)
               	movzbq	0x29(%rsp), %rax
               	movzbq	0x79(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x49(%rsp)
               	movzbq	0x2a(%rsp), %rax
               	movzbq	0x7a(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x2b(%rsp), %rax
               	movzbq	0x7b(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x2c(%rsp), %rax
               	movzbq	0x7c(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x2d(%rsp), %rax
               	movzbq	0x7d(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x2e(%rsp), %rax
               	movzbq	0x7e(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x2f(%rsp), %rax
               	movzbq	0x7f(%rsp), %rdi
               	imull	%edi, %eax
               	movb	%al, 0x4f(%rsp)
               	vmovups	(%rsi), %xmm14
               	vmovups	%xmm14, (%rcx)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rdi
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rax
               	movzbq	0x70(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rax
               	movzbq	0x71(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rax
               	movzbq	0x72(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rax
               	movzbq	0x73(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rax
               	movzbq	0x74(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rax
               	movzbq	0x75(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rax
               	movzbq	0x76(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rax
               	movzbq	0x77(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rax
               	movzbq	0x78(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rax
               	movzbq	0x79(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rax
               	movzbq	0x7a(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rax
               	movzbq	0x7b(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rax
               	movzbq	0x7c(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rax
               	movzbq	0x7d(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rax
               	movzbq	0x7e(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rax
               	movzbq	0x7f(%rsp), %rsi
               	xorl	%edx, %edx
               	divl	%esi
               	movb	%al, 0x4f(%rsp)
               	leaq	(%rsp), %rsi
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rsi)
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rcx)
               	leaq	0x40(%rsp), %rdi
               	movzbq	0x60(%rsp), %rax
               	movzbq	0x70(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x40(%rsp)
               	movzbq	0x21(%rsp), %rax
               	movzbq	0x71(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x41(%rsp)
               	movzbq	0x22(%rsp), %rax
               	movzbq	0x72(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x42(%rsp)
               	movzbq	0x23(%rsp), %rax
               	movzbq	0x73(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x43(%rsp)
               	movzbq	0x24(%rsp), %rax
               	movzbq	0x74(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x44(%rsp)
               	movzbq	0x25(%rsp), %rax
               	movzbq	0x75(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x45(%rsp)
               	movzbq	0x26(%rsp), %rax
               	movzbq	0x76(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x46(%rsp)
               	movzbq	0x27(%rsp), %rax
               	movzbq	0x77(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x47(%rsp)
               	movzbq	0x28(%rsp), %rax
               	movzbq	0x78(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x48(%rsp)
               	movzbq	0x29(%rsp), %rax
               	movzbq	0x79(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x49(%rsp)
               	movzbq	0x2a(%rsp), %rax
               	movzbq	0x7a(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x4a(%rsp)
               	movzbq	0x2b(%rsp), %rax
               	movzbq	0x7b(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x4b(%rsp)
               	movzbq	0x2c(%rsp), %rax
               	movzbq	0x7c(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x4c(%rsp)
               	movzbq	0x2d(%rsp), %rax
               	movzbq	0x7d(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x4d(%rsp)
               	movzbq	0x2e(%rsp), %rax
               	movzbq	0x7e(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x4e(%rsp)
               	movzbq	0x2f(%rsp), %rax
               	movzbq	0x7f(%rsp), %r8
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%al, 0x4f(%rsp)
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rcx)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rdx
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rdi
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rsi
               	movzbq	0x70(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rsi
               	movzbq	0x71(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rsi
               	movzbq	0x72(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rsi
               	movzbq	0x73(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rsi
               	movzbq	0x74(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rsi
               	movzbq	0x75(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rsi
               	movzbq	0x76(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rsi
               	movzbq	0x77(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rsi
               	movzbq	0x78(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rsi
               	movzbq	0x79(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rsi
               	movzbq	0x7a(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rsi
               	movzbq	0x7b(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rsi
               	movzbq	0x7c(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rsi
               	movzbq	0x7d(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rsi
               	movzbq	0x7e(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rsi
               	movzbq	0x7f(%rsp), %r8
               	movl	%esi, %eax
               	xorl	%edx, %edx
               	divl	%r8d
               	movb	%dl, 0x4f(%rsp)
               	leaq	(%rsp), %rsi
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rsi)
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rcx)
               	leaq	0x40(%rsp), %rdi
               	movzbq	0x60(%rsp), %r8
               	movzbq	0x70(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x21(%rsp), %r8
               	movzbq	0x71(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x22(%rsp), %r8
               	movzbq	0x72(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x23(%rsp), %r8
               	movzbq	0x73(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x24(%rsp), %r8
               	movzbq	0x74(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x25(%rsp), %r8
               	movzbq	0x75(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x26(%rsp), %r8
               	movzbq	0x76(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x27(%rsp), %r8
               	movzbq	0x77(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x28(%rsp), %r8
               	movzbq	0x78(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x29(%rsp), %r8
               	movzbq	0x79(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x2a(%rsp), %r8
               	movzbq	0x7a(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x2b(%rsp), %r8
               	movzbq	0x7b(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x2c(%rsp), %r8
               	movzbq	0x7c(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x2d(%rsp), %r8
               	movzbq	0x7d(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x2e(%rsp), %r8
               	movzbq	0x7e(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x2f(%rsp), %r8
               	movzbq	0x7f(%rsp), %r9
               	movl	%r8d, %eax
               	xorl	%edx, %edx
               	divl	%r9d
               	movb	%dl, 0x4f(%rsp)
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rcx)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rdx
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rax
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpand	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpand	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	nopl	(%rax,%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rax
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpor	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpor	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rax
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	nopl	(%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rdx
               	movzbq	0x160(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	movzbq	0x161(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	movzbq	0x162(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	movzbq	0x163(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	movzbq	0x164(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	movzbq	0x165(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	movzbq	0x166(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	movzbq	0x167(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	movzbq	0x168(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	movzbq	0x169(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	movzbq	0x16a(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	movzbq	0x16b(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	movzbq	0x16c(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	movzbq	0x16d(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	movzbq	0x16e(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	movzbq	0x16f(%rsp), %rsi
               	shlxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4f(%rsp)
               	leaq	(%rsp), %rdx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rdx)
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	leaq	0x40(%rsp), %rax
               	movzbq	0x60(%rsp), %rsi
               	movzbq	0x160(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x40(%rsp)
               	movzbq	0x21(%rsp), %rsi
               	movzbq	0x161(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x41(%rsp)
               	movzbq	0x22(%rsp), %rsi
               	movzbq	0x162(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x42(%rsp)
               	movzbq	0x23(%rsp), %rsi
               	movzbq	0x163(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x43(%rsp)
               	movzbq	0x24(%rsp), %rsi
               	movzbq	0x164(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x44(%rsp)
               	movzbq	0x25(%rsp), %rsi
               	movzbq	0x165(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x45(%rsp)
               	movzbq	0x26(%rsp), %rsi
               	movzbq	0x166(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x46(%rsp)
               	movzbq	0x27(%rsp), %rsi
               	movzbq	0x167(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x47(%rsp)
               	movzbq	0x28(%rsp), %rsi
               	movzbq	0x168(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x48(%rsp)
               	movzbq	0x29(%rsp), %rsi
               	movzbq	0x169(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x49(%rsp)
               	movzbq	0x2a(%rsp), %rsi
               	movzbq	0x16a(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4a(%rsp)
               	movzbq	0x2b(%rsp), %rsi
               	movzbq	0x16b(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4b(%rsp)
               	movzbq	0x2c(%rsp), %rsi
               	movzbq	0x16c(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4c(%rsp)
               	movzbq	0x2d(%rsp), %rsi
               	movzbq	0x16d(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4d(%rsp)
               	movzbq	0x2e(%rsp), %rsi
               	movzbq	0x16e(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4e(%rsp)
               	movzbq	0x2f(%rsp), %rsi
               	movzbq	0x16f(%rsp), %rdi
               	shlxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4f(%rsp)
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rdx
               	movzbq	0x160(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	movzbq	0x161(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	movzbq	0x162(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	movzbq	0x163(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	movzbq	0x164(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	movzbq	0x165(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	movzbq	0x166(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	movzbq	0x167(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	movzbq	0x168(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	movzbq	0x169(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	movzbq	0x16a(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	movzbq	0x16b(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	movzbq	0x16c(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	movzbq	0x16d(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	movzbq	0x16e(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	movzbq	0x16f(%rsp), %rsi
               	shrxq	%rsi, %rdx, %rdx
               	movb	%dl, 0x4f(%rsp)
               	leaq	(%rsp), %rdx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rdx)
               	leaq	0x20(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	leaq	0x40(%rsp), %rax
               	movzbq	0x60(%rsp), %rsi
               	movzbq	0x160(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x40(%rsp)
               	movzbq	0x21(%rsp), %rsi
               	movzbq	0x161(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x41(%rsp)
               	movzbq	0x22(%rsp), %rsi
               	movzbq	0x162(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x42(%rsp)
               	movzbq	0x23(%rsp), %rsi
               	movzbq	0x163(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x43(%rsp)
               	movzbq	0x24(%rsp), %rsi
               	movzbq	0x164(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x44(%rsp)
               	movzbq	0x25(%rsp), %rsi
               	movzbq	0x165(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x45(%rsp)
               	movzbq	0x26(%rsp), %rsi
               	movzbq	0x166(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x46(%rsp)
               	movzbq	0x27(%rsp), %rsi
               	movzbq	0x167(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x47(%rsp)
               	movzbq	0x28(%rsp), %rsi
               	movzbq	0x168(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x48(%rsp)
               	movzbq	0x29(%rsp), %rsi
               	movzbq	0x169(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x49(%rsp)
               	movzbq	0x2a(%rsp), %rsi
               	movzbq	0x16a(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4a(%rsp)
               	movzbq	0x2b(%rsp), %rsi
               	movzbq	0x16b(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4b(%rsp)
               	movzbq	0x2c(%rsp), %rsi
               	movzbq	0x16c(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4c(%rsp)
               	movzbq	0x2d(%rsp), %rsi
               	movzbq	0x16d(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4d(%rsp)
               	movzbq	0x2e(%rsp), %rsi
               	movzbq	0x16e(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4e(%rsp)
               	movzbq	0x2f(%rsp), %rsi
               	movzbq	0x16f(%rsp), %rdi
               	shrxq	%rdi, %rsi, %rsi
               	movb	%sil, 0x4f(%rsp)
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movswq	0xc0(%rsp), %rax
               	movswq	0xd0(%rsp), %rcx
               	cqto
               	idivq	%rcx
               	movq	%rax, %rcx
               	movswq	0xc2(%rsp), %rax
               	movswq	0xd2(%rsp), %rsi
               	cqto
               	idivq	%rsi
               	movq	%rax, %rsi
               	movswq	0xc4(%rsp), %rax
               	movswq	0xd4(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movq	%rax, %rdi
               	movswq	0xc6(%rsp), %rax
               	movswq	0xd6(%rsp), %r8
               	cqto
               	idivq	%r8
               	movq	%rax, %r8
               	movswq	0xc8(%rsp), %rax
               	movswq	0xd8(%rsp), %r9
               	cqto
               	idivq	%r9
               	movq	%rax, %r9
               	movswq	0xca(%rsp), %rax
               	movswq	0xda(%rsp), %r10
               	cqto
               	idivq	%r10
               	movq	%rax, %r10
               	movswq	0xcc(%rsp), %rax
               	movswq	0xdc(%rsp), %r11
               	cqto
               	idivq	%r11
               	movq	%rax, %r11
               	movswq	0xce(%rsp), %rax
               	movswq	0xde(%rsp), %rdx
               	movq	%r10, -0x50(%rbp)
               	movq	%rdx, %r10
               	cqto
               	idivq	%r10
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, 0x20(%rsp)
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	movw	%si, 0x22(%rsp)
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	movw	%di, 0x24(%rsp)
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movw	%r8w, 0x26(%rsp)
               	andl	$0xffff, %r9d           # imm = 0xFFFF
               	movw	%r9w, 0x28(%rsp)
               	movq	-0x50(%rbp), %r10
               	andl	$0xffff, %r10d          # imm = 0xFFFF
               	movw	%r10w, 0x2a(%rsp)
               	andl	$0xffff, %r11d          # imm = 0xFFFF
               	movw	%r11w, 0x2c(%rsp)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movw	%ax, 0x2e(%rsp)
               	leaq	0xc0(%rsp), %rax
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	movswq	0xc0(%rsp), %rax
               	movswq	0xd0(%rsp), %rcx
               	cqto
               	idivq	%rcx
               	movq	%rax, %rcx
               	movswq	0xc2(%rsp), %rax
               	movswq	0xd2(%rsp), %rsi
               	cqto
               	idivq	%rsi
               	movq	%rax, %rsi
               	movswq	0xc4(%rsp), %rax
               	movswq	0xd4(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movq	%rax, %rdi
               	movswq	0xc6(%rsp), %rax
               	movswq	0xd6(%rsp), %r8
               	cqto
               	idivq	%r8
               	movq	%rax, %r8
               	movswq	0xc8(%rsp), %rax
               	movswq	0xd8(%rsp), %r9
               	cqto
               	idivq	%r9
               	movq	%rax, %r9
               	movswq	0xca(%rsp), %rax
               	movswq	0xda(%rsp), %r10
               	cqto
               	idivq	%r10
               	movq	%rax, %r10
               	movswq	0xcc(%rsp), %rax
               	movswq	0xdc(%rsp), %r11
               	cqto
               	idivq	%r11
               	movq	%rax, %r11
               	movswq	0xce(%rsp), %rax
               	movswq	0xde(%rsp), %rdx
               	movq	%r10, -0x50(%rbp)
               	movq	%rdx, %r10
               	cqto
               	idivq	%r10
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	movw	%cx, 0x40(%rsp)
               	andl	$0xffff, %esi           # imm = 0xFFFF
               	movw	%si, 0x42(%rsp)
               	andl	$0xffff, %edi           # imm = 0xFFFF
               	movw	%di, 0x44(%rsp)
               	andl	$0xffff, %r8d           # imm = 0xFFFF
               	movw	%r8w, 0x46(%rsp)
               	andl	$0xffff, %r9d           # imm = 0xFFFF
               	movw	%r9w, 0x48(%rsp)
               	movq	-0x50(%rbp), %r10
               	andl	$0xffff, %r10d          # imm = 0xFFFF
               	movw	%r10w, 0x4a(%rsp)
               	andl	$0xffff, %r11d          # imm = 0xFFFF
               	movw	%r11w, 0x4c(%rsp)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	movw	%ax, 0x4e(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x140(%rsp), %rdx
               	movq	0x140(%rsp), %rax
               	movq	0x150(%rsp), %rcx
               	imulq	%rcx, %rax
               	movq	0x148(%rsp), %rcx
               	movq	0x158(%rsp), %rsi
               	imulq	%rsi, %rcx
               	movq	%rax, 0x20(%rsp)
               	movq	%rcx, 0x28(%rsp)
               	leaq	0x40(%rsp), %rcx
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rcx)
               	movq	0x140(%rsp), %rax
               	movq	0x150(%rsp), %rdx
               	imulq	%rdx, %rax
               	movq	0x148(%rsp), %rdx
               	movq	0x158(%rsp), %rdi
               	imulq	%rdi, %rdx
               	movq	%rax, 0x40(%rsp)
               	movq	%rdx, 0x48(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	0x20(%rsp,%rax), %rdi
               	nop
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rax
               	leaq	(%rsp), %rcx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	leaq	0x40(%rsp), %rax
               	movzbq	0x60(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x1(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x2(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x3(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x4(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x5(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x6(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x7(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x8(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x9(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0xa(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0xb(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0xc(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0xd(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0xe(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0xf(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4f(%rsp)
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rcx)
               	leaq	0x40(%rsp), %rax
               	movzbq	0x60(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x40(%rsp)
               	movzbq	0x61(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x41(%rsp)
               	movzbq	0x62(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x42(%rsp)
               	movzbq	0x63(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x43(%rsp)
               	movzbq	0x64(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x44(%rsp)
               	movzbq	0x65(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x45(%rsp)
               	movzbq	0x66(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x46(%rsp)
               	movzbq	0x67(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x47(%rsp)
               	movzbq	0x68(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x48(%rsp)
               	movzbq	0x69(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x49(%rsp)
               	movzbq	0x6a(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4a(%rsp)
               	movzbq	0x6b(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4b(%rsp)
               	movzbq	0x6c(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4c(%rsp)
               	movzbq	0x6d(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4d(%rsp)
               	movzbq	0x6e(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4e(%rsp)
               	movzbq	0x6f(%rsp), %rdx
               	subl	$0x40, %edx
               	movb	%dl, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rdx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdx)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rsi
               	movzbq	0x20(%rsp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x60(%rsp), %rdx
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rdx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x60(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x40(%rsp)
               	movzbq	0x21(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x41(%rsp)
               	movzbq	0x22(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x42(%rsp)
               	movzbq	0x23(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x43(%rsp)
               	movzbq	0x24(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x44(%rsp)
               	movzbq	0x25(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x45(%rsp)
               	movzbq	0x26(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x46(%rsp)
               	movzbq	0x27(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x47(%rsp)
               	movzbq	0x28(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x48(%rsp)
               	movzbq	0x29(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x49(%rsp)
               	movzbq	0x2a(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4a(%rsp)
               	movzbq	0x2b(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4b(%rsp)
               	movzbq	0x2c(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4c(%rsp)
               	movzbq	0x2d(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4d(%rsp)
               	movzbq	0x2e(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4e(%rsp)
               	movzbq	0x2f(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4f(%rsp)
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x40(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x40(%rsp)
               	movzbq	0x21(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x41(%rsp)
               	movzbq	0x22(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x42(%rsp)
               	movzbq	0x23(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x43(%rsp)
               	movzbq	0x24(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x44(%rsp)
               	movzbq	0x25(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x45(%rsp)
               	movzbq	0x26(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x46(%rsp)
               	movzbq	0x27(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x47(%rsp)
               	movzbq	0x28(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x48(%rsp)
               	movzbq	0x29(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x49(%rsp)
               	movzbq	0x2a(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4a(%rsp)
               	movzbq	0x2b(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4b(%rsp)
               	movzbq	0x2c(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4c(%rsp)
               	movzbq	0x2d(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4d(%rsp)
               	movzbq	0x2e(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4e(%rsp)
               	movzbq	0x2f(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4f(%rsp)
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	leaq	0x40(%rsp), %rcx
               	movzbq	0x40(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x40(%rsp)
               	movzbq	0x21(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x41(%rsp)
               	movzbq	0x22(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x42(%rsp)
               	movzbq	0x23(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x43(%rsp)
               	movzbq	0x24(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x44(%rsp)
               	movzbq	0x25(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x45(%rsp)
               	movzbq	0x26(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x46(%rsp)
               	movzbq	0x27(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x47(%rsp)
               	movzbq	0x28(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x48(%rsp)
               	movzbq	0x29(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x49(%rsp)
               	movzbq	0x2a(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4a(%rsp)
               	movzbq	0x2b(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4b(%rsp)
               	movzbq	0x2c(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4c(%rsp)
               	movzbq	0x2d(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4d(%rsp)
               	movzbq	0x2e(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4e(%rsp)
               	movzbq	0x2f(%rsp), %rsi
               	subl	$0x40, %esi
               	movb	%sil, 0x4f(%rsp)
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rcx
               	subl	$0xc0, %ecx
               	andl	$0xff, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	vzeroupper
               	nopl	(%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x60(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	vpaddb	%xmm1, %xmm0, %xmm0
               	movl	$0x3, %eax
               	vpextrb	$0x0, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x0, %ecx, %xmm1, %xmm1
               	vpextrb	$0x1, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x1, %ecx, %xmm1, %xmm1
               	vpextrb	$0x2, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x2, %ecx, %xmm1, %xmm1
               	vpextrb	$0x3, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x3, %ecx, %xmm1, %xmm1
               	vpextrb	$0x4, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x4, %ecx, %xmm1, %xmm1
               	vpextrb	$0x5, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x5, %ecx, %xmm1, %xmm1
               	vpextrb	$0x6, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x6, %ecx, %xmm1, %xmm1
               	vpextrb	$0x7, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x7, %ecx, %xmm1, %xmm1
               	vpextrb	$0x8, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x8, %ecx, %xmm1, %xmm1
               	vpextrb	$0x9, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0x9, %ecx, %xmm1, %xmm1
               	vpextrb	$0xa, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0xa, %ecx, %xmm1, %xmm1
               	vpextrb	$0xb, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0xb, %ecx, %xmm1, %xmm1
               	vpextrb	$0xc, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0xc, %ecx, %xmm1, %xmm1
               	vpextrb	$0xd, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0xd, %ecx, %xmm1, %xmm1
               	vpextrb	$0xe, %xmm0, %ecx
               	imull	%eax, %ecx
               	vpinsrb	$0xe, %ecx, %xmm1, %xmm1
               	vpextrb	$0xf, %xmm0, %ecx
               	imull	%eax, %ecx
               	vmovdqa	%xmm1, %xmm0
               	vpinsrb	$0xf, %ecx, %xmm0, %xmm0
               	movups	0x60(%rsp), %xmm1
               	vpsubb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rsi
               	movzbq	0x70(%rsp,%rax), %rcx
               	addl	%esi, %ecx
               	andl	$0xff, %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	andl	$0xff, %ecx
               	subl	%esi, %ecx
               	andl	$0xff, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax,%rax)
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movslq	0x100(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addl	%ecx, %eax
               	vmovd	%eax, %xmm0
               	movslq	0x104(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addl	%ecx, %eax
               	vpinsrd	$0x1, %eax, %xmm0, %xmm0
               	movslq	0x108(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addl	%ecx, %eax
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	movslq	0x10c(%rsp), %rax
               	imulq	$0x55555556, %rax, %rax # imm = 0x55555556
               	sarq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addl	%ecx, %eax
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	xorl	%eax, %eax
               	movq	%rax, %xmm14
               	vpsubd	%xmm0, %xmm14, %xmm0
               	movups	0x110(%rsp), %xmm1
               	vpaddd	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	movslq	0x100(%rsp,%rax,4), %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	sarq	$0x20, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x3f, %rsi
               	addl	%ecx, %esi
               	movl	0x110(%rsp,%rax,4), %ecx
               	subl	%esi, %ecx
               	movl	%ecx, -0x10(%rbp,%rax,4)
               	incq	%rax
               	nop
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x60(%rsp), %xmm0
               	vpextrb	$0x0, %xmm0, %eax
               	movsbq	%al, %rax
               	sarq	$0x7, %rax
               	movsbq	%al, %rcx
               	movl	$0x1b, %eax
               	andl	%eax, %ecx
               	vpinsrb	$0x0, %ecx, %xmm1, %xmm1
               	vpextrb	$0x0, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x0, %ecx, %xmm2, %xmm2
               	vpextrb	$0x1, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x1, %ecx, %xmm2, %xmm2
               	vpextrb	$0x2, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x2, %ecx, %xmm2, %xmm2
               	vpextrb	$0x3, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x3, %ecx, %xmm2, %xmm2
               	vpextrb	$0x4, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x4, %ecx, %xmm2, %xmm2
               	vpextrb	$0x5, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x5, %ecx, %xmm2, %xmm2
               	vpextrb	$0x6, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x6, %ecx, %xmm2, %xmm2
               	vpextrb	$0x7, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x7, %ecx, %xmm2, %xmm2
               	vpextrb	$0x8, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x8, %ecx, %xmm2, %xmm2
               	vpextrb	$0x9, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0x9, %ecx, %xmm2, %xmm2
               	vpextrb	$0xa, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xa, %ecx, %xmm2, %xmm2
               	vpextrb	$0xb, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xb, %ecx, %xmm2, %xmm2
               	vpextrb	$0xc, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xc, %ecx, %xmm2, %xmm2
               	vpextrb	$0xd, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xd, %ecx, %xmm2, %xmm2
               	vpextrb	$0xe, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xe, %ecx, %xmm2, %xmm2
               	vpextrb	$0xf, %xmm0, %ecx
               	shll	%ecx
               	vpinsrb	$0xf, %ecx, %xmm2, %xmm2
               	vpextrb	$0x1, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0x1, %ecx, %xmm1, %xmm1
               	vpextrb	$0x2, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0x2, %ecx, %xmm1, %xmm1
               	vpextrb	$0x3, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0x3, %ecx, %xmm1, %xmm1
               	vpextrb	$0x4, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0x4, %ecx, %xmm1, %xmm1
               	vpextrb	$0x5, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0x5, %ecx, %xmm1, %xmm1
               	vpextrb	$0x6, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0x6, %ecx, %xmm1, %xmm1
               	vpextrb	$0x7, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0x7, %ecx, %xmm1, %xmm1
               	vpextrb	$0x8, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0x8, %ecx, %xmm1, %xmm1
               	vpextrb	$0x9, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0x9, %ecx, %xmm1, %xmm1
               	vpextrb	$0xa, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0xa, %ecx, %xmm1, %xmm1
               	vpextrb	$0xb, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0xb, %ecx, %xmm1, %xmm1
               	vpextrb	$0xc, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0xc, %ecx, %xmm1, %xmm1
               	vpextrb	$0xd, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0xd, %ecx, %xmm1, %xmm1
               	vpextrb	$0xe, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vpinsrb	$0xe, %ecx, %xmm1, %xmm1
               	vpextrb	$0xf, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	sarq	$0x7, %rcx
               	movsbq	%cl, %rcx
               	andl	%eax, %ecx
               	vmovdqa	%xmm1, %xmm0
               	vpinsrb	$0xf, %ecx, %xmm0, %xmm0
               	vpxor	%xmm0, %xmm2, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rcx
               	movsbq	%cl, %rdx
               	sarq	$0x7, %rdx
               	andl	$0x1b, %edx
               	shll	%ecx
               	andl	$0xff, %ecx
               	xorl	%edx, %ecx
               	movb	%cl, -0x10(%rbp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x60(%rsp), %xmm0
               	movups	0x80(%rsp), %xmm1
               	vpaddb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movzbq	0x60(%rsp,%rax), %rdx
               	movzbq	0x80(%rsp,%rax), %rsi
               	addl	%esi, %edx
               	andl	$0xff, %edx
               	movb	%dl, -0x10(%rbp,%rax)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x40(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x160(%rsp), %rdi
               	leaq	<rip>, %rax
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdi)
               	leaq	(%rsp), %r8
               	leaq	<rip>, %rax
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%r8)
               	leaq	0x40(%rsp), %rax
               	xorl	%ecx, %ecx
               	movl	$0x280042, 0x40(%rsp)   # imm = 0x280042
               	movl	$0x16001d, 0x44(%rsp)   # imm = 0x16001D
               	movl	$0x4030201, 0x48(%rsp)  # imm = 0x4030201
               	movl	$0x8070605, 0x4c(%rsp)  # imm = 0x8070605
               	leaq	0x20(%rsp), %rdx
               	vmovups	(%rax), %xmm14
               	vmovups	%xmm14, (%rdx)
               	movzbq	0x160(%rsp,%rcx), %rax
               	movzbq	(%rsp,%rcx), %r9
               	cltd
               	idivl	%r9d
               	andl	$0xff, %eax
               	movb	%al, -0x10(%rbp,%rcx)
               	incq	%rcx
               	vzeroupper
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rdx
               	movzbq	-0x10(%rbp,%rax), %rdi
               	nopl	(%rax,%rax)
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rcx
               	movsbq	0x160(%rsp), %rax
               	movsbq	(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x40(%rsp)
               	movsbq	0x161(%rsp), %rax
               	movsbq	0x1(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x41(%rsp)
               	movsbq	0x162(%rsp), %rax
               	movsbq	0x2(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x42(%rsp)
               	movsbq	0x163(%rsp), %rax
               	movsbq	0x3(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x43(%rsp)
               	movsbq	0x164(%rsp), %rax
               	movsbq	0x4(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x44(%rsp)
               	movsbq	0x165(%rsp), %rax
               	movsbq	0x5(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x45(%rsp)
               	movsbq	0x166(%rsp), %rax
               	movsbq	0x6(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x46(%rsp)
               	movsbq	0x167(%rsp), %rax
               	movsbq	0x7(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x47(%rsp)
               	movsbq	0x168(%rsp), %rax
               	movsbq	0x8(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x48(%rsp)
               	movsbq	0x169(%rsp), %rax
               	movsbq	0x9(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x49(%rsp)
               	movsbq	0x16a(%rsp), %rax
               	movsbq	0xa(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4a(%rsp)
               	movsbq	0x16b(%rsp), %rax
               	movsbq	0xb(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4b(%rsp)
               	movsbq	0x16c(%rsp), %rax
               	movsbq	0xc(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4c(%rsp)
               	movsbq	0x16d(%rsp), %rax
               	movsbq	0xd(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4d(%rsp)
               	movsbq	0x16e(%rsp), %rax
               	movsbq	0xe(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4e(%rsp)
               	movsbq	0x16f(%rsp), %rax
               	movsbq	0xf(%rsp), %rdi
               	cqto
               	idivq	%rdi
               	movb	%al, 0x4f(%rsp)
               	leaq	0x20(%rsp), %rax
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movsbq	0x160(%rsp,%rcx), %rax
               	movsbq	(%rsp,%rcx), %rdi
               	cltd
               	idivl	%edi
               	movb	%al, -0x10(%rbp,%rcx)
               	incq	%rcx
               	vzeroupper
               	nop
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x20(%rsp,%rax), %rsi
               	movzbq	-0x10(%rbp,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	$0x68, %eax
               	leave
               	retq
               	movl	$0x67, %eax
               	leave
               	retq
               	movl	$0x5f, %eax
               	leave
               	retq
               	movl	$0x5e, %eax
               	leave
               	retq
               	movl	$0x5d, %eax
               	leave
               	retq
               	movl	$0x5c, %eax
               	leave
               	retq
               	movl	$0x5b, %eax
               	leave
               	retq
               	movl	$0x5a, %eax
               	leave
               	retq
               	movl	$0x59, %eax
               	leave
               	retq
               	movl	$0x58, %eax
               	leave
               	retq
               	movl	$0x57, %eax
               	leave
               	retq
               	movl	$0x56, %eax
               	leave
               	retq
               	movl	$0x55, %eax
               	leave
               	retq
               	movl	$0x54, %eax
               	leave
               	retq
               	movl	$0x53, %eax
               	leave
               	retq
               	movl	$0x52, %eax
               	leave
               	retq
               	movl	$0x51, %eax
               	leave
               	retq
               	movl	$0x50, %eax
               	leave
               	retq
               	movl	$0x4f, %eax
               	leave
               	retq
               	movl	$0x4e, %eax
               	leave
               	retq
               	movl	$0x4d, %eax
               	leave
               	retq
               	movl	$0x4c, %eax
               	leave
               	retq
               	movl	$0x4b, %eax
               	leave
               	retq
               	movl	$0x4a, %eax
               	leave
               	retq
               	movl	$0x49, %eax
               	leave
               	retq
               	movl	$0x60, %eax
               	leave
               	retq
               	movl	$0x48, %eax
               	leave
               	retq
               	movl	$0x66, %eax
               	leave
               	retq
               	movl	$0x65, %eax
               	leave
               	retq
               	movl	$0x64, %eax
               	leave
               	retq
               	movl	$0x63, %eax
               	leave
               	retq
               	movl	$0x62, %eax
               	leave
               	retq
               	movl	$0x61, %eax
               	leave
               	retq
               	movl	$0x47, %eax
               	leave
               	retq
               	movl	$0x46, %eax
               	leave
               	retq
               	movl	$0x45, %eax
               	leave
               	retq
               	movl	$0x44, %eax
               	leave
               	retq
               	movl	$0x43, %eax
               	leave
               	retq
               	movl	$0x42, %eax
               	leave
               	retq
               	movl	$0x41, %eax
               	leave
               	retq
               	movl	$0x40, %eax
               	leave
               	retq
               	movl	$0x3f, %eax
               	leave
               	retq
               	movl	$0x3e, %eax
               	leave
               	retq
               	movl	$0x3d, %eax
               	leave
               	retq
               	movl	$0x3c, %eax
               	leave
               	retq
               	movl	$0x3b, %eax
               	leave
               	retq
               	movl	$0x3a, %eax
               	leave
               	retq
               	movl	$0x39, %eax
               	leave
               	retq
               	movl	$0x38, %eax
               	leave
               	retq
               	movl	$0x37, %eax
               	leave
               	retq
               	movl	$0x36, %eax
               	leave
               	retq
               	movl	$0x35, %eax
               	leave
               	retq
               	movl	$0x34, %eax
               	leave
               	retq
               	movl	$0x33, %eax
               	leave
               	retq
               	movl	$0x32, %eax
               	leave
               	retq
               	movl	$0x31, %eax
               	leave
               	retq
               	movl	$0x30, %eax
               	leave
               	retq
               	movl	$0x2f, %eax
               	leave
               	retq
               	movl	$0x2e, %eax
               	leave
               	retq
               	movl	$0x2d, %eax
               	leave
               	retq
               	movl	$0x2c, %eax
               	leave
               	retq
               	movl	$0x2b, %eax
               	leave
               	retq
               	movl	$0x2a, %eax
               	leave
               	retq
               	movl	$0x29, %eax
               	leave
               	retq
               	movl	$0x28, %eax
               	leave
               	retq
               	movl	$0x27, %eax
               	leave
               	retq
               	movl	$0x26, %eax
               	leave
               	retq
               	movl	$0x25, %eax
               	leave
               	retq
               	movl	$0x24, %eax
               	leave
               	retq
               	movl	$0x23, %eax
               	leave
               	retq
               	movl	$0x22, %eax
               	leave
               	retq
               	movl	$0x21, %eax
               	leave
               	retq
               	movl	$0x20, %eax
               	leave
               	retq
               	movl	$0x1f, %eax
               	leave
               	retq
               	movl	$0x1e, %eax
               	leave
               	retq
               	movl	$0x1d, %eax
               	leave
               	retq
               	movl	$0x1c, %eax
               	leave
               	retq
               	movl	$0x1b, %eax
               	leave
               	retq
               	movl	$0x1a, %eax
               	leave
               	retq
               	movl	$0x19, %eax
               	leave
               	retq
               	movl	$0x18, %eax
               	leave
               	retq
               	movl	$0x17, %eax
               	leave
               	retq
               	movl	$0x16, %eax
               	leave
               	retq
               	movl	$0x15, %eax
               	leave
               	retq
               	movl	$0x14, %eax
               	leave
               	retq
               	movl	$0x13, %eax
               	leave
               	retq
               	movl	$0x12, %eax
               	leave
               	retq
               	movl	$0x11, %eax
               	leave
               	retq
               	movl	$0x10, %eax
               	leave
               	retq
               	movl	$0xf, %eax
               	leave
               	retq
               	movl	$0xe, %eax
               	leave
               	retq
               	movl	$0xd, %eax
               	leave
               	retq
               	movl	$0xc, %eax
               	leave
               	retq
               	movl	$0xb, %eax
               	leave
               	retq
               	movl	$0xa, %eax
               	leave
               	retq
               	movl	$0x9, %eax
               	leave
               	retq
               	movl	$0x8, %eax
               	leave
               	retq
               	movl	$0x7, %eax
               	leave
               	retq
               	movl	$0x6, %eax
               	leave
               	retq
               	movl	$0x5, %eax
               	leave
               	retq
               	movl	$0x4, %eax
               	leave
               	retq
               	movl	$0x3, %eax
               	leave
               	retq
               	movl	$0x2, %eax
               	leave
               	retq
               	movl	$0x1, %eax
               	leave
               	retq
