
aggregate_return_from_alloca.x64:	file format elf64-x86-64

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

<touch>:
               	movq	%rdi, <rip> # <addr>
               	retq

<fl>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r12
               	movq	%r12, %rax
               	shlq	$0x4, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rbx
               	subq	%r11, %rbx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rbx, %rsp
               	leaq	(%r12,%r12,2), %r13
               	xorl	%eax, %eax
               	cmpq	%r12, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rbx, %rcx
               	leaq	(%rax,%r13), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	movsd	%xmm0, -0x8(%rsp)
               	fldl	-0x8(%rsp)
               	fstpt	(%rcx)
               	incq	%rax
               	cmpq	%r12, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leaq	(%r13,%r12), %rax
               	fldt	(%rbx)
               	fstpl	-0x8(%rsp)
               	movsd	-0x8(%rsp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	%xmm0, -0x8(%rsp)
               	fldl	-0x8(%rsp)
               	fstpt	(%rbx)
               	movq	%rbx, %rcx
               	fldt	(%rcx)
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	leave
               	retq

<ff>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r12
               	movq	%r12, %rax
               	shlq	$0x3, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rbx
               	subq	%r11, %rbx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rbx, %rsp
               	leaq	(%r12,%r12,2), %r13
               	xorl	%eax, %eax
               	cmpq	%r12, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rbx, %rcx
               	leaq	(%rax,%r13), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	incq	%rdx
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rdx, %xmm1
               	movss	%xmm0, (%rcx)
               	movss	%xmm1, 0x4(%rcx)
               	incq	%rax
               	cmpq	%r12, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leaq	(%r13,%r12), %rax
               	movss	(%rbx), %xmm1
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	addss	%xmm0, %xmm1
               	movss	%xmm1, (%rbx)
               	vaddss	0x4(%rbx), %xmm0, %xmm0
               	movss	%xmm0, 0x4(%rbx)
               	movq	%rbx, %rcx
               	movsd	(%rcx), %xmm0
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	leave
               	retq

<fu>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r12
               	movq	%r12, %rax
               	shlq	$0x3, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rbx
               	subq	%r11, %rbx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rbx, %rsp
               	leaq	(%r12,%r12,2), %r13
               	xorl	%eax, %eax
               	cmpq	$0x8, %r12
               	jl	<addr>
               	movq	%r12, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %esi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %esi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r11d
               	vmovq	%r11, %xmm1
               	vpbroadcastq	%xmm1, %ymm1
               	vmovq	%r13, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm3
               	leaq	(%rbx,%rcx), %rsi
               	vmovups	%ymm3, (%rsi)
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	cmpq	%r12, %rax
               	jge	<addr>
               	leaq	(%rax,%r13), %rcx
               	movq	%rcx, (%rbx,%rax,8)
               	incq	%rax
               	nopl	(%rax)
               	cmpq	%r12, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	vzeroupper
               	callq	<addr>
               	leaq	(%r13,%r12), %rax
               	movq	(%rbx), %rcx
               	addq	%rcx, %rax
               	movq	%rax, (%rbx)
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	vzeroupper
               	leave
               	retq

<fi>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r12
               	movq	%r12, %rax
               	shlq	$0x3, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rbx
               	subq	%r11, %rbx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rbx, %rsp
               	leaq	(%r12,%r12,2), %r13
               	xorl	%eax, %eax
               	cmpq	%r12, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rbx, %rcx
               	leaq	(%rax,%r13), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	incq	%rdx
               	movss	%xmm0, (%rcx)
               	movl	%edx, 0x4(%rcx)
               	incq	%rax
               	nop
               	cmpq	%r12, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leaq	(%r13,%r12), %rax
               	movss	(%rbx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rax, %xmm1
               	addss	%xmm1, %xmm0
               	movss	%xmm0, (%rbx)
               	addl	%eax, 0x4(%rbx)
               	movq	(%rbx), %rax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	leave
               	retq

<fm>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r12
               	movq	%r12, %rax
               	shlq	$0x4, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rbx
               	subq	%r11, %rbx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rbx, %rsp
               	leaq	(%r12,%r12,2), %r13
               	xorl	%eax, %eax
               	cmpq	%r12, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rbx, %rcx
               	leaq	(%rax,%r13), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	addq	$0x2, %rdx
               	movsd	%xmm0, (%rcx)
               	movq	%rdx, 0x8(%rcx)
               	incq	%rax
               	cmpq	%r12, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leaq	(%r13,%r12), %rax
               	movsd	(%rbx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	%xmm0, (%rbx)
               	movq	0x8(%rbx), %rcx
               	addq	%rcx, %rax
               	movq	%rax, 0x8(%rbx)
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	leave
               	retq

<fc>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r13
               	imulq	$0xc, %r13, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rbx
               	subq	%r11, %rbx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rbx, %rsp
               	leaq	(%r13,%r13,2), %r12
               	xorl	%eax, %eax
               	cmpq	%r13, %rax
               	jge	<addr>
               	imulq	$0xc, %rax, %rdx
               	leaq	(%rax,%r12), %rcx
               	movb	%cl, (%rbx,%rdx)
               	leaq	(%rbx,%rdx), %rsi
               	leaq	0x1(%rcx), %rdi
               	movb	%dil, 0x1(%rsi)
               	addq	$0x2, %rcx
               	movb	%cl, 0x2(%rsi)
               	leaq	(%rax,%r12), %rcx
               	leaq	0x3(%rcx), %rdi
               	movb	%dil, 0x3(%rsi)
               	addq	%rbx, %rdx
               	leaq	0x4(%rcx), %rsi
               	movb	%sil, 0x4(%rdx)
               	imulq	$0xc, %rax, %rsi
               	leaq	(%rbx,%rsi), %rdx
               	leaq	0x5(%rcx), %rdi
               	movb	%dil, 0x5(%rdx)
               	addq	$0x6, %rcx
               	movb	%cl, 0x6(%rdx)
               	leaq	(%rax,%r12), %rcx
               	leaq	0x7(%rcx), %rdi
               	movb	%dil, 0x7(%rdx)
               	leaq	(%rbx,%rsi), %rdx
               	leaq	0x8(%rcx), %rsi
               	movb	%sil, 0x8(%rdx)
               	imulq	$0xc, %rax, %rdx
               	addq	%rbx, %rdx
               	leaq	0x9(%rcx), %rsi
               	movb	%sil, 0x9(%rdx)
               	addq	$0xa, %rcx
               	movb	%cl, 0xa(%rdx)
               	leaq	(%rax,%r12), %rcx
               	addq	$0xb, %rcx
               	movb	%cl, 0xb(%rdx)
               	incq	%rax
               	cmpq	%r13, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leaq	(%r12,%r13), %rax
               	addb	%al, (%rbx)
               	addb	%al, 0x1(%rbx)
               	addb	%al, 0x2(%rbx)
               	addb	%al, 0x3(%rbx)
               	addb	%al, 0x4(%rbx)
               	addb	%al, 0x5(%rbx)
               	addb	%al, 0x6(%rbx)
               	addb	%al, 0x7(%rbx)
               	addb	%al, 0x8(%rbx)
               	addb	%al, 0x9(%rbx)
               	addb	%al, 0xa(%rbx)
               	addb	%al, 0xb(%rbx)
               	movzbq	(%rbx), %rax
               	movzbq	0x1(%rbx), %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movzbq	0x2(%rbx), %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movzbq	0x3(%rbx), %rcx
               	shlq	$0x18, %rcx
               	orq	%rcx, %rax
               	movzbq	0x4(%rbx), %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %rax
               	movzbq	0x5(%rbx), %rcx
               	shlq	$0x28, %rcx
               	orq	%rcx, %rax
               	movzbq	0x6(%rbx), %rcx
               	shlq	$0x30, %rcx
               	orq	%rcx, %rax
               	movzbq	0x7(%rbx), %rcx
               	shlq	$0x38, %rcx
               	orq	%rcx, %rax
               	movzbq	0x8(%rbx), %rcx
               	movzbq	0x9(%rbx), %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movzbq	0xa(%rbx), %rdx
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movzbq	0xb(%rbx), %rdx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	leave
               	retq

<main>:
               	subq	$0x88, %rsp
               	pushq	%r12
               	pushq	%rbx
               	movq	<rip>, %rbx # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, %r10
               	imulq	%rax, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, %r10
               	imulq	%rax, %r10
               	movq	%r10, 0x60(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, %r10
               	imulq	%rax, %r10
               	movq	%r10, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, %r10
               	imulq	%rax, %r10
               	movq	%r10, 0x50(%rsp)
               	imulq	$0x7, %rbx, %r12
               	movq	%rbx, %rdi
               	callq	<addr>
               	fstpt	0x20(%rsp)
               	leaq	0x20(%rsp), %rax
               	leaq	0x10(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	fldt	0x10(%rsp)
               	fstpl	-0x8(%rsp)
               	movsd	-0x8(%rsp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%r12, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movsd	%xmm0, 0x88(%rsp)
               	movss	0x88(%rsp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%r12, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movss	0x8c(%rsp), %xmm0
               	leaq	0x1(%r12), %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rax, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	cmpq	%r12, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, 0x88(%rsp)
               	movss	0x88(%rsp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%r12, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	0x8c(%rsp), %eax
               	leaq	0x1(%r12), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%r12, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leaq	0x2(%r12), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movq	%rax, %rsi
               	shrq	$0x10, %rsi
               	movq	%rax, %rdi
               	shrq	$0x18, %rdi
               	movq	%rax, %r8
               	shrq	$0x20, %r8
               	movq	%rax, %r9
               	shrq	$0x28, %r9
               	movq	%rax, %r10
               	shrq	$0x30, %r10
               	movq	%rax, %r11
               	shrq	$0x38, %r11
               	movq	%r11, 0x48(%rsp)
               	movq	%rdx, %r11
               	shrq	$0x8, %r11
               	movq	%r10, 0x38(%rsp)
               	movq	%rdx, %r10
               	shrq	$0x10, %r10
               	movq	%r10, 0x78(%rsp)
               	movq	%rdx, %r10
               	shrq	$0x18, %r10
               	movq	%r10, 0x70(%rsp)
               	andq	$0xff, %rax
               	andq	$0xff, %rcx
               	andq	$0xff, %rsi
               	andq	$0xff, %rdi
               	andq	$0xff, %r8
               	andq	$0xff, %r9
               	movq	0x38(%rsp), %r10
               	andq	$0xff, %r10
               	andq	$0xff, %rdx
               	andq	$0xff, %r11
               	movq	%r10, 0x38(%rsp)
               	andq	$0xff, 0x78(%rsp)
               	andq	$0xff, 0x70(%rsp)
               	movsbq	%al, %rax
               	movsbq	%r12b, %r10
               	movq	%r10, 0x40(%rsp)
               	cmpl	0x40(%rsp), %eax
               	movq	0x38(%rsp), %r10
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	movsbq	%cl, %rax
               	leaq	0x1(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%sil, %rax
               	leaq	0x2(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%dil, %rax
               	leaq	0x3(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%r8b, %rax
               	leaq	0x4(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%r9b, %rax
               	leaq	0x5(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%r10b, %rax
               	leaq	0x6(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	0x48(%rsp), %rax
               	movsbq	%al, %rax
               	leaq	0x7(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%dl, %rax
               	leaq	0x8(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%r11b, %rax
               	leaq	0x9(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	0x78(%rsp), %rax
               	movsbq	%al, %rax
               	leaq	0xa(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	0x70(%rsp), %rax
               	movsbq	%al, %rax
               	leaq	0xb(%r12), %rcx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	%rbx, %rax
               	movq	%rax, %r10
               	movq	0x68(%rsp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	%rbx, %rax
               	movq	%rax, %r10
               	movq	0x60(%rsp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	%rbx, %rax
               	movq	%rax, %r10
               	movq	0x58(%rsp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	%rbx, %rax
               	movq	%rax, %r10
               	movq	0x50(%rsp), %rax
               	cmpq	%r10, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x88, %rsp
               	retq
