
sse41_integer_lanes_follow_the_sdm.x64:	file format elf64-x86-64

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

<check_products_packs>:
               	subq	$0x78, %rsp
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0x3(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rsi), %rdx
               	orq	%rdx, %rcx
               	imulq	%rcx, %rax
               	movb	%al, 0x20(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x22(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x23(%rsp)
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0x7(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rsi), %rdx
               	orq	%rdx, %rcx
               	imulq	%rcx, %rax
               	movb	%al, 0x24(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x25(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x26(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x27(%rsp)
               	movzbq	0xb(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0xb(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rsi), %rdx
               	orq	%rdx, %rcx
               	imulq	%rcx, %rax
               	movb	%al, 0x28(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x29(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x2a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x2b(%rsp)
               	movzbq	0xf(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0xf(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xd(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rsi), %rdx
               	orq	%rdx, %rcx
               	imulq	%rcx, %rax
               	movb	%al, 0x2c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x2d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x2e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x2f(%rsp)
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	movzbq	0x3(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1f, %rdx
               	movabsq	$-0x100000000, %r8      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r8
               	testq	%rdx, %rdx
               	cmovneq	%r8, %rcx
               	imulq	%rcx, %rax
               	movb	%al, 0x30(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x31(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x32(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x33(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x34(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x35(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x36(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x37(%rsp)
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0x7(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x3(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	$-0x1, %rdx
               	xorl	%r8d, %r8d
               	cmpq	%rcx, %rax
               	movq	%r8, %rax
               	cmovgq	%rdx, %rax
               	movb	%al, 0x50(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x51(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x52(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x53(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x54(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x55(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x56(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x57(%rsp)
               	movzbq	0xb(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	movzbq	0xb(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1f, %rdx
               	movabsq	$-0x100000000, %r8      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r8
               	testq	%rdx, %rdx
               	cmovneq	%r8, %rcx
               	imulq	%rcx, %rax
               	movb	%al, 0x38(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x39(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x3a(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x3b(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x3c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x3d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x3e(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x3f(%rsp)
               	movzbq	0xf(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xb(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rdi), %rcx
               	orq	%rcx, %rax
               	movzbq	0xf(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xd(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xb(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	$-0x1, %rdx
               	xorl	%r8d, %r8d
               	cmpq	%rcx, %rax
               	movq	%r8, %rax
               	cmovgq	%rdx, %rax
               	movb	%al, 0x58(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x59(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x5a(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x5b(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x5c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x5d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x5e(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x5f(%rsp)
               	xorl	%r9d, %r9d
               	movabsq	$-0x100000000, %r10     # imm = 0xFFFFFFFF00000000
               	movq	%r9, %rcx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	shlq	%rdx
               	movb	%al, 0x40(%rsp,%rdx)
               	shrq	$0x8, %rax
               	movb	%al, 0x41(%rsp,%rdx)
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	cmpl	$0x4, %ecx
               	movq	%rsi, %r8
               	cmovlq	%rdi, %r8
               	movq	%rcx, %rdx
               	andq	$0x3, %rdx
               	shlq	$0x2, %rdx
               	movzbq	0x3(%r8,%rdx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r8,%rdx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r8,%rdx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r8,%rdx), %rdx
               	orq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1f, %rdx
               	movq	%rax, %r8
               	orq	%r10, %r8
               	testq	%rdx, %rdx
               	cmovneq	%r8, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%r9, %rax
               	jmp	<addr>
               	movl	$0xffff, %edx           # imm = 0xFFFF
               	cmpq	$0xffff, %rax           # imm = 0xFFFF
               	cmovgq	%rdx, %rax
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpmulld	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x60(%rsp)
               	movups	%xmm0, 0x10(%rsp)
               	movups	%xmm1, (%rsp)
               	leaq	0x60(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x10(%rsp), %xmm14
               	movups	(%rsp), %xmm15
               	vpmuldq	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x60(%rsp), %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x10(%rsp), %xmm14
               	movups	(%rsp), %xmm15
               	vpackusdw	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x60(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x10(%rsp), %xmm14
               	movups	(%rsp), %xmm15
               	vpcmpgtq	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x60(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x78, %rsp
               	retq
               	movl	$0x2, %eax
               	jmp	<addr>

<check_blends>:
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rdx, %r14
               	movq	%rsi, %rbp
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x20(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vpblendw	$0x0, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2,3,4,5,6,7]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x8, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %r15
               	cmovneq	%rcx, %r15
               	xorl	%eax, %eax
               	movl	$0xff, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x20(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vpblendw	$0xff, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0,1,2,3,4,5,6,7]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	xorl	%eax, %eax
               	movl	$0xa5, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x20(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vpblendw	$0xa5, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0],xmm0[1],xmm1[2],xmm0[3,4],xmm1[5],xmm0[6],xmm1[7]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	xorl	%eax, %eax
               	movl	$0x3c, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x20(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vpblendw	$0x3c, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm1[2,3,4,5],xmm0[6,7]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	xorl	%eax, %eax
               	movl	$0x81, %ecx
               	sarxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x20(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vpblendw	$0x81, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0],xmm0[1,2,3,4,5,6],xmm1[7]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	testb	$-0x80, (%r14,%rax)
               	je	<addr>
               	movzbq	(%rbp,%rax), %rcx
               	jmp	<addr>
               	movzbq	(%rbx,%rax), %rcx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	movups	(%r14), %xmm2
               	vpblendvb	%xmm2, %xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	cmoveq	%r15, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq

<check_elements>:
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movzbq	0x3(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rsi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movslq	%eax, %r14
               	movzbq	0xf(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xb(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rsi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rsi), %rbp
               	orq	%rax, %rbp
               	xorl	%r15d, %r15d
               	movups	(%rbx), %xmm0
               	pextrb	$0x0, %xmm0, %eax
               	movzbq	(%rbx), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movups	(%rbx), %xmm0
               	pextrb	$0x9, %xmm0, %eax
               	movzbq	0x9(%rbx), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	pextrb	$0xf, %xmm0, %eax
               	movzbq	0xf(%rbx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x10, %r15d
               	movups	(%rbx), %xmm0
               	pextrd	$0x3, %xmm0, %ecx
               	movzbq	0xf(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rbx), %rdx
               	orq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1f, %rdx
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movups	(%rbx), %xmm0
               	pextrq	$0x0, %xmm0, %rcx
               	movzbq	0x7(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rdx
               	orq	%rdx, %rax
               	cmpq	%rax, %rcx
               	jne	<addr>
               	pextrq	$0x1, %xmm0, %rcx
               	movzbq	0xf(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xb(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rbx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rbx), %rdx
               	orq	%rdx, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x10, %r15d
               	leaq	0x20(%rsp), %rsi
               	movups	(%rbx), %xmm14
               	movups	%xmm14, (%rsi)
               	movb	%r14b, 0x2b(%rsp)
               	movups	(%rbx), %xmm0
               	pinsrb	$0xb, %r14d, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	leaq	0x20(%rsp), %rsi
               	movups	(%rbx), %xmm14
               	movups	%xmm14, (%rsi)
               	movb	%r14b, 0x28(%rsp)
               	movq	%r14, %rax
               	shrq	$0x8, %rax
               	movb	%al, 0x29(%rsp)
               	movq	%r14, %rax
               	shrq	$0x10, %rax
               	movb	%al, 0x2a(%rsp)
               	movq	%r14, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x2b(%rsp)
               	movups	(%rbx), %xmm0
               	pinsrd	$0x2, %r14d, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r15
               	leaq	0x20(%rsp), %rsi
               	movups	(%rbx), %xmm14
               	movups	%xmm14, (%rsi)
               	movb	%bpl, 0x28(%rsp)
               	movq	%rbp, %rax
               	shrq	$0x8, %rax
               	movb	%al, 0x29(%rsp)
               	movq	%rbp, %rax
               	shrq	$0x10, %rax
               	movb	%al, 0x2a(%rsp)
               	movq	%rbp, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x2b(%rsp)
               	movq	%rbp, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0x2c(%rsp)
               	movq	%rbp, %rax
               	shrq	$0x28, %rax
               	movb	%al, 0x2d(%rsp)
               	movq	%rbp, %rax
               	shrq	$0x30, %rax
               	movb	%al, 0x2e(%rsp)
               	movq	%rbp, %rax
               	shrq	$0x38, %rax
               	movb	%al, 0x2f(%rsp)
               	movups	(%rbx), %xmm0
               	pinsrq	$0x1, %rbp, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%r15, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq

<check_ptest>:
               	subq	$0x38, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	leaq	0x18(%rsp), %rcx
               	movzbq	(%rbp), %rax
               	movzbq	(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x18(%rsp)
               	movzbq	0x1(%rbp), %rax
               	movzbq	0x1(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x19(%rsp)
               	movzbq	0x2(%rbp), %rax
               	movzbq	0x2(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1a(%rsp)
               	movzbq	0x3(%rbp), %rax
               	movzbq	0x3(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1b(%rsp)
               	movzbq	0x4(%rbp), %rax
               	movzbq	0x4(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1c(%rsp)
               	movzbq	0x5(%rbp), %rax
               	movzbq	0x5(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1d(%rsp)
               	movzbq	0x6(%rbp), %rax
               	movzbq	0x6(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1e(%rsp)
               	movzbq	0x7(%rbp), %rax
               	movzbq	0x7(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x1f(%rsp)
               	movzbq	0x8(%rbp), %rax
               	movzbq	0x8(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x20(%rsp)
               	movzbq	0x9(%rbp), %rax
               	movzbq	0x9(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x21(%rsp)
               	movzbq	0xa(%rbp), %rax
               	movzbq	0xa(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x22(%rsp)
               	movzbq	0xb(%rbp), %rax
               	movzbq	0xb(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x23(%rsp)
               	movzbq	0xc(%rbp), %rax
               	movzbq	0xc(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x24(%rsp)
               	movzbq	0xd(%rbp), %rax
               	movzbq	0xd(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x25(%rsp)
               	movzbq	0xe(%rbp), %rax
               	movzbq	0xe(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x26(%rsp)
               	movzbq	0xf(%rbp), %rax
               	movzbq	0xf(%rsi), %rdx
               	andl	%edx, %eax
               	andl	$0x11, %eax
               	movb	%al, 0x27(%rsp)
               	xorl	%edi, %edi
               	movq	%rbp, 0x28(%rsp)
               	movq	%rsi, 0x30(%rsp)
               	movq	%rcx, 0x38(%rsp)
               	vpcmpeqd	%xmm3, %xmm3, %xmm3
               	movq	%rdi, %rbx
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jge	<addr>
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	movq	%rdx, %r8
               	movq	0x28(%rsp,%rdi,8), %r9
               	movzbq	(%r9,%rcx), %r11
               	movq	0x28(%rsp,%rax,8), %r10
               	movzbq	(%r10,%rcx), %rsi
               	andl	%esi, %r11d
               	testl	%r11d, %r11d
               	sete	%sil
               	movzbq	%sil, %rsi
               	andl	%esi, %r8d
               	movzbq	(%r9,%rcx), %rsi
               	movzbq	(%r10,%rcx), %r9
               	andnl	%r9d, %esi, %esi
               	testl	%esi, %esi
               	sete	%sil
               	movzbq	%sil, %rsi
               	andl	%esi, %edx
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	movq	0x28(%rsp,%rdi,8), %rsi
               	movups	(%rsi), %xmm0
               	movq	0x28(%rsp,%rax,8), %rcx
               	movups	(%rcx), %xmm1
               	vpand	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	%r8d, %ecx
               	jne	<addr>
               	vpxor	%xmm3, %xmm0, %xmm2
               	vpand	%xmm1, %xmm2, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	vpand	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	xorl	%esi, %esi
               	testq	%rcx, %rcx
               	je	<addr>
               	vpxor	%xmm3, %xmm0, %xmm2
               	vpand	%xmm1, %xmm2, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %r9
               	orq	%r9, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%edx, %edx
               	sete	%r9b
               	movzbq	%r9b, %r9
               	testl	%r8d, %r8d
               	cmovneq	%rsi, %r9
               	cmpl	%r9d, %ecx
               	jne	<addr>
               	vpand	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	%r8d, %ecx
               	jne	<addr>
               	vpand	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rcx
               	vpextrq	$0x1, %xmm2, %rsi
               	orq	%rsi, %rcx
               	xorl	%esi, %esi
               	testq	%rcx, %rcx
               	je	<addr>
               	vpxor	%xmm3, %xmm0, %xmm0
               	vpand	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	vpextrq	$0x1, %xmm0, %r9
               	orq	%r9, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%r8d, %r8d
               	cmovneq	%rsi, %rdx
               	cmpl	%edx, %ecx
               	je	<addr>
               	movl	$0x20, %ebx
               	jmp	<addr>
               	movq	%rsi, %rcx
               	jmp	<addr>
               	movq	%rsi, %rcx
               	jmp	<addr>
               	incq	%rdi
               	cmpl	$0x3, %edi
               	jl	<addr>
               	cmpb	$-0x1, (%rbp)
               	sete	%al
               	movzbq	%al, %rax
               	cmpb	$-0x1, 0x1(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x2(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x3(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x4(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x5(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x6(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x7(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x8(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0x9(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xa(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xb(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xc(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xd(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xe(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	cmpb	$-0x1, 0xf(%rbp)
               	sete	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	movups	(%rbp), %xmm0
               	vpcmpeqd	%xmm0, %xmm0, %xmm2
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	vpand	%xmm2, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpxor	%xmm1, %xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x20, %ebx
               	movq	%rbx, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x38, %rsp
               	retq

<check_mpsadbw>:
               	subq	$0x30, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	xorl	%eax, %eax
               	movzbq	(%rbx,%rax), %rcx
               	movzbq	(%rbp), %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rdx
               	leaq	0x1(%rax), %rsi
               	movzbq	0x1(%rbx,%rax), %rcx
               	movzbq	0x1(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x2(%rbx,%rax), %rcx
               	movzbq	0x2(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x3(%rbx,%rax), %rcx
               	movzbq	0x3(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rdx, %rcx
               	shlq	%rax
               	movb	%cl, 0x20(%rsp,%rax)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rax)
               	movq	%rsi, %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vmpsadbw	$0x0, %xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x80, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %r14
               	cmovneq	%rcx, %r14
               	xorl	%eax, %eax
               	movzbq	(%rbx,%rax), %rcx
               	movzbq	0x4(%rbp), %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rdx
               	leaq	0x1(%rax), %rsi
               	movzbq	0x1(%rbx,%rax), %rcx
               	movzbq	0x5(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x2(%rbx,%rax), %rcx
               	movzbq	0x6(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x3(%rbx,%rax), %rcx
               	movzbq	0x7(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rdx, %rcx
               	shlq	%rax
               	movb	%cl, 0x20(%rsp,%rax)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rax)
               	movq	%rsi, %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vmpsadbw	$0x1, %xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	xorl	%eax, %eax
               	movzbq	(%rbx,%rax), %rcx
               	movzbq	0x8(%rbp), %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rdx
               	leaq	0x1(%rax), %rsi
               	movzbq	0x1(%rbx,%rax), %rcx
               	movzbq	0x9(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x2(%rbx,%rax), %rcx
               	movzbq	0xa(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x3(%rbx,%rax), %rcx
               	movzbq	0xb(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rdx, %rcx
               	shlq	%rax
               	movb	%cl, 0x20(%rsp,%rax)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rax)
               	movq	%rsi, %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vmpsadbw	$0x2, %xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	xorl	%eax, %eax
               	movzbq	(%rbx,%rax), %rcx
               	movzbq	0xc(%rbp), %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rdx
               	leaq	0x1(%rax), %rsi
               	movzbq	0x1(%rbx,%rax), %rcx
               	movzbq	0xd(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x2(%rbx,%rax), %rcx
               	movzbq	0xe(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x3(%rbx,%rax), %rcx
               	movzbq	0xf(%rbp), %rdi
               	subq	%rdi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	addq	%rdx, %rcx
               	shlq	%rax
               	movb	%cl, 0x20(%rsp,%rax)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rax)
               	movq	%rsi, %rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vmpsadbw	$0x3, %xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	xorl	%eax, %eax
               	movzbq	0x4(%rbx,%rax), %rcx
               	movzbq	(%rbp), %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rdx
               	movzbq	0x5(%rbx,%rax), %rcx
               	movzbq	0x1(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x6(%rbx,%rax), %rcx
               	movzbq	0x2(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x7(%rbx,%rax), %rcx
               	movzbq	0x3(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rdx, %rcx
               	movq	%rax, %rsi
               	shlq	%rsi
               	movb	%cl, 0x20(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vmpsadbw	$0x4, %xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	xorl	%eax, %eax
               	movzbq	0x4(%rbx,%rax), %rcx
               	movzbq	0x4(%rbp), %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rdx
               	movzbq	0x5(%rbx,%rax), %rcx
               	movzbq	0x5(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x6(%rbx,%rax), %rcx
               	movzbq	0x6(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x7(%rbx,%rax), %rcx
               	movzbq	0x7(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rdx, %rcx
               	movq	%rax, %rsi
               	shlq	%rsi
               	movb	%cl, 0x20(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vmpsadbw	$0x5, %xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	xorl	%eax, %eax
               	movzbq	0x4(%rbx,%rax), %rcx
               	movzbq	0x8(%rbp), %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rdx
               	movzbq	0x5(%rbx,%rax), %rcx
               	movzbq	0x9(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x6(%rbx,%rax), %rcx
               	movzbq	0xa(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x7(%rbx,%rax), %rcx
               	movzbq	0xb(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rdx, %rcx
               	movq	%rax, %rsi
               	shlq	%rsi
               	movb	%cl, 0x20(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vmpsadbw	$0x6, %xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	xorl	%eax, %eax
               	movzbq	0x4(%rbx,%rax), %rcx
               	movzbq	0xc(%rbp), %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rdx
               	movzbq	0x5(%rbx,%rax), %rcx
               	movzbq	0xd(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x6(%rbx,%rax), %rcx
               	movzbq	0xe(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rcx, %rdx
               	movzbq	0x7(%rbx,%rax), %rcx
               	movzbq	0xf(%rbp), %rsi
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	addq	%rdx, %rcx
               	movq	%rax, %rsi
               	shlq	%rsi
               	movb	%cl, 0x20(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x21(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vmpsadbw	$0x7, %xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	movq	%r14, %rbp
               	cmovneq	%rcx, %rbp
               	leaq	<rip>, %rax # <addr>
               	movups	(%rbx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	(%rax), %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movq	%rbx, %rsi
               	leaq	0x30(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x80, %ecx
               	testq	%rax, %rax
               	cmoveq	%rbp, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq

<main>:
               	subq	$0x1a8, %rsp            # imm = 0x1A8
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r10d, %r10d
               	movq	%r10, 0x178(%rsp)
               	movq	0x178(%rsp), %r12
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x180(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, %cs:0x190(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x1a0(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	movq	0x178(%rsp), %rax
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imull	$0x7, %ecx, %ecx
               	subl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x190(%rsp), %rax
               	leaq	0x180(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x180(%rsp), %xmm0
               	movups	0x190(%rsp), %xmm1
               	vpminsb	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x30(%rsp)
               	vpmaxsb	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x40(%rsp)
               	vpminuw	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x50(%rsp)
               	vpmaxuw	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x60(%rsp)
               	vpminsd	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x70(%rsp)
               	vpmaxsd	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x80(%rsp)
               	vpminud	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x90(%rsp)
               	vpmaxud	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xa0(%rsp)
               	xorl	%r13d, %r13d
               	leaq	<rip>, %rcx # <addr>
               	movq	%r13, %rax
               	shrq	%rax
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	xorl	%r11d, %r11d
               	movl	(%rax), %edi
               	movslq	0x4(%rax), %r14
               	leal	-0x1(%rdi), %esi
               	movq	%r13, %r15
               	andq	$0x1, %r15
               	movl	$0x10, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %r11d
               	jge	<addr>
               	xorl	%eax, %eax
               	movl	%edi, %edx
               	imull	%r11d, %edx
               	movq	%rsi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%rdx,%rcx), %r8d
               	movslq	%r8d, %r8
               	movzbq	0x180(%rsp,%r8), %r8
               	orq	%r8, %rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	cmpl	$0x8, %edi
               	jge	<addr>
               	movl	%edi, %edx
               	shll	$0x3, %edx
               	leal	-0x1(%rdx), %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	movslq	%edx, %rdx
               	shlxq	%rdx, %rcx, %rcx
               	orq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movl	%edi, %r8d
               	imull	%r11d, %r8d
               	movq	%rsi, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%r8,%rdx), %r9d
               	movslq	%r9d, %r9
               	movzbq	0x190(%rsp,%r9), %r9
               	orq	%r9, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	cmpl	$0x8, %edi
               	jge	<addr>
               	movl	%edi, %r8d
               	shll	$0x3, %r8d
               	leal	-0x1(%r8), %edx
               	movslq	%edx, %rdx
               	shrxq	%rdx, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	movq	$-0x1, %rdx
               	movslq	%r8d, %r8
               	shlxq	%r8, %rdx, %rdx
               	orq	%rdx, %rcx
               	cmpq	%rcx, %rax
               	setl	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rcx, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	testq	%r14, %r14
               	cmoveq	%rdx, %r8
               	testq	%r15, %r15
               	je	<addr>
               	xorl	%edx, %edx
               	cmpq	%rcx, %rax
               	setne	%r9b
               	movzbq	%r9b, %r9
               	testl	%r8d, %r8d
               	movq	%r9, %r8
               	cmovneq	%rdx, %r8
               	testq	%r8, %r8
               	cmovneq	%rax, %rcx
               	movl	%edi, %r8d
               	imull	%r11d, %r8d
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leal	(%r8,%rax), %r9d
               	movslq	%r9d, %r9
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rcx, %r10
               	movb	%r10b, 0x1b0(%rsp,%r9)
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	incl	%r11d
               	movl	$0x10, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %r11d
               	jl	<addr>
               	leaq	0x30(%rsp), %rax
               	movq	%r13, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rax
               	movups	(%rax), %xmm0
               	movups	%xmm0, 0x1c0(%rsp)
               	leaq	0x1c0(%rsp), %rdi
               	leaq	0x1b0(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r13
               	cmpl	$0x8, %r13d
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	%r12d, %r10d
               	orl	%eax, %r10d
               	movq	%r10, 0x170(%rsp)
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	callq	<addr>
               	movq	0x170(%rsp), %r10
               	orl	%eax, %r10d
               	movq	%r10, 0x170(%rsp)
               	movups	0x180(%rsp), %xmm0
               	pmovsxbw	%xmm0, %xmm1
               	movups	%xmm1, 0xb0(%rsp)
               	pmovsxbd	%xmm0, %xmm1
               	movups	%xmm1, 0xc0(%rsp)
               	pmovsxbq	%xmm0, %xmm1
               	movups	%xmm1, 0xd0(%rsp)
               	pmovsxwd	%xmm0, %xmm1
               	movups	%xmm1, 0xe0(%rsp)
               	pmovsxwq	%xmm0, %xmm1
               	movups	%xmm1, 0xf0(%rsp)
               	pmovsxdq	%xmm0, %xmm1
               	movups	%xmm1, 0x100(%rsp)
               	pmovzxbw	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,xmm0[1],zero,xmm0[2],zero,xmm0[3],zero,xmm0[4],zero,xmm0[5],zero,xmm0[6],zero,xmm0[7],zero
               	movups	%xmm1, 0x110(%rsp)
               	pmovzxbd	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,zero,zero,xmm0[1],zero,zero,zero,xmm0[2],zero,zero,zero,xmm0[3],zero,zero,zero
               	movups	%xmm1, 0x120(%rsp)
               	pmovzxbq	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,zero,zero,zero,zero,zero,zero,xmm0[1],zero,zero,zero,zero,zero,zero,zero
               	movups	%xmm1, 0x130(%rsp)
               	pmovzxwd	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,xmm0[1],zero,xmm0[2],zero,xmm0[3],zero
               	movups	%xmm1, 0x140(%rsp)
               	pmovzxwq	%xmm0, %xmm1            # xmm1 = xmm0[0],zero,zero,zero,xmm0[1],zero,zero,zero
               	movups	%xmm1, 0x150(%rsp)
               	pmovzxdq	%xmm0, %xmm0            # xmm0 = xmm0[0],zero,xmm0[1],zero
               	movups	%xmm0, 0x160(%rsp)
               	xorl	%r15d, %r15d
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0x2aaaaaab, %r15, %rax # imm = 0x2AAAAAAB
               	shrq	$0x20, %rax
               	imulq	$0x6, %rax, %rdx
               	movq	%r15, %rax
               	subq	%rdx, %rax
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	xorl	%r11d, %r11d
               	movl	(%rax), %ebp
               	movl	0x4(%rax), %esi
               	leal	-0x1(%rbp), %edi
               	movl	%ebp, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r13
               	movslq	%eax, %rax
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %r12
               	cmpl	$0x6, %r15d
               	setl	%r14b
               	movzbq	%r14b, %r14
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %r11d
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movl	%ebp, %r8d
               	imull	%r11d, %r8d
               	movq	%rdi, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%r8,%rax), %r9d
               	movslq	%r9d, %r9
               	movzbq	0x180(%rsp,%r9), %r9
               	orq	%r9, %rcx
               	decl	%eax
               	testl	%eax, %eax
               	jge	<addr>
               	nopl	(%rax,%rax)
               	testq	%r14, %r14
               	je	<addr>
               	cmpl	$0x8, %ebp
               	jge	<addr>
               	shrxq	%r13, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	orq	%r12, %rcx
               	movl	%esi, %r8d
               	imull	%r11d, %r8d
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	(%r8,%rax), %r9d
               	movslq	%r9d, %r9
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rcx, %r10
               	movb	%r10b, 0x1b0(%rsp,%r9)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	incl	%r11d
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %r11d
               	jl	<addr>
               	leaq	0xb0(%rsp), %rax
               	movq	%r15, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rax
               	movups	(%rax), %xmm0
               	movups	%xmm0, 0x1c0(%rsp)
               	leaq	0x1c0(%rsp), %rdi
               	leaq	0x1b0(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r15
               	cmpl	$0xc, %r15d
               	jl	<addr>
               	xorl	%r12d, %r12d
               	movq	%r12, %r10
               	movq	0x170(%rsp), %r12
               	orl	%r10d, %r12d
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	leaq	0x1a0(%rsp), %rdx
               	callq	<addr>
               	orl	%eax, %r12d
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %r12d
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %r12d
               	leaq	0x1b0(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	movq	%rax, %rdi
               	shlq	%rdi
               	movzbq	0x181(%rsp,%rdi), %rsi
               	shll	$0x8, %esi
               	movzbq	0x180(%rsp,%rdi), %rdi
               	orl	%edi, %esi
               	movq	%rcx, %r8
               	shlq	%r8
               	movzbq	0x181(%rsp,%r8), %rdi
               	shll	$0x8, %edi
               	movzbq	0x180(%rsp,%r8), %r8
               	orl	%r8d, %edi
               	cmpl	%edi, %esi
               	cmovbq	%rax, %rcx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movq	%rcx, %rsi
               	shlq	%rsi
               	movzbq	0x181(%rsp,%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x180(%rsp,%rsi), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x1b0(%rsp)
               	shrq	$0x8, %rax
               	movb	%al, 0x1b1(%rsp)
               	movb	%cl, 0x1b2(%rsp)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x1b3(%rsp)
               	movups	0x180(%rsp), %xmm0
               	phminposuw	%xmm0, %xmm0
               	movups	%xmm0, 0x1c0(%rsp)
               	leaq	0x1c0(%rsp), %rdi
               	leaq	0x1b0(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	xorl	%ecx, %ecx
               	movl	$0x40, %edx
               	testq	%rax, %rax
               	cmovneq	%rdx, %rcx
               	jmp	<addr>
               	movl	$0x4, %r12d
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	orl	%ecx, %r12d
               	leaq	0x180(%rsp), %rdi
               	leaq	0x190(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %r12d
               	addq	$0x1, 0x178(%rsp)
               	movq	0x178(%rsp), %rax
               	cmpl	$0x12c, %eax            # imm = 0x12C
               	jl	<addr>
               	movq	%r12, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x1a8, %rsp            # imm = 0x1A8
               	retq
