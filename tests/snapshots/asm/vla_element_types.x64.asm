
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
               	subq	$0xa8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movslq	<rip>, %rax # <addr>
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movslq	%ecx, %r9
               	movl	<rip>, %ecx # <addr>
               	decl	%ecx
               	movslq	%ecx, %rcx
               	movq	%r9, %r13
               	shlq	$0x2, %r13
               	movq	%rax, %rdx
               	imulq	%r13, %rdx
               	movq	%rax, -0x18(%rbp)
               	movq	%rdx, -0x50(%rbp)
               	movq	%rdx, %r11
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
               	xorl	%ebx, %ebx
               	movabsq	$0x300000002, %r12      # imm = 0x300000002
               	movabsq	$0x500000004, %r11      # imm = 0x500000004
               	movq	%r9, %rdx
               	andq	$-0x8, %rdx
               	movq	%rdx, %r14
               	shlq	$0x2, %r14
               	movabsq	$0x100000000, %r8       # imm = 0x100000000
               	vmovq	%r8, %xmm4
               	vpbroadcastq	%xmm4, %ymm4
               	movl	$0x8, %r8d
               	vmovd	%r8d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	cmpl	-0x18(%rbp), %ebx
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rbx, %rsi
               	imulq	%r13, %rsi
               	leaq	(%r15,%rsi), %rdi
               	imull	$0xa, %ebx, %r8d
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	movq	%rbx, %rax
               	imulq	%r13, %rax
               	leaq	(%r15,%rax), %rsi
               	xorl	%eax, %eax
               	movq	%r11, -0x98(%rbp)
               	vmovaps	%ymm4, %ymm0
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r12, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movq	-0x98(%rbp), %r11
               	movq	%r9, -0x98(%rbp)
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r11, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %r10      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r10, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	imull	$0xa, %ebx, %r10d
               	vmovd	%r10d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	movq	-0x98(%rbp), %r9
               	vpaddd	%ymm0, %ymm2, %ymm3
               	leaq	(%rsi,%rax), %r10
               	vmovups	%ymm3, (%r10)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	nopl	(%rax)
               	cmpq	%r14, %rax
               	jne	<addr>
               	movq	%rdx, %rax
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leal	(%r8,%rax), %esi
               	movl	%esi, (%rdi,%rax,4)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%rbx
               	cmpl	-0x18(%rbp), %ebx
               	jl	<addr>
               	vzeroupper
               	movq	%r9, %rax
               	shlq	$0x2, %rax
               	leaq	(%rax,%rax,2), %rdx
               	movq	%rax, -0x40(%rbp)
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
               	movq	%r10, -0x28(%rbp)
               	xorl	%ebx, %ebx
               	movq	%r9, %rsi
               	andq	$-0x8, %rsi
               	movq	%rsi, %r14
               	shlq	$0x2, %r14
               	xorl	%eax, %eax
               	movq	-0x40(%rbp), %r12
               	movq	%rbx, %rdx
               	imulq	%r12, %rdx
               	movq	-0x28(%rbp), %r10
               	leaq	(%r10,%rdx), %rdi
               	movq	%rbx, %rdx
               	imulq	%r13, %rdx
               	leaq	(%r15,%rdx), %r8
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	movq	%rbx, %rdx
               	imulq	%r13, %rdx
               	addq	%r15, %rdx
               	imulq	%rbx, %r12
               	addq	%r10, %r12
               	leaq	(%r12,%r14), %r10
               	leaq	(%rdx,%r14), %r11
               	cmpq	%rdx, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%r12, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r10
               	vmovups	(%r10), %ymm0
               	vpslld	$0x1, %ymm0, %ymm0
               	leaq	(%r12,%rax), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rax
               	vzeroupper
               	cmpq	%r14, %rax
               	jne	<addr>
               	movq	%rsi, %rax
               	nop
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movl	(%r8,%rax,4), %edx
               	shll	%edx
               	movl	%edx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0x3, %ebx
               	jl	<addr>
               	movq	%rcx, %rbx
               	shlq	$0x3, %rbx
               	movq	%r9, %rax
               	imulq	%rbx, %rax
               	movq	-0x18(%rbp), %rdx
               	imulq	%rax, %rdx
               	movq	%rax, -0x30(%rbp)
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
               	movq	%r10, -0x38(%rbp)
               	xorl	%r14d, %r14d
               	cmpl	-0x18(%rbp), %r14d
               	jge	<addr>
               	xorl	%r8d, %r8d
               	movq	%r14, %rax
               	imulq	-0x30(%rbp), %rax
               	movq	-0x38(%rbp), %r10
               	addq	%rax, %r10
               	imull	$0x64, %r14d, %r11d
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
               	nopl	(%rax,%rax)
               	cmpl	%r9d, %r8d
               	jl	<addr>
               	incq	%r14
               	cmpl	-0x18(%rbp), %r14d
               	jl	<addr>
               	movq	%r9, %r12
               	shlq	$0x2, %r12
               	movq	-0x18(%rbp), %rax
               	imulq	%r12, %rax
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
               	movq	%r12, %rax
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
               	leaq	(%r12,%r12,2), %rax
               	xorl	%edx, %edx
               	divq	%r12
               	imulq	%r12, %rax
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
               	movq	%r10, -0x20(%rbp)
               	xorl	%r14d, %r14d
               	movq	%r9, %rdx
               	andq	$-0x8, %rdx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movq	%rcx, -0x80(%rbp)
               	movq	%rbx, -0x88(%rbp)
               	cmpl	-0x18(%rbp), %r14d
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%r14, %rsi
               	imulq	%r12, %rsi
               	movq	-0x48(%rbp), %r10
               	leaq	(%r10,%rsi), %rdi
               	movq	%r14, %rsi
               	imulq	%r13, %rsi
               	leaq	(%r15,%rsi), %r8
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	movq	%rdx, %rsi
               	shlq	$0x2, %rsi
               	movq	%r14, %r11
               	imulq	%r13, %r11
               	leaq	(%r15,%r11), %rcx
               	movq	%r14, %r11
               	imulq	%r12, %r11
               	addq	%r11, %r10
               	leaq	(%r10,%rsi), %r11
               	leaq	(%rcx,%rsi), %rbx
               	cmpq	%rcx, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	cmpq	%r10, %rbx
               	setbe	%bl
               	movzbq	%bl, %rbx
               	orq	%rbx, %r11
               	nopw	(%rax,%rax)
               	testq	%r11, %r11
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rcx,%rax), %r11
               	vmovups	(%r11), %ymm1
               	vpsubd	%ymm1, %ymm0, %ymm1
               	leaq	(%r10,%rax), %r11
               	vmovups	%ymm1, (%r11)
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
               	nopw	(%rax,%rax)
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%r14
               	cmpl	-0x18(%rbp), %r14d
               	jl	<addr>
               	vzeroupper
               	movq	-0x80(%rbp), %rcx
               	movq	-0x88(%rbp), %rbx
               	xorl	%r14d, %r14d
               	movq	%r9, %rdx
               	andq	$-0x8, %rdx
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	movq	%rcx, -0x80(%rbp)
               	movq	%rbx, -0x88(%rbp)
               	xorl	%eax, %eax
               	movq	%r14, %rsi
               	imulq	%r12, %rsi
               	movq	-0x20(%rbp), %rdi
               	addq	%rsi, %rdi
               	movq	%r14, %rsi
               	imulq	%r13, %rsi
               	leaq	(%r15,%rsi), %r8
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	movq	%rdx, %rsi
               	shlq	$0x2, %rsi
               	movq	%r14, %r10
               	imulq	%r13, %r10
               	leaq	(%r15,%r10), %rcx
               	movq	%r14, %r10
               	imulq	%r12, %r10
               	movq	%r10, %r11
               	movq	-0x20(%rbp), %r10
               	addq	%r11, %r10
               	leaq	(%r10,%rsi), %r11
               	leaq	(%rcx,%rsi), %rbx
               	cmpq	%rcx, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	cmpq	%r10, %rbx
               	setbe	%bl
               	movzbq	%bl, %rbx
               	orq	%rbx, %r11
               	testq	%r11, %r11
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rcx,%rax), %r11
               	vmovups	(%r11), %ymm1
               	vpaddd	%ymm0, %ymm1, %ymm1
               	leaq	(%r10,%rax), %r11
               	vmovups	%ymm1, (%r11)
               	addq	$0x20, %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	movq	%rdx, %rax
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movl	(%r8,%rax,4), %esi
               	incl	%esi
               	movl	%esi, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%r14
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	vzeroupper
               	movq	-0x80(%rbp), %rcx
               	movq	-0x88(%rbp), %rbx
               	movq	-0x58(%rbp), %rax
               	addq	%r12, %rax
               	leal	-0x1(%r9), %edx
               	movslq	%edx, %rdx
               	movl	$0x4d, (%rax,%rdx,4)
               	movq	%r9, %rdx
               	shlq	$0x2, %rdx
               	leaq	(%r15,%rdx), %rsi
               	movq	-0x18(%rbp), %rax
               	imulq	%r9, %rax
               	shlq	$0x2, %rax
               	movq	%rax, %r10
               	movq	-0x50(%rbp), %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	movq	%r9, %rax
               	shlq	$0x2, %rax
               	cmpq	%rax, %r13
               	je	<addr>
               	movl	$0x1, %eax
               	leaq	-0xd0(%rbp), %rsp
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
               	movq	-0x18(%rbp), %rax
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
               	leaq	-0xd0(%rbp), %rsp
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
               	leaq	-0xd0(%rbp), %rsp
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
               	movq	%r13, %rax
               	shlq	%rax
               	addq	%r15, %rax
               	cmpl	$0x17, 0xc(%rax)
               	jne	<addr>
               	movq	-0x40(%rbp), %rax
               	shlq	%rax
               	movq	%rax, %r10
               	movq	-0x28(%rbp), %rax
               	addq	%r10, %rax
               	cmpl	$0x2a, 0x4(%rax)
               	jne	<addr>
               	movq	-0x30(%rbp), %rax
               	shlq	%rax
               	movq	%rax, %r10
               	movq	-0x38(%rbp), %rax
               	addq	%r10, %rax
               	leaq	(%rbx,%rbx,2), %rdi
               	addq	%rdi, %rax
               	cmpq	$0xe7, 0x8(%rax)
               	jne	<addr>
               	leaq	(%rsi,%rdx), %rax
               	cmpl	$0x16, 0x8(%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	leaq	-0xd0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movq	-0x48(%rbp), %rax
               	addq	%r12, %rax
               	cmpl	$-0xb, 0x4(%rax)
               	jne	<addr>
               	movq	%r12, %rax
               	shlq	%rax
               	movq	%rax, %r10
               	movq	-0x20(%rbp), %rax
               	addq	%r10, %rax
               	cmpl	$0x18, 0xc(%rax)
               	je	<addr>
               	movl	$0x7, %eax
               	leaq	-0xd0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	leaq	(%r15,%r13), %rax
               	addq	$0x8, %rax
               	subq	%r15, %rax
               	sarq	$0x2, %rax
               	leal	0x2(%r9), %edx
               	movslq	%edx, %rdx
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movq	-0x38(%rbp), %rdx
               	movq	%rdx, %rax
               	addq	-0x30(%rbp), %rax
               	subq	%rdx, %rax
               	sarq	$0x3, %rax
               	movl	%r9d, %edx
               	imull	%ecx, %edx
               	movslq	%edx, %rdx
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	leaq	-0xd0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movq	%r9, %r10
               	shlq	$0x2, %r10
               	xorl	%esi, %esi
               	movq	%rsi, %rdx
               	cmpl	-0x18(%rbp), %esi
               	jge	<addr>
               	movq	%rsi, %rax
               	imulq	%r10, %rax
               	leaq	(%r15,%rax), %rdi
               	xorl	%eax, %eax
               	nopl	(%rax)
               	cmpl	%r9d, %eax
               	jge	<addr>
               	addl	(%rdi,%rax,4), %edx
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%rsi
               	cmpl	-0x18(%rbp), %esi
               	jl	<addr>
               	cmpl	$0x8a, %edx
               	jne	<addr>
               	movq	%r9, %r10
               	shlq	$0x2, %r10
               	xorl	%esi, %esi
               	movq	%rsi, %rdx
               	movq	%rsi, %rax
               	imulq	%r10, %rax
               	movq	-0x28(%rbp), %rdi
               	addq	%rax, %rdi
               	xorl	%eax, %eax
               	nopl	(%rax)
               	cmpl	%r9d, %eax
               	jge	<addr>
               	addl	(%rdi,%rax,4), %edx
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%rsi
               	cmpl	$0x3, %esi
               	jl	<addr>
               	cmpl	$0x114, %edx            # imm = 0x114
               	je	<addr>
               	movl	$0x9, %eax
               	leaq	-0xd0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movq	%r9, %rax
               	shlq	$0x2, %rax
               	movq	-0x18(%rbp), %rdx
               	movq	%rdx, %rsi
               	imulq	%rax, %rsi
               	cmpq	-0x50(%rbp), %rsi
               	jne	<addr>
               	shlq	%rax
               	addq	%r15, %rax
               	cmpl	$0x17, 0xc(%rax)
               	jne	<addr>
               	movq	%rcx, %rax
               	shlq	$0x3, %rax
               	imulq	%r9, %rax
               	imulq	%rax, %rdx
               	cmpq	-0x60(%rbp), %rdx
               	je	<addr>
               	movl	$0xb, %eax
               	leaq	-0xd0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	xorl	%eax, %eax
               	leaq	-0xd0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0xa, %eax
               	leaq	-0xd0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x5, %eax
               	leaq	-0xd0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x2, %eax
               	leaq	-0xd0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
