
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
               	subq	$0x38, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r13
               	movq	%r13, %rax
               	shlq	$0x4, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r15
               	subq	%r11, %r15
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r15, %rsp
               	leaq	(%r13,%r13,2), %r12
               	xorl	%ebx, %ebx
               	cmpq	%r13, %rbx
               	jge	<addr>
               	movq	%rbx, %rax
               	shlq	$0x4, %rax
               	leaq	(%r15,%rax), %r14
               	leaq	(%rbx,%r12), %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0x30(%rbp)
               	movq	-0x30(%rbp), %rax
               	movq	%rax, (%r14)
               	movq	-0x28(%rbp), %rax
               	movq	%rax, 0x8(%r14)
               	incq	%rbx
               	cmpq	%r13, %rbx
               	jl	<addr>
               	movq	%r15, %rdi
               	callq	<addr>
               	leaq	(%r12,%r13), %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0x20(%rbp)
               	leaq	-0x20(%rbp), %r9
               	subq	$0x20, %rsp
               	movq	%r15, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x30(%rbp)
               	movq	-0x30(%rbp), %rax
               	movq	%rax, (%r15)
               	movq	-0x28(%rbp), %rax
               	movq	%rax, 0x8(%r15)
               	movq	%r15, %rcx
               	fldt	(%rcx)
               	leaq	-0x60(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<ff>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movq	%rdi, %r14
               	movq	%r14, %rax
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
               	leaq	(%r14,%r14,2), %r15
               	xorl	%eax, %eax
               	cmpq	%r14, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rbx, %rcx
               	leaq	(%rax,%r15), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	incq	%rdx
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rdx, %xmm1
               	movss	%xmm0, (%rcx)
               	movss	%xmm1, 0x4(%rcx)
               	incq	%rax
               	cmpq	%r14, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leaq	(%r15,%r14), %rax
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
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<fu>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movq	%rdi, %r14
               	movq	%r14, %rax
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
               	leaq	(%r14,%r14,2), %r15
               	xorl	%eax, %eax
               	cmpq	$0x8, %r14
               	jl	<addr>
               	movq	%r14, %rax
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
               	vmovq	%r15, %xmm2
               	vpbroadcastq	%xmm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm3
               	leaq	(%rbx,%rcx), %rsi
               	vmovups	%ymm3, (%rsi)
               	vpaddq	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpq	%r14, %rax
               	jge	<addr>
               	leaq	(%rax,%r15), %rcx
               	movq	%rcx, (%rbx,%rax,8)
               	incq	%rax
               	cmpq	%r14, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leaq	(%r15,%r14), %rax
               	addq	(%rbx), %rax
               	movq	%rax, (%rbx)
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<fi>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movq	%rdi, %r14
               	movq	%r14, %rax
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
               	leaq	(%r14,%r14,2), %r15
               	xorl	%eax, %eax
               	cmpq	%r14, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rbx, %rcx
               	leaq	(%rax,%r15), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	incl	%edx
               	movss	%xmm0, (%rcx)
               	movl	%edx, 0x4(%rcx)
               	incq	%rax
               	nop
               	cmpq	%r14, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leaq	(%r15,%r14), %rax
               	movss	(%rbx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rax, %xmm1
               	addss	%xmm1, %xmm0
               	movss	%xmm0, (%rbx)
               	addl	%eax, 0x4(%rbx)
               	movq	(%rbx), %rax
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<fm>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movq	%rdi, %r14
               	movq	%r14, %rax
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
               	leaq	(%r14,%r14,2), %r15
               	xorl	%eax, %eax
               	cmpq	%r14, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rbx, %rcx
               	leaq	(%rax,%r15), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	addq	$0x2, %rdx
               	movsd	%xmm0, (%rcx)
               	movq	%rdx, 0x8(%rcx)
               	incq	%rax
               	cmpq	%r14, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leaq	(%r15,%r14), %rax
               	movsd	(%rbx), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	%xmm0, (%rbx)
               	addq	0x8(%rbx), %rax
               	movq	%rax, 0x8(%rbx)
               	leaq	-0x30(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<fc>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movq	%rdi, %r15
               	imulq	$0xc, %r15, %rax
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
               	leal	(%r15,%r15,2), %r14d
               	xorl	%eax, %eax
               	cmpq	%r15, %rax
               	jge	<addr>
               	imulq	$0xc, %rax, %rdx
               	leal	(%rax,%r14), %ecx
               	movb	%cl, (%rbx,%rdx)
               	leaq	(%rbx,%rdx), %rsi
               	leal	0x1(%rcx), %edi
               	movb	%dil, 0x1(%rsi)
               	addl	$0x2, %ecx
               	movb	%cl, 0x2(%rsi)
               	leal	(%rax,%r14), %ecx
               	leal	0x3(%rcx), %edi
               	movb	%dil, 0x3(%rsi)
               	addq	%rbx, %rdx
               	leal	0x4(%rcx), %esi
               	movb	%sil, 0x4(%rdx)
               	imulq	$0xc, %rax, %rsi
               	leaq	(%rbx,%rsi), %rdx
               	leal	0x5(%rcx), %edi
               	movb	%dil, 0x5(%rdx)
               	addl	$0x6, %ecx
               	movb	%cl, 0x6(%rdx)
               	leal	(%rax,%r14), %ecx
               	leal	0x7(%rcx), %edi
               	movb	%dil, 0x7(%rdx)
               	leaq	(%rbx,%rsi), %rdx
               	leal	0x8(%rcx), %esi
               	movb	%sil, 0x8(%rdx)
               	imulq	$0xc, %rax, %rdx
               	addq	%rbx, %rdx
               	leal	0x9(%rcx), %esi
               	movb	%sil, 0x9(%rdx)
               	addl	$0xa, %ecx
               	movb	%cl, 0xa(%rdx)
               	leal	(%rax,%r14), %ecx
               	addl	$0xb, %ecx
               	movb	%cl, 0xb(%rdx)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpq	%r15, %rax
               	jl	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	leal	(%r14,%r15), %eax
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
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	subq	$0x88, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x20, %rsp
               	movq	<rip>, %rbx # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, %r10
               	imulq	%rax, %r10
               	movq	%r10, 0x88(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, %r10
               	imulq	%rax, %r10
               	movq	%r10, 0x80(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, %r10
               	imulq	%rax, %r10
               	movq	%r10, 0x78(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, %r10
               	imulq	%rax, %r10
               	movq	%r10, 0x70(%rsp)
               	imulq	$0x7, %rbx, %rbp
               	movq	%rbx, %rdi
               	callq	<addr>
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %rax
               	leaq	0x30(%rsp), %rcx
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movq	%rbp, %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	0x40(%rsp)
               	leaq	0x40(%rsp), %r9
               	leaq	0x30(%rsp), %rax
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x88, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movsd	%xmm0, 0xa8(%rsp)
               	movss	0xa8(%rsp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rbp, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movss	0xac(%rsp), %xmm0
               	leaq	0x1(%rbp), %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rax, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x88, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	cmpq	%rbp, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x88, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, 0xa8(%rsp)
               	movss	0xa8(%rsp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rbp, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	0xac(%rsp), %eax
               	leal	0x1(%rbp), %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x88, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rbp, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leaq	0x2(%rbp), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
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
               	movq	%r11, 0x68(%rsp)
               	movq	%rdx, %r11
               	shrq	$0x8, %r11
               	movq	%r10, 0x58(%rsp)
               	movq	%rdx, %r10
               	shrq	$0x10, %r10
               	movq	%r10, 0x98(%rsp)
               	movq	%rdx, %r10
               	shrq	$0x18, %r10
               	movq	%r10, 0x90(%rsp)
               	andl	$0xff, %eax
               	andl	$0xff, %ecx
               	andl	$0xff, %esi
               	andl	$0xff, %edi
               	andl	$0xff, %r8d
               	andl	$0xff, %r9d
               	movq	0x58(%rsp), %r10
               	andl	$0xff, %r10d
               	andl	$0xff, %edx
               	andl	$0xff, %r11d
               	movq	%r10, 0x58(%rsp)
               	andl	$0xff, 0x98(%rsp)
               	andl	$0xff, 0x90(%rsp)
               	movsbq	%al, %rax
               	movsbq	%bpl, %r10
               	movq	%r10, 0x60(%rsp)
               	cmpl	0x60(%rsp), %eax
               	movq	0x58(%rsp), %r10
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x88, %rsp
               	retq
               	movsbq	%cl, %rax
               	leal	0x1(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%sil, %rax
               	leal	0x2(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%dil, %rax
               	leal	0x3(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%r8b, %rax
               	leal	0x4(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%r9b, %rax
               	leal	0x5(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%r10b, %rax
               	leal	0x6(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	0x68(%rsp), %rax
               	movsbq	%al, %rax
               	leal	0x7(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%dl, %rax
               	leal	0x8(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	%r11b, %rax
               	leal	0x9(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	0x98(%rsp), %rax
               	movsbq	%al, %rax
               	leal	0xa(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	0x90(%rsp), %rax
               	movsbq	%al, %rax
               	leal	0xb(%rbp), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	%rbx, %rax
               	movq	%rax, %r10
               	movq	0x88(%rsp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	%rbx, %rax
               	movq	%rax, %r10
               	movq	0x80(%rsp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	%rbx, %rax
               	movq	%rax, %r10
               	movq	0x78(%rsp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	imulq	%rbx, %rax
               	movq	%rax, %r10
               	movq	0x70(%rsp), %rax
               	cmpq	%r10, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x88, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x88, %rsp
               	retq
