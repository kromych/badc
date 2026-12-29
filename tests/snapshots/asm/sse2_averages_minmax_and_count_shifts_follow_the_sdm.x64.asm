
sse2_averages_minmax_and_count_shifts_follow_the_sdm.x64:	file format elf64-x86-64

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

<check_products_and_averages>:
               	subq	$0x50, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	movzbq	0x1(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movzbq	0x1(%rbp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbp), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x20(%rsp)
               	shrq	$0x8, %rdx
               	movb	%dl, 0x21(%rsp)
               	addq	%rcx, %rax
               	incq	%rax
               	shrq	%rax
               	movb	%al, 0x40(%rsp)
               	shrq	$0x8, %rax
               	movb	%al, 0x41(%rsp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	movzbq	0x3(%rbp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rbp), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x22(%rsp)
               	shrq	$0x8, %rdx
               	movb	%dl, 0x23(%rsp)
               	addq	%rcx, %rax
               	incq	%rax
               	shrq	%rax
               	movb	%al, 0x42(%rsp)
               	shrq	$0x8, %rax
               	movb	%al, 0x43(%rsp)
               	movzbq	0x5(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rbx), %rcx
               	orq	%rcx, %rax
               	movzbq	0x5(%rbp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rbp), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x24(%rsp)
               	shrq	$0x8, %rdx
               	movb	%dl, 0x25(%rsp)
               	addq	%rcx, %rax
               	incq	%rax
               	shrq	%rax
               	movb	%al, 0x44(%rsp)
               	shrq	$0x8, %rax
               	movb	%al, 0x45(%rsp)
               	movzbq	0x7(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rbx), %rcx
               	orq	%rcx, %rax
               	movzbq	0x7(%rbp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rbp), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x26(%rsp)
               	shrq	$0x8, %rdx
               	movb	%dl, 0x27(%rsp)
               	addq	%rcx, %rax
               	incq	%rax
               	shrq	%rax
               	movb	%al, 0x46(%rsp)
               	shrq	$0x8, %rax
               	movb	%al, 0x47(%rsp)
               	movzbq	0x9(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rbx), %rcx
               	orq	%rcx, %rax
               	movzbq	0x9(%rbp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rbp), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x28(%rsp)
               	shrq	$0x8, %rdx
               	movb	%dl, 0x29(%rsp)
               	addq	%rcx, %rax
               	incq	%rax
               	shrq	%rax
               	movb	%al, 0x48(%rsp)
               	shrq	$0x8, %rax
               	movb	%al, 0x49(%rsp)
               	movzbq	0xb(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rbx), %rcx
               	orq	%rcx, %rax
               	movzbq	0xb(%rbp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rbp), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x2a(%rsp)
               	shrq	$0x8, %rdx
               	movb	%dl, 0x2b(%rsp)
               	addq	%rcx, %rax
               	incq	%rax
               	shrq	%rax
               	movb	%al, 0x4a(%rsp)
               	shrq	$0x8, %rax
               	movb	%al, 0x4b(%rsp)
               	movzbq	0xd(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rbx), %rcx
               	orq	%rcx, %rax
               	movzbq	0xd(%rbp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rbp), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x2c(%rsp)
               	shrq	$0x8, %rdx
               	movb	%dl, 0x2d(%rsp)
               	addq	%rcx, %rax
               	incq	%rax
               	shrq	%rax
               	movb	%al, 0x4c(%rsp)
               	shrq	$0x8, %rax
               	movb	%al, 0x4d(%rsp)
               	movzbq	0xf(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rbx), %rcx
               	orq	%rcx, %rax
               	movzbq	0xf(%rbp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rbp), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x2e(%rsp)
               	shrq	$0x8, %rdx
               	movb	%dl, 0x2f(%rsp)
               	addq	%rcx, %rax
               	incq	%rax
               	shrq	%rax
               	movb	%al, 0x4e(%rsp)
               	shrq	$0x8, %rax
               	movb	%al, 0x4f(%rsp)
               	movzbq	(%rbx), %rax
               	movzbq	(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x30(%rsp)
               	movzbq	0x1(%rbx), %rax
               	movzbq	0x1(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x31(%rsp)
               	movzbq	0x2(%rbx), %rax
               	movzbq	0x2(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x32(%rsp)
               	movzbq	0x3(%rbx), %rax
               	movzbq	0x3(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x33(%rsp)
               	movzbq	0x4(%rbx), %rax
               	movzbq	0x4(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x34(%rsp)
               	movzbq	0x5(%rbx), %rax
               	movzbq	0x5(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x35(%rsp)
               	movzbq	0x6(%rbx), %rax
               	movzbq	0x6(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x36(%rsp)
               	movzbq	0x7(%rbx), %rax
               	movzbq	0x7(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x37(%rsp)
               	movzbq	0x8(%rbx), %rax
               	movzbq	0x8(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x38(%rsp)
               	movzbq	0x9(%rbx), %rax
               	movzbq	0x9(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x39(%rsp)
               	movzbq	0xa(%rbx), %rax
               	movzbq	0xa(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x3a(%rsp)
               	movzbq	0xb(%rbx), %rax
               	movzbq	0xb(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x3b(%rsp)
               	movzbq	0xc(%rbx), %rax
               	movzbq	0xc(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x3c(%rsp)
               	movzbq	0xd(%rbx), %rax
               	movzbq	0xd(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x3d(%rsp)
               	movzbq	0xe(%rbx), %rax
               	movzbq	0xe(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x3e(%rsp)
               	movzbq	0xf(%rbx), %rax
               	movzbq	0xf(%rbp), %rcx
               	addq	%rcx, %rax
               	incq	%rax
               	sarq	%rax
               	movb	%al, 0x3f(%rsp)
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vpmulhuw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %r14d
               	xorl	%ecx, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %r14
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vpavgb	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%rbp), %xmm1
               	vpavgw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	orl	$0x2, %r14d
               	movq	%r14, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x50, %rsp
               	retq

<check_count_shifts>:
               	subq	$0xd8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rsi, 0xb8(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, 0xc0(%rsp)
               	movq	0xc0(%rsp), %r11
               	movq	%r11, 0xc8(%rsp)
               	leaq	0xd8(%rsp), %rax
               	movq	0xb8(%rsp), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rax)
               	leaq	<rip>, %rax # <addr>
               	movq	0xc0(%rsp), %r10
               	movq	(%rax,%r10,8), %rax
               	movups	(%rbx), %xmm0
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsllw	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpslld	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x40(%rsp)
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsllq	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x50(%rsp)
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrlw	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x60(%rsp)
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrld	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x70(%rsp)
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrlq	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x80(%rsp)
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsraw	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x90(%rsp)
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovaq	%rcx, %rax
               	movq	%rax, %xmm14
               	psrad	%xmm14, %xmm0
               	movups	%xmm0, 0xa0(%rsp)
               	xorl	%r12d, %r12d
               	leaq	<rip>, %rax # <addr>
               	movq	%r12, %rcx
               	shlq	$0x3, %rcx
               	addq	%rcx, %rax
               	movl	(%rax), %r8d
               	movl	0x4(%rax), %r14d
               	leaq	<rip>, %rax # <addr>
               	movq	0xc0(%rsp), %r10
               	movq	(%rax,%r10,8), %r15
               	leal	-0x1(%r8), %edi
               	movl	%r8d, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %rsi
               	movslq	%eax, %r13
               	xorl	%ebp, %ebp
               	movl	$0x10, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %ebp
               	jge	<addr>
               	cmpl	$0x2, %r14d
               	sete	%r11b
               	movzbq	%r11b, %r11
               	xorl	%eax, %eax
               	movl	%r8d, %edx
               	imull	%ebp, %edx
               	movq	%rdi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%rdx,%rcx), %r10d
               	movslq	%r10d, %r10
               	movzbq	(%rbx,%r10), %r10
               	orq	%r10, %rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	nopl	(%rax)
               	testq	%r11, %r11
               	je	<addr>
               	cmpl	$0x8, %r8d
               	jge	<addr>
               	shrxq	%rsi, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	shlxq	%r13, %rcx, %rcx
               	orq	%rcx, %rax
               	testl	%r14d, %r14d
               	jne	<addr>
               	xorl	%ecx, %ecx
               	shlxq	%r15, %rax, %rax
               	cmpq	%r13, %r15
               	cmovbq	%rax, %rcx
               	movl	%r8d, %edx
               	imull	%ebp, %edx
               	xorl	%eax, %eax
               	cmpl	%r8d, %eax
               	jge	<addr>
               	leal	(%rdx,%rax), %r10d
               	movslq	%r10d, %r10
               	movl	%eax, %r11d
               	shll	$0x3, %r11d
               	movslq	%r11d, %r11
               	shrxq	%r11, %rcx, %r11
               	movb	%r11b, 0xe0(%rsp,%r10)
               	incl	%eax
               	cmpl	%r8d, %eax
               	jl	<addr>
               	jmp	<addr>
               	cmpl	$0x1, %r14d
               	jne	<addr>
               	xorl	%ecx, %ecx
               	shrxq	%r15, %rax, %rax
               	cmpq	%r13, %r15
               	cmovbq	%rax, %rcx
               	jmp	<addr>
               	xorl	%eax, %eax
               	movl	%r8d, %edx
               	imull	%ebp, %edx
               	movq	%rdi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%rdx,%rcx), %r10d
               	movslq	%r10d, %r10
               	movzbq	(%rbx,%r10), %r10
               	orq	%r10, %rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	cmpl	$0x8, %r8d
               	jge	<addr>
               	shrxq	%rsi, %rax, %rcx
               	nopl	(%rax)
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	shlxq	%r13, %rcx, %rcx
               	orq	%rcx, %rax
               	leal	-0x1(%r13), %ecx
               	movslq	%ecx, %rcx
               	movslq	%r15d, %rdx
               	cmpq	%r13, %r15
               	cmovbq	%rdx, %rcx
               	sarxq	%rcx, %rax, %rcx
               	jmp	<addr>
               	incl	%ebp
               	movl	$0x10, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %ebp
               	jl	<addr>
               	leaq	0x30(%rsp), %rax
               	movq	%r12, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rax
               	movups	(%rax), %xmm0
               	movups	%xmm0, 0xf0(%rsp)
               	leaq	0xf0(%rsp), %rdi
               	leaq	0xe0(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x8, %ecx
               	testq	%rax, %rax
               	movq	0xc8(%rsp), %r11
               	movq	%r11, %r10
               	cmovneq	%rcx, %r10
               	movq	%r10, 0xc8(%rsp)
               	incq	%r12
               	cmpl	$0x8, %r12d
               	jl	<addr>
               	addq	$0x1, 0xc0(%rsp)
               	nopw	%cs:(%rax,%rax)
               	nop
               	movq	0xc0(%rsp), %rax
               	cmpl	$0x12, %eax
               	jb	<addr>
               	movq	0xc8(%rsp), %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xd8, %rsp
               	retq

<check_byte_shifts>:
               	subq	$0x28, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movzbq	(%rbx), %rax
               	movb	%al, 0x10(%rsp)
               	movzbq	0x1(%rbx), %rax
               	movb	%al, 0x11(%rsp)
               	movzbq	0x2(%rbx), %rax
               	movb	%al, 0x12(%rsp)
               	movzbq	0x3(%rbx), %rax
               	movb	%al, 0x13(%rsp)
               	movzbq	0x4(%rbx), %rax
               	movb	%al, 0x14(%rsp)
               	movzbq	0x5(%rbx), %rax
               	movb	%al, 0x15(%rsp)
               	movzbq	0x6(%rbx), %rax
               	movb	%al, 0x16(%rsp)
               	movzbq	0x7(%rbx), %rax
               	movb	%al, 0x17(%rsp)
               	movzbq	0x8(%rbx), %rax
               	movb	%al, 0x18(%rsp)
               	movzbq	0x9(%rbx), %rax
               	movb	%al, 0x19(%rsp)
               	movzbq	0xa(%rbx), %rax
               	movb	%al, 0x1a(%rsp)
               	movzbq	0xb(%rbx), %rax
               	movb	%al, 0x1b(%rsp)
               	movzbq	0xc(%rbx), %rax
               	movb	%al, 0x1c(%rsp)
               	movzbq	0xd(%rbx), %rax
               	movb	%al, 0x1d(%rsp)
               	movzbq	0xe(%rbx), %rax
               	movb	%al, 0x1e(%rsp)
               	movzbq	0xf(%rbx), %rax
               	movb	%al, 0x1f(%rsp)
               	movups	(%rbx), %xmm0
               	pslldq	$0x0, %xmm0             # xmm0 = xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %rbp
               	cmovneq	%rcx, %rbp
               	movzbq	(%rbx), %rax
               	movb	%al, 0x10(%rsp)
               	movzbq	0x1(%rbx), %rax
               	movb	%al, 0x11(%rsp)
               	movzbq	0x2(%rbx), %rax
               	movb	%al, 0x12(%rsp)
               	movzbq	0x3(%rbx), %rax
               	movb	%al, 0x13(%rsp)
               	movzbq	0x4(%rbx), %rax
               	movb	%al, 0x14(%rsp)
               	movzbq	0x5(%rbx), %rax
               	movb	%al, 0x15(%rsp)
               	movzbq	0x6(%rbx), %rax
               	movb	%al, 0x16(%rsp)
               	movzbq	0x7(%rbx), %rax
               	movb	%al, 0x17(%rsp)
               	movzbq	0x8(%rbx), %rax
               	movb	%al, 0x18(%rsp)
               	movzbq	0x9(%rbx), %rax
               	movb	%al, 0x19(%rsp)
               	movzbq	0xa(%rbx), %rax
               	movb	%al, 0x1a(%rsp)
               	movzbq	0xb(%rbx), %rax
               	movb	%al, 0x1b(%rsp)
               	movzbq	0xc(%rbx), %rax
               	movb	%al, 0x1c(%rsp)
               	movzbq	0xd(%rbx), %rax
               	movb	%al, 0x1d(%rsp)
               	movzbq	0xe(%rbx), %rax
               	movb	%al, 0x1e(%rsp)
               	movzbq	0xf(%rbx), %rax
               	movb	%al, 0x1f(%rsp)
               	movups	(%rbx), %xmm0
               	psrldq	$0x0, %xmm0             # xmm0 = xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x10(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	nop
               	cmpl	$0x1, %eax
               	jl	<addr>
               	movzbq	-0x1(%rbx,%rax), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	pslldq	$0x1, %xmm0             # xmm0 = zero,xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14]
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%sil, 0x10(%rsp,%rax)
               	movq	%rdx, %rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x1(%rax), %rdx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0x1(%rbx,%rax), %rsi
               	jmp	<addr>
               	movq	%rcx, %rsi
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	psrldq	$0x1, %xmm0             # xmm0 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x10(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	cmpl	$0x9, %eax
               	jl	<addr>
               	movzbq	-0x9(%rbx,%rax), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	pslldq	$0x9, %xmm0             # xmm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,xmm0[0,1,2,3,4,5,6]
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x10(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0x9(%rax), %edx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0x9(%rbx,%rax), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	psrldq	$0x9, %xmm0             # xmm0 = xmm0[9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero,zero
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x10(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	nopl	(%rax)
               	cmpl	$0xf, %eax
               	jl	<addr>
               	movzbq	(%rbx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	pslldq	$0xf, %xmm0             # xmm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,xmm0[0]
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x10(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0xf(%rax), %edx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0xf(%rbx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	psrldq	$0xf, %xmm0             # xmm0 = xmm0[15],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	movw	$0x0, 0x10(%rsp)
               	movw	$0x0, 0x12(%rsp)
               	movw	$0x0, 0x14(%rsp)
               	movw	$0x0, 0x16(%rsp)
               	movw	$0x0, 0x18(%rsp)
               	movw	$0x0, 0x1a(%rsp)
               	movw	$0x0, 0x1c(%rsp)
               	movw	$0x0, 0x1e(%rsp)
               	movups	(%rbx), %xmm0
               	pslldq	$0x10, %xmm0            # xmm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	movw	$0x0, 0x10(%rsp)
               	movw	$0x0, 0x12(%rsp)
               	movw	$0x0, 0x14(%rsp)
               	movw	$0x0, 0x16(%rsp)
               	movw	$0x0, 0x18(%rsp)
               	movw	$0x0, 0x1a(%rsp)
               	movw	$0x0, 0x1c(%rsp)
               	movw	$0x0, 0x1e(%rsp)
               	movups	(%rbx), %xmm0
               	psrldq	$0x10, %xmm0            # xmm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	movups	%xmm0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmoveq	%rbp, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x28, %rsp
               	retq

<check_moves>:
               	subq	$0x48, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	leaq	0x20(%rsp), %rsi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rsi)
               	movq	(%rbx), %r10
               	movq	%r10, (%rsi)
               	movzbq	0xf(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xb(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rbx), %rbp
               	orq	%rax, %rbp
               	leaq	0x30(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x8(%rbx), %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	xorps	%xmm14, %xmm14
               	cvtsi2ss	%rbp, %xmm14
               	movsd	%xmm14, 0x18(%rsp)
               	movups	(%rbx), %xmm0
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vmovq	%rbp, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	leaq	0x40(%rsp), %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	(%rbx), %rcx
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
               	vmovq	<rip>, %xmm0 # <addr>
               	cvtss2si	%xmm0, %rax
               	cmpq	$-0x2, %rax
               	jne	<addr>
               	vmovq	<rip>, %xmm0 # <addr>
               	cvttss2si	%xmm0, %rax
               	cmpq	$-0x2, %rax
               	jne	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rbp, %xmm0
               	movsd	0x18(%rsp), %xmm15
               	ucomiss	%xmm15, %xmm0
               	jp	<addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x48, %rsp
               	retq
               	movl	$0x40, %eax
               	jmp	<addr>

<main>:
               	subq	$0x120, %rsp            # imm = 0x120
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r14d, %r14d
               	movq	%r14, %rbx
               	jmp	<addr>
               	orl	%r15d, %ebx
               	leaq	0x78(%rsp), %rdi
               	callq	<addr>
               	orl	%eax, %ebx
               	incl	%r14d
               	cmpl	$0x12c, %r14d           # imm = 0x12C
               	jge	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x78(%rsp,%rcx)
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
               	movb	%al, 0x88(%rsp,%rcx)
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
               	leaq	0x78(%rsp), %rdi
               	leaq	0x88(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %ebx
               	xorl	%eax, %eax
               	movq	%rax, %rdi
               	shlq	%rdi
               	movzbq	0x79(%rsp,%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x78(%rsp,%rdi), %r8
               	orq	%r8, %rcx
               	movq	%rcx, %r8
               	shrq	$0xf, %r8
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testq	%r8, %r8
               	movq	%rcx, %r8
               	cmovneq	%r9, %r8
               	movzbq	0x89(%rsp,%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x88(%rsp,%rdi), %rdi
               	orq	%rdi, %rcx
               	movq	%rcx, %rdi
               	shrq	$0xf, %rdi
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testq	%rdi, %rdi
               	movq	%rcx, %rdi
               	cmovneq	%r9, %rdi
               	cmpl	%edi, %r8d
               	movq	%rdi, %r10
               	cmovlq	%r8, %r10
               	movq	%rax, %rcx
               	shlq	%rcx
               	movb	%r10b, 0x98(%rsp,%rcx)
               	shrq	$0x8, %r10
               	movb	%r10b, 0x99(%rsp,%rcx)
               	cmpl	%edi, %r8d
               	cmovgq	%r8, %rdi
               	movb	%dil, 0xa8(%rsp,%rcx)
               	shrq	$0x8, %rdi
               	movb	%dil, 0xa9(%rsp,%rcx)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movzbq	0x78(%rsp,%rax), %rcx
               	movzbq	0x88(%rsp,%rax), %rdi
               	cmpl	%edi, %ecx
               	cmovgeq	%rdi, %rcx
               	movb	%cl, 0xb8(%rsp,%rax)
               	movzbq	0x78(%rsp,%rax), %rcx
               	movzbq	0x88(%rsp,%rax), %rdi
               	cmpl	%edi, %ecx
               	cmovleq	%rdi, %rcx
               	movb	%cl, 0xc8(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x78(%rsp), %xmm0
               	movups	0x88(%rsp), %xmm1
               	vpminsw	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x108(%rsp)
               	movups	%xmm0, 0x60(%rsp)
               	movups	%xmm1, 0x50(%rsp)
               	leaq	0x108(%rsp), %rdi
               	leaq	0x98(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x60(%rsp), %xmm14
               	movups	0x50(%rsp), %xmm15
               	vpmaxsw	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x108(%rsp)
               	leaq	0x108(%rsp), %rdi
               	leaq	0xa8(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x60(%rsp), %xmm14
               	movups	0x50(%rsp), %xmm15
               	vpminub	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x108(%rsp)
               	leaq	0x108(%rsp), %rdi
               	leaq	0xb8(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x60(%rsp), %xmm14
               	movups	0x50(%rsp), %xmm15
               	vpmaxub	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x108(%rsp)
               	leaq	0x108(%rsp), %rdi
               	leaq	0xc8(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	movl	%ebx, %r15d
               	orl	%eax, %r15d
               	leaq	0x78(%rsp), %rdi
               	leaq	0x88(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %r15d
               	leaq	0x78(%rsp), %rdi
               	callq	<addr>
               	orl	%eax, %r15d
               	leaq	0x78(%rsp), %rbp
               	xorl	%ebx, %ebx
               	movq	%rbx, %rcx
               	jmp	<addr>
               	movb	%al, 0xd8(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x20, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rdi
               	shrq	$0x3c, %rdi
               	cmpl	$0x4, %edi
               	jae	<addr>
               	leaq	<rip>, %rdi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rdi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	0xd8(%rsp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	movups	0x78(%rsp), %xmm0
               	movups	0x88(%rsp), %xmm1
               	movups	%xmm0, 0x30(%rsp)
               	movups	%xmm1, 0x40(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	testb	$-0x80, 0x40(%rsp,%rax)
               	je	<addr>
               	movsbq	0x30(%rsp,%rax), %rcx
               	movb	%cl, 0x3(%rdi,%rax)
               	jmp	<addr>
               	leaq	0xf8(%rsp), %rax
               	leaq	0xd8(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	testb	$-0x80, 0x88(%rsp,%rax)
               	je	<addr>
               	movzbq	0x78(%rsp,%rax), %rsi
               	movb	%sil, 0xfb(%rsp,%rax)
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	%cs:0xf8(%rsp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbx
               	leaq	<rip>, %r10 # <addr>
               	clflush	(%r10)
               	leaq	<rip>, %r10 # <addr>
               	leaq	0x3f(%r10), %r10
               	clflush	(%r10)
               	leaq	<rip>, %rdi # <addr>
               	leaq	0xf8(%rsp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbx
               	movups	0x78(%rsp), %xmm0
               	movl	$0x0, 0x118(%rsp)
               	movzbq	0x8f(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x8e(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8d(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8c(%rsp), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movl	%eax, 0x118(%rsp)
               	movzbq	0x97(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x96(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x95(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x94(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x93(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x92(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x91(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x90(%rsp), %rcx
               	movq	%rax, %r13
               	orq	%rcx, %r13
               	movups	%xmm0, 0xc8(%rsp)
               	movq	%rbp, %rsi
               	leaq	0xc8(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	%cs:0x118(%rsp), %ecx
               	movzbq	%cs:0x8f(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x8e(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8d(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8c(%rsp), %rdx
               	orq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0x1f, %rdx
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x97(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x96(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x95(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x94(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x93(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x92(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x91(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x90(%rsp), %rcx
               	orq	%rcx, %rax
               	cmpq	%rax, %r13
               	je	<addr>
               	movl	$0x20, %ebx
               	jmp	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movq	%rbx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x120, %rsp            # imm = 0x120
               	retq
