
vla_element_types.x64:	file format elf64-x86-64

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
               	subq	$0x98, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movslq	<rip>, %r12 # <addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movslq	%eax, %r9
               	movl	<rip>, %eax # <addr>
               	decl	%eax
               	movslq	%eax, %rcx
               	movq	%r9, %rax
               	shlq	$0x2, %rax
               	movq	%r12, %rdx
               	imulq	%rax, %rdx
               	movq	%rax, -0x18(%rbp)
               	movq	%rdx, -0x50(%rbp)
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r14
               	subq	%r11, %r14
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r14, %rsp
               	xorl	%ebx, %ebx
               	movabsq	$0x300000002, %r11      # imm = 0x300000002
               	movabsq	$0x500000004, %r13      # imm = 0x500000004
               	movq	%r9, %rdx
               	andq	$-0x8, %rdx
               	movq	%rdx, %r15
               	shlq	$0x2, %r15
               	vpbroadcastq	<rip>, %ymm3
               	cmpl	%r12d, %ebx
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	-0x18(%rbp), %rsi
               	movq	%rbx, %rdi
               	imulq	%rsi, %rdi
               	addq	%r14, %rdi
               	imull	$0xa, %ebx, %r8d
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	imulq	%rbx, %rsi
               	addq	%r14, %rsi
               	xorl	%eax, %eax
               	vmovaps	%ymm3, %ymm0
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r11, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r13, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %r10      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r10, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	imull	$0xa, %ebx, %r10d
               	vmovd	%r10d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	vpaddd	%ymm0, %ymm1, %ymm2
               	leaq	(%rsi,%rax), %r10
               	vmovups	%ymm2, (%r10)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%r15, %rax
               	jne	<addr>
               	movq	%rdx, %rax
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leal	(%r8,%rax), %esi
               	movl	%esi, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%rbx
               	cmpl	%r12d, %ebx
               	jl	<addr>
               	vzeroupper
               	movq	%r9, %rax
               	shlq	$0x2, %rax
               	leaq	(%rax,%rax,2), %rdx
               	movq	%rax, -0x38(%rbp)
               	movq	%rdx, -0x68(%rbp)
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r10
               	subq	%r11, %r10
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r10, %rsp
               	movq	%r10, -0x20(%rbp)
               	xorl	%ebx, %ebx
               	movq	%r9, %rsi
               	andq	$-0x8, %rsi
               	movq	%rsi, %r15
               	shlq	$0x2, %r15
               	xorl	%eax, %eax
               	movq	-0x38(%rbp), %r13
               	movq	%rbx, %rdx
               	imulq	%r13, %rdx
               	movq	-0x20(%rbp), %r10
               	leaq	(%r10,%rdx), %rdi
               	leaq	(%r14,%rdx), %r8
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	imulq	%rbx, %r13
               	leaq	(%r14,%r13), %rdx
               	addq	%r13, %r10
               	leaq	(%r10,%r15), %r11
               	leaq	(%rdx,%r15), %r13
               	cmpq	%rdx, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	cmpq	%r10, %r13
               	setbe	%r13b
               	movzbq	%r13b, %r13
               	orq	%r13, %r11
               	testq	%r11, %r11
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r11
               	vmovups	(%r11), %ymm0
               	vpslld	$0x1, %ymm0, %ymm0
               	leaq	(%r10,%rax), %r11
               	vmovups	%ymm0, (%r11)
               	addq	$0x20, %rax
               	cmpq	%r15, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rsi, %rax
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movl	(%r8,%rax,4), %edx
               	shll	%edx
               	movl	%edx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%rbx
               	cmpl	$0x3, %ebx
               	jl	<addr>
               	movq	%rcx, %rbx
               	shlq	$0x3, %rbx
               	movq	%r9, %rax
               	imulq	%rbx, %rax
               	movq	%r12, %rdx
               	imulq	%rax, %rdx
               	movq	%rax, -0x28(%rbp)
               	movq	%rdx, -0x60(%rbp)
               	movq	%rdx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r10
               	subq	%r11, %r10
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r10, %rsp
               	movq	%r10, -0x30(%rbp)
               	xorl	%r15d, %r15d
               	cmpl	%r12d, %r15d
               	jge	<addr>
               	xorl	%r8d, %r8d
               	movq	%r15, %rax
               	imulq	-0x28(%rbp), %rax
               	movq	-0x30(%rbp), %r10
               	addq	%rax, %r10
               	imull	$0x64, %r15d, %r11d
               	cmpl	%r9d, %r8d
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%r8, %rdx
               	imulq	%rbx, %rdx
               	addq	%r10, %rdx
               	imull	$0xa, %r8d, %esi
               	addl	%r11d, %esi
               	cmpl	%ecx, %eax
               	jge	<addr>
               	leal	(%rsi,%rax), %edi
               	movslq	%edi, %rdi
               	movq	%rdi, (%rdx,%rax,8)
               	incq	%rax
               	cmpl	%ecx, %eax
               	jl	<addr>
               	incq	%r8
               	cmpl	%r9d, %r8d
               	jl	<addr>
               	incq	%r15
               	cmpl	%r12d, %r15d
               	jl	<addr>
               	movq	%r9, %r13
               	shlq	$0x2, %r13
               	movq	%r12, %rax
               	imulq	%r13, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r10
               	subq	%r11, %r10
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r10, %rsp
               	movq	%r10, -0x40(%rbp)
               	movq	%r13, %rax
               	shlq	%rax
               	movq	%rax, -0x70(%rbp)
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r10
               	subq	%r11, %r10
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r10, %rsp
               	movq	%r10, -0x58(%rbp)
               	leaq	(%r13,%r13,2), %rax
               	xorl	%edx, %edx
               	divq	%r13
               	imulq	%r13, %rax
               	movq	%rax, -0x78(%rbp)
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r10
               	subq	%r11, %r10
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r10, %rsp
               	movq	%r10, -0x48(%rbp)
               	xorl	%r15d, %r15d
               	movq	%r9, %rdx
               	andq	$-0x8, %rdx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movq	%rcx, -0x80(%rbp)
               	movq	%rbx, -0x88(%rbp)
               	cmpl	%r12d, %r15d
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%r15, %rsi
               	imulq	%r13, %rsi
               	movq	-0x40(%rbp), %r11
               	leaq	(%r11,%rsi), %rdi
               	leaq	(%r14,%rsi), %r8
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	movq	%rdx, %rsi
               	shlq	$0x2, %rsi
               	movq	%r15, %rcx
               	imulq	%r13, %rcx
               	leaq	(%r14,%rcx), %r10
               	addq	%rcx, %r11
               	leaq	(%r11,%rsi), %rcx
               	leaq	(%r10,%rsi), %rbx
               	cmpq	%r10, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	cmpq	%r11, %rbx
               	setbe	%bl
               	movzbq	%bl, %rbx
               	orq	%rbx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	xorl	%eax, %eax
               	vpsubd	(%r10,%rax), %ymm0, %ymm1
               	leaq	(%r11,%rax), %rcx
               	vmovups	%ymm1, (%rcx)
               	addq	$0x20, %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	movq	%rdx, %rax
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movl	(%r8,%rax,4), %esi
               	negl	%esi
               	movl	%esi, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%r15
               	cmpl	%r12d, %r15d
               	jl	<addr>
               	vzeroupper
               	movq	-0x80(%rbp), %rcx
               	movq	-0x88(%rbp), %rbx
               	xorl	%r15d, %r15d
               	movq	%r9, %rdx
               	andq	$-0x8, %rdx
               	movq	%rcx, -0x80(%rbp)
               	movq	%rbx, -0x88(%rbp)
               	xorl	%eax, %eax
               	movq	%r15, %rsi
               	imulq	%r13, %rsi
               	movq	-0x48(%rbp), %r11
               	leaq	(%r11,%rsi), %rdi
               	leaq	(%r14,%rsi), %r8
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	movq	%rdx, %rsi
               	shlq	$0x2, %rsi
               	movq	%r15, %rcx
               	imulq	%r13, %rcx
               	leaq	(%r14,%rcx), %r10
               	addq	%rcx, %r11
               	leaq	(%r11,%rsi), %rcx
               	leaq	(%r10,%rsi), %rbx
               	cmpq	%r10, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	cmpq	%r11, %rbx
               	setbe	%bl
               	movzbq	%bl, %rbx
               	orq	%rbx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r10,%rax), %rcx
               	vmovups	(%rcx), %ymm0
               	vpaddd	<rip>, %ymm0, %ymm0
               	leaq	(%r11,%rax), %rcx
               	vmovups	%ymm0, (%rcx)
               	addq	$0x20, %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rdx, %rax
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movl	%cs:(%r8,%rax,4), %esi
               	incl	%esi
               	movl	%esi, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%r15
               	cmpl	$0x3, %r15d
               	jl	<addr>
               	movq	-0x80(%rbp), %rcx
               	movq	-0x88(%rbp), %rbx
               	movq	-0x58(%rbp), %rax
               	addq	%r13, %rax
               	leal	-0x1(%r9), %edx
               	movslq	%edx, %rdx
               	movl	$0x4d, (%rax,%rdx,4)
               	movq	%r9, %rdx
               	shlq	$0x2, %rdx
               	leaq	(%r14,%rdx), %rsi
               	movq	%r12, %rax
               	imulq	%r9, %rax
               	shlq	$0x2, %rax
               	movq	%rax, %r10
               	movq	-0x50(%rbp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	%r9, %rax
               	shlq	$0x2, %rax
               	movq	%rax, %r10
               	movq	-0x18(%rbp), %rax
               	cmpq	%r10, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	leal	(%r9,%r9,2), %eax
               	movslq	%eax, %rax
               	shlq	$0x2, %rax
               	movq	%rax, %r10
               	movq	-0x68(%rbp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	%r12, %rax
               	imulq	%r9, %rax
               	imulq	%rcx, %rax
               	shlq	$0x3, %rax
               	movq	%rax, %r10
               	movq	-0x60(%rbp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	%rcx, %rax
               	shlq	$0x3, %rax
               	cmpq	%rax, %rbx
               	je	<addr>
               	movl	$0x3, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	%r9d, %eax
               	shll	%eax
               	movslq	%eax, %rax
               	shlq	$0x2, %rax
               	movq	%rax, %r10
               	movq	-0x70(%rbp), %rax
               	cmpq	%r10, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	leal	(%r9,%r9,2), %eax
               	movslq	%eax, %rax
               	shlq	$0x2, %rax
               	movq	%rax, %r10
               	movq	-0x78(%rbp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	-0x18(%rbp), %rax
               	shlq	%rax
               	addq	%r14, %rax
               	cmpl	$0x17, 0xc(%rax)
               	jne	<addr>
               	movq	-0x38(%rbp), %rax
               	shlq	%rax
               	movq	%rax, %r10
               	movq	-0x20(%rbp), %rax
               	addq	%r10, %rax
               	cmpl	$0x2a, 0x4(%rax)
               	jne	<addr>
               	movq	-0x28(%rbp), %rax
               	shlq	%rax
               	movq	%rax, %r10
               	movq	-0x30(%rbp), %rax
               	addq	%r10, %rax
               	leaq	(%rbx,%rbx,2), %rdi
               	addq	%rdi, %rax
               	cmpq	$0xe7, 0x8(%rax)
               	jne	<addr>
               	leaq	(%rsi,%rdx), %rax
               	cmpl	$0x16, 0x8(%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movq	-0x40(%rbp), %rax
               	addq	%r13, %rax
               	cmpl	$-0xb, 0x4(%rax)
               	jne	<addr>
               	movq	%r13, %rax
               	shlq	%rax
               	movq	%rax, %r10
               	movq	-0x48(%rbp), %rax
               	addq	%r10, %rax
               	cmpl	$0x18, 0xc(%rax)
               	je	<addr>
               	movl	$0x7, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movq	%r14, %rax
               	addq	-0x18(%rbp), %rax
               	addq	$0x8, %rax
               	subq	%r14, %rax
               	sarq	$0x2, %rax
               	leal	0x2(%r9), %edx
               	movslq	%edx, %rdx
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movq	-0x30(%rbp), %rdx
               	movq	%rdx, %rax
               	addq	-0x28(%rbp), %rax
               	subq	%rdx, %rax
               	sarq	$0x3, %rax
               	movl	%r9d, %edx
               	imull	%ecx, %edx
               	movslq	%edx, %rdx
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movq	%r9, %r15
               	shlq	$0x2, %r15
               	movq	%r9, %rdi
               	andq	$-0x8, %rdi
               	movq	%rdi, %r8
               	shlq	$0x2, %r8
               	vpxor	%xmm1, %xmm1, %xmm1
               	xorl	%esi, %esi
               	movq	%rsi, %rax
               	cmpl	%r12d, %esi
               	jge	<addr>
               	xorl	%edx, %edx
               	movq	%rsi, %r10
               	imulq	%r15, %r10
               	leaq	(%r14,%r10), %rbx
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	movq	%rsi, %rdx
               	imulq	%r15, %rdx
               	leaq	(%r14,%rdx), %r10
               	xorl	%edx, %edx
               	vmovaps	%ymm1, %ymm0
               	vpaddd	(%r10,%rdx), %ymm0, %ymm0
               	addq	$0x20, %rdx
               	cmpq	%r8, %rdx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm2, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vmovd	%xmm0, %edx
               	movslq	%edx, %rdx
               	addl	%edx, %eax
               	movq	%rdi, %rdx
               	cmpl	%r9d, %edx
               	jge	<addr>
               	addl	(%rbx,%rdx,4), %eax
               	incq	%rdx
               	cmpl	%r9d, %edx
               	jl	<addr>
               	incq	%rsi
               	cmpl	%r12d, %esi
               	jl	<addr>
               	vzeroupper
               	cmpl	$0x8a, %eax
               	jne	<addr>
               	movq	%r9, %r15
               	shlq	$0x2, %r15
               	movq	%r9, %rdi
               	andq	$-0x8, %rdi
               	movq	%rdi, %r8
               	shlq	$0x2, %r8
               	vpxor	%xmm1, %xmm1, %xmm1
               	xorl	%esi, %esi
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	movq	%rsi, %rbx
               	imulq	%r15, %rbx
               	movq	-0x20(%rbp), %r10
               	leaq	(%r10,%rbx), %r11
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	movq	%rsi, %rdx
               	imulq	%r15, %rdx
               	addq	%rdx, %r10
               	xorl	%edx, %edx
               	vmovaps	%ymm1, %ymm0
               	vpaddd	(%r10,%rdx), %ymm0, %ymm0
               	addq	$0x20, %rdx
               	cmpq	%r8, %rdx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm2, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm2, %xmm0, %xmm0
               	vmovd	%xmm0, %edx
               	movslq	%edx, %rdx
               	addl	%edx, %eax
               	movq	%rdi, %rdx
               	cmpl	%r9d, %edx
               	jge	<addr>
               	addl	(%r11,%rdx,4), %eax
               	incq	%rdx
               	cmpl	%r9d, %edx
               	jl	<addr>
               	incq	%rsi
               	cmpl	$0x3, %esi
               	jl	<addr>
               	vzeroupper
               	cmpl	$0x114, %eax            # imm = 0x114
               	je	<addr>
               	movl	$0x9, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movq	%r9, %rax
               	shlq	$0x2, %rax
               	movq	%r12, %rdx
               	imulq	%rax, %rdx
               	cmpq	-0x50(%rbp), %rdx
               	jne	<addr>
               	shlq	%rax
               	addq	%r14, %rax
               	cmpl	$0x17, 0xc(%rax)
               	jne	<addr>
               	movq	%rcx, %rax
               	shlq	$0x3, %rax
               	imulq	%r9, %rax
               	imulq	%r12, %rax
               	cmpq	-0x60(%rbp), %rax
               	je	<addr>
               	movl	$0xb, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	xorl	%eax, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0xa, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x5, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x2, %eax
               	leaq	-0xc0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
