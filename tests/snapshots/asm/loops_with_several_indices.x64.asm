
loops_with_several_indices.x64:	file format elf64-x86-64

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

<both_step>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x40, %edx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x40, %rcx
               	leaq	(%rdi,%rcx), %r8
               	leaq	(%rsi,%rcx), %r9
               	cmpq	%rsi, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	orq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	leaq	(%rsi,%rax), %rcx
               	leaq	(%rdi,%rax), %r8
               	cmpl	%edx, %eax
               	jge	<addr>
               	movzbq	(%rcx), %rcx
               	movb	%cl, (%r8)
               	incq	%rax
               	leaq	(%rsi,%rax), %rcx
               	leaq	(%rdi,%rax), %r8
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<down>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	leaq	-0x8(%rdx), %rcx
               	cmpq	$0x7ffffff7, %rcx       # imm = 0x7FFFFFF7
               	ja	<addr>
               	movq	%rdx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	xorl	%ecx, %ecx
               	leaq	(%rdi,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rsi,%rcx), %r9
               	vaddpd	(%r9), %ymm0, %ymm0
               	vaddpd	0x20(%r9), %ymm1, %ymm1
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rcx
               	cmpq	%r10, %rcx
               	jne	<addr>
               	vzeroupper
               	andl	$0x7, %edx
               	jmp	<addr>
               	vmovsd	(%r8), %xmm0
               	vaddsd	(%rcx), %xmm0, %xmm0
               	vmovsd	%xmm0, (%r8)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	leaq	(%rdi,%rcx), %r8
               	addq	%rsi, %rcx
               	subl	$0x1, %edx
               	jge	<addr>
               	retq

<beside_index>:
               	pushq	%rbx
               	movslq	%edx, %rdx
               	movslq	%ecx, %rcx
               	movq	%rdx, %rax
               	shlq	$0x3, %rax
               	subq	%rax, %rsi
               	cmpl	%ecx, %edx
               	setl	%r8b
               	movzbq	%r8b, %r8
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	cmpq	$0x8, %rax
               	setae	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	andq	$-0x8, %rax
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	movq	%rdx, %r8
               	shlq	$0x3, %r8
               	leaq	(%rdi,%r8), %r11
               	leaq	(%rsi,%r8), %rbx
               	addq	%rax, %rdx
               	xorl	%eax, %eax
               	leaq	(%r11,%rax), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rbx,%rax), %r9
               	vaddpd	(%r9), %ymm0, %ymm0
               	vaddpd	0x20(%r9), %ymm1, %ymm1
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rdx, %rax
               	shlq	$0x3, %rax
               	addq	%rsi, %rax
               	cmpl	%ecx, %edx
               	jge	<addr>
               	vmovq	(%rdi,%rdx,8), %xmm0
               	vaddsd	(%rax), %xmm0, %xmm0
               	vmovsd	%xmm0, (%rdi,%rdx,8)
               	incq	%rdx
               	movq	%rdx, %rax
               	shlq	$0x3, %rax
               	addq	%rsi, %rax
               	cmpl	%ecx, %edx
               	jl	<addr>
               	popq	%rbx
               	retq

<second_index>:
               	movslq	%ecx, %rcx
               	xorl	%eax, %eax
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r10
               	shlq	$0x2, %r10
               	leaq	-0x10(%rdi), %r11
               	xorl	%edx, %edx
               	leaq	(%r11,%rdx), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rsi,%rdx), %r9
               	vaddps	(%r9), %ymm0, %ymm0
               	vaddps	0x20(%r9), %ymm1, %ymm1
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rdx
               	cmpq	%r10, %rdx
               	jne	<addr>
               	vzeroupper
               	cmpl	%ecx, %eax
               	jge	<addr>
               	vmovss	-0x10(%rdi,%rax,4), %xmm0
               	vaddss	(%rsi,%rax,4), %xmm0, %xmm0
               	vmovss	%xmm0, -0x10(%rdi,%rax,4)
               	incq	%rax
               	cmpl	%ecx, %eax
               	jl	<addr>
               	retq

<wrapping_index>:
               	pushq	%rbx
               	xorl	%eax, %eax
               	movl	%ecx, %edx
               	cmpl	$0x10, %edx
               	setae	%r9b
               	movzbq	%r9b, %r9
               	movl	$0x80000004, %r8d       # imm = 0x80000004
               	cmpl	%edx, %r8d
               	cmovbq	%r8, %rdx
               	cmpl	$0x10, %edx
               	setae	%r8b
               	movzbq	%r8b, %r8
               	andq	%r8, %r9
               	testq	%r9, %r9
               	je	<addr>
               	andq	$-0x8, %rdx
               	movq	%rdx, %r9
               	shlq	$0x2, %r9
               	leaq	-0x10(%rdi), %rbx
               	leaq	(%rbx,%r9), %r8
               	leaq	(%rsi,%r9), %r10
               	cmpq	%rsi, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rbx, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rbx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	vpaddd	(%rsi,%rax), %ymm0, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rdx, %rax
               	leal	-0x4(%rax), %edx
               	cmpl	%ecx, %eax
               	jae	<addr>
               	movslq	%edx, %rdx
               	movl	(%rdi,%rdx,4), %r8d
               	addl	(%rsi,%rax,4), %r8d
               	movl	%r8d, (%rdi,%rdx,4)
               	incq	%rax
               	leal	-0x4(%rax), %edx
               	cmpl	%ecx, %eax
               	jb	<addr>
               	popq	%rbx
               	retq

<sum>:
               	xorl	%eax, %eax
               	xorps	%xmm0, %xmm0
               	cmpq	%rsi, %rax
               	jge	<addr>
               	addq	$0x8, %rdi
               	vaddsd	-0x8(%rdi), %xmm0, %xmm0
               	incq	%rax
               	cmpq	%rsi, %rax
               	jl	<addr>
               	retq

<dot>:
               	pushq	%rbx
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	leaq	-0x10(%rdx), %r8
               	cmpq	$0x7fffffef, %r8        # imm = 0x7FFFFFEF
               	ja	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r8
               	shlq	$0x2, %r8
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdi,%rax), %r9
               	vmovups	(%r9), %ymm1
               	leaq	(%rsi,%rax), %r9
               	vmovups	(%r9), %ymm2
               	vpmulld	%ymm2, %ymm1, %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	andl	$0x7, %edx
               	jmp	<addr>
               	movl	(%r9), %r8d
               	imull	(%rbx), %r8d
               	addl	%r8d, %eax
               	incq	%rcx
               	movq	%rcx, %r8
               	shlq	$0x2, %r8
               	leaq	(%rdi,%r8), %r9
               	leaq	(%rsi,%r8), %rbx
               	subl	$0x1, %edx
               	jae	<addr>
               	popq	%rbx
               	retq

<every_other>:
               	xorl	%eax, %eax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movl	(%rdi), %ecx
               	addl	(%rsi,%rax,4), %ecx
               	movl	%ecx, (%rdi)
               	incq	%rax
               	addq	$0x8, %rdi
               	cmpl	%edx, %eax
               	jl	<addr>
               	movq	%rdi, %rax
               	retq

<end_of>:
               	movslq	%edx, %rdx
               	xorl	%ecx, %ecx
               	cmpl	$0x20, %edx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x20, %rcx
               	movq	%rcx, %r9
               	shlq	%r9
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	shlq	%rax
               	leaq	(%rsi,%rax), %r8
               	addq	%rdi, %rax
               	cmpl	%edx, %ecx
               	jge	<addr>
               	movswq	(%r8), %r8
               	movw	%r8w, (%rax)
               	incq	%rcx
               	movq	%rcx, %rax
               	shlq	%rax
               	leaq	(%rsi,%rax), %r8
               	addq	%rdi, %rax
               	cmpl	%edx, %ecx
               	jl	<addr>
               	retq

<shifted>:
               	leaq	0x4(%rdi), %rcx
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	addq	$0x4, %rcx
               	addq	$0x4, %rdi
               	movl	-0x4(%rdi), %edx
               	incl	%edx
               	movl	%edx, -0x4(%rcx)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	retq

<main>:
               	subq	$0xd28, %rsp            # imm = 0xD28
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	leaq	0x758(%rsp), %rax
               	leaq	0x8(%rax), %rbp
               	leaq	0x278(%rsp), %rax
               	leaq	0x8(%rax), %r14
               	leaq	0x2d0(%rsp), %rax
               	leaq	0x40(%rax), %r15
               	leaq	0x38(%rsp), %rax
               	leaq	0x40(%rax), %r13
               	leaq	0x2d0(%rsp), %rax
               	leaq	0x40(%rax), %r12
               	movl	$0xffffffff, 0xd30(%rsp) # imm = 0xFFFFFFFF
               	jmp	<addr>
               	movl	0xd30(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd30(%rsp)
               	movl	0xd30(%rsp), %eax
               	cmpl	$0x43, %eax
               	jg	<addr>
               	xorl	%eax, %eax
               	leal	(%rax,%rax,2), %ecx
               	incl	%ecx
               	andl	$0xff, %ecx
               	movb	%cl, 0xc88(%rsp,%rax)
               	movb	%cl, 0x758(%rsp,%rax)
               	incq	%rax
               	cmpl	$0xa6, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x28f5c29, %rcx, %rdx  # imm = 0x28F5C29
               	shrq	$0x20, %rdx
               	imull	$0x64, %edx, %edx
               	subl	%edx, %ecx
               	addl	$0x2, %ecx
               	movb	%cl, 0x278(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %edx
               	movq	%rbp, %rdi
               	movq	%r14, %rsi
               	callq	<addr>
               	movl	$0x0, 0xd38(%rsp)
               	jmp	<addr>
               	movl	0xd38(%rsp), %ecx
               	addl	$0x8, %ecx
               	movslq	%ecx, %rcx
               	movl	0xd38(%rsp), %edx
               	addl	$0x8, %edx
               	movslq	%edx, %rdx
               	movzbq	0x278(%rsp,%rdx), %rdx
               	movb	%dl, 0xc88(%rsp,%rcx)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %ebx
               	leaq	0x758(%rsp), %rdi
               	leaq	0xc88(%rsp), %rsi
               	movl	$0xa6, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	xorl	%eax, %eax
               	leaq	0x2d0(%rsp), %rcx
               	leaq	0x800(%rsp), %rdx
               	leaq	(%rax,%rax,2), %rsi
               	incq	%rsi
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rsi, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x800(%rsp,%rax,8)
               	vmovsd	%xmm0, 0x2d0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0xa6, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0x38(%rsp), %rsi
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x28f5c29, %rcx, %rdx  # imm = 0x28F5C29
               	shrq	$0x20, %rdx
               	imulq	$0x64, %rdx, %rdx
               	subq	%rdx, %rcx
               	addq	$0x2, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x38(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %edx
               	movq	%r15, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	movl	$0x0, 0xd38(%rsp)
               	jmp	<addr>
               	leaq	0x800(%rsp), %rax
               	movl	0xd38(%rsp), %ecx
               	addl	$0x8, %ecx
               	movslq	%ecx, %rcx
               	vmovq	0x800(%rsp,%rcx,8), %xmm0
               	movl	0xd38(%rsp), %edx
               	addl	$0x8, %edx
               	movslq	%edx, %rdx
               	vaddsd	0x38(%rsp,%rdx,8), %xmm0, %xmm0
               	vmovsd	%xmm0, 0x800(%rsp,%rcx,8)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %ebx
               	leaq	0x2d0(%rsp), %rdi
               	leaq	0x800(%rsp), %rsi
               	movl	$0x530, %edx            # imm = 0x530
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	0x38(%rsp), %rbx
               	leaq	0x40(%rbx), %rsi
               	movl	0xd30(%rsp), %ecx
               	movq	%r12, %rdi
               	movl	$0x3, %edx
               	callq	<addr>
               	movl	$0x3, %cs:0xd38(%rsp)
               	jmp	<addr>
               	leaq	%cs:0x800(%rsp), %rax
               	movl	0xd38(%rsp), %ecx
               	addl	$0x8, %ecx
               	movslq	%ecx, %rcx
               	vmovq	0x800(%rsp,%rcx,8), %xmm0
               	movl	0xd38(%rsp), %edx
               	addl	$0x8, %edx
               	subl	$0x3, %edx
               	movslq	%edx, %rdx
               	vaddsd	0x38(%rsp,%rdx,8), %xmm0, %xmm0
               	vmovsd	%xmm0, 0x800(%rsp,%rcx,8)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %ebx
               	leaq	0x2d0(%rsp), %rdi
               	leaq	0x800(%rsp), %rsi
               	movl	$0x530, %edx            # imm = 0x530
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	0x2d0(%rsp), %rax
               	leaq	0x40(%rax), %rdi
               	leaq	0x38(%rsp), %rbx
               	leaq	0x40(%rbx), %rsi
               	movl	0xd30(%rsp), %ecx
               	movq	$-0x5, %rdx
               	callq	<addr>
               	movl	$0xfffffffb, %cs:0xd38(%rsp) # imm = 0xFFFFFFFB
               	jmp	<addr>
               	leaq	%cs:0x800(%rsp), %rax
               	movl	0xd38(%rsp), %ecx
               	addl	$0x8, %ecx
               	movslq	%ecx, %rcx
               	vmovq	0x800(%rsp,%rcx,8), %xmm0
               	movl	0xd38(%rsp), %edx
               	addl	$0x8, %edx
               	addl	$0x5, %edx
               	movslq	%edx, %rdx
               	vaddsd	0x38(%rsp,%rdx,8), %xmm0, %xmm0
               	vmovsd	%xmm0, 0x800(%rsp,%rcx,8)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %ebx
               	leaq	0x2d0(%rsp), %rdi
               	leaq	0x800(%rsp), %rsi
               	movl	$0x530, %edx            # imm = 0x530
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movq	$0x0, 0xd40(%rsp)
               	movl	$0x0, 0xd38(%rsp)
               	jmp	<addr>
               	vmovsd	0xd40(%rsp), %xmm0
               	movslq	0xd38(%rsp), %rcx
               	vaddsd	0x38(%rsp,%rcx,8), %xmm0, %xmm0
               	vmovsd	%xmm0, 0xd40(%rsp)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movslq	0xd30(%rsp), %rsi
               	leaq	0x38(%rsp), %rdi
               	callq	<addr>
               	vmovsd	0xd40(%rsp), %xmm1
               	vucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	0xd30(%rsp), %esi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	leaq	0x568(%rsp), %rcx
               	leaq	0xa98(%rsp), %rdx
               	leaq	(%rax,%rax,2), %rsi
               	incq	%rsi
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2ss	%rsi, %xmm0, %xmm0
               	vmovss	%xmm0, 0xa98(%rsp,%rax,4)
               	vmovss	%xmm0, 0x568(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0xa6, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0x180(%rsp), %rsi
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x28f5c29, %rcx, %rdx  # imm = 0x28F5C29
               	shrq	$0x20, %rdx
               	imulq	$0x64, %rdx, %rdx
               	subq	%rdx, %rcx
               	addq	$0x2, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2ss	%rcx, %xmm0, %xmm0
               	vmovss	%xmm0, 0x180(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	leaq	0x568(%rsp), %rax
               	leaq	0x20(%rax), %rdi
               	leaq	0x180(%rsp), %rbx
               	movl	0xd30(%rsp), %ecx
               	movq	%rbx, %rsi
               	movq	$-0x4, %rdx
               	callq	<addr>
               	movl	$0x0, 0xd38(%rsp)
               	jmp	<addr>
               	leaq	0xa98(%rsp), %rax
               	movl	0xd38(%rsp), %ecx
               	addl	$0x4, %ecx
               	movslq	%ecx, %rcx
               	vmovss	0xa98(%rsp,%rcx,4), %xmm0
               	movslq	0xd38(%rsp), %rdx
               	vaddss	0x180(%rsp,%rdx,4), %xmm0, %xmm0
               	vmovss	%xmm0, 0xa98(%rsp,%rcx,4)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %ebx
               	leaq	0x568(%rsp), %rdi
               	leaq	0xa98(%rsp), %rsi
               	movl	$0x298, %edx            # imm = 0x298
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	$0xa0, %eax
               	leaq	0xbe0(%rsp), %rdx
               	leaq	0x6b0(%rsp), %rsi
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpmullw	<rip>, %ymm0, %ymm1
               	vpaddw	<rip>, %ymm1, %ymm1
               	leaq	(%rdx,%rcx), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rcx), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddw	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x140, %rcx            # imm = 0x140
               	jne	<addr>
               	vzeroupper
               	cmpl	$0xa6, %eax
               	jge	<addr>
               	leal	(%rax,%rax,2), %ecx
               	incl	%ecx
               	movw	%cx, 0xbe0(%rsp,%rax,2)
               	movw	%cx, 0x6b0(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0xa6, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x28f5c29, %rcx, %rdx  # imm = 0x28F5C29
               	shrq	$0x20, %rdx
               	imull	$0x64, %edx, %edx
               	subl	%edx, %ecx
               	addl	$0x2, %ecx
               	movw	%cx, 0x228(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %edx
               	leaq	0x6b0(%rsp), %rdi
               	leaq	0x228(%rsp), %rsi
               	callq	<addr>
               	leaq	%cs:0x6b0(%rsp), %rdx
               	movl	0xd30(%rsp), %ecx
               	testl	%ecx, %ecx
               	jle	<addr>
               	movslq	0xd30(%rsp), %rcx
               	shlq	%rcx
               	addq	%rdx, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movl	$0x0, 0xd38(%rsp)
               	jmp	<addr>
               	movslq	0xd38(%rsp), %rcx
               	movslq	0xd38(%rsp), %rsi
               	movswq	0x228(%rsp,%rsi,2), %rdx
               	movw	%dx, 0xbe0(%rsp,%rcx,2)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %ebx
               	leaq	0x6b0(%rsp), %rdi
               	leaq	0xbe0(%rsp), %rsi
               	movl	$0x14c, %edx            # imm = 0x14C
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	$0xa0, %eax
               	leaq	0xa98(%rsp), %rdx
               	leaq	0x568(%rsp), %rsi
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0
               	movabsq	$0x300000002, %rdi      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rdi      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rdi      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpmulld	<rip>, %ymm0, %ymm1
               	vpaddd	<rip>, %ymm1, %ymm1
               	leaq	(%rdx,%rcx), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rcx), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x280, %rcx            # imm = 0x280
               	jne	<addr>
               	vzeroupper
               	cmpl	$0xa6, %eax
               	jge	<addr>
               	leal	(%rax,%rax,2), %ecx
               	incl	%ecx
               	movl	%ecx, 0xa98(%rsp,%rax,4)
               	movl	%ecx, 0x568(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0xa6, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x28f5c29, %rcx, %rdx  # imm = 0x28F5C29
               	shrq	$0x20, %rdx
               	imull	$0x64, %edx, %edx
               	subl	%edx, %ecx
               	addl	$0x2, %ecx
               	movl	%ecx, 0x180(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %eax
               	testl	%eax, %eax
               	jl	<addr>
               	leaq	0x568(%rsp), %rax
               	leaq	0x20(%rax), %rdi
               	leaq	0x180(%rsp), %rbx
               	movl	0xd30(%rsp), %ecx
               	movq	%rbx, %rsi
               	movl	$0xfffffffc, %edx       # imm = 0xFFFFFFFC
               	callq	<addr>
               	movl	$0x0, 0xd38(%rsp)
               	jmp	<addr>
               	movl	0xd38(%rsp), %ecx
               	addl	$0x4, %ecx
               	movslq	%ecx, %rcx
               	movl	0xa98(%rsp,%rcx,4), %edx
               	movslq	0xd38(%rsp), %rsi
               	addl	0x180(%rsp,%rsi,4), %edx
               	movl	%edx, 0xa98(%rsp,%rcx,4)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %ebx
               	leaq	0x568(%rsp), %rdi
               	leaq	0xa98(%rsp), %rsi
               	movl	$0x298, %edx            # imm = 0x298
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	$0x0, 0xd48(%rsp)
               	movl	$0x0, 0xd38(%rsp)
               	jmp	<addr>
               	movl	0xd48(%rsp), %ecx
               	movslq	0xd38(%rsp), %rdx
               	movl	0x568(%rsp,%rdx,4), %eax
               	movslq	0xd38(%rsp), %rsi
               	imull	0x180(%rsp,%rsi,4), %eax
               	addl	%ecx, %eax
               	movl	%eax, 0xd48(%rsp)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	%cs:0xd30(%rsp), %edx
               	leaq	0x568(%rsp), %rdi
               	leaq	0x180(%rsp), %rsi
               	callq	<addr>
               	movl	0xd48(%rsp), %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	0xd30(%rsp), %esi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	0xd30(%rsp), %edx
               	leaq	0x568(%rsp), %rdi
               	leaq	0x180(%rsp), %rsi
               	callq	<addr>
               	leaq	0x568(%rsp), %rdx
               	movl	0xd30(%rsp), %ecx
               	testl	%ecx, %ecx
               	jle	<addr>
               	movl	0xd30(%rsp), %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	shlq	$0x2, %rcx
               	addq	%rdx, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movl	$0x0, 0xd38(%rsp)
               	jmp	<addr>
               	movl	%cs:0xd38(%rsp), %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	movl	0xa98(%rsp,%rcx,4), %edx
               	movslq	0xd38(%rsp), %rdi
               	addl	0x180(%rsp,%rdi,4), %edx
               	movl	%edx, 0xa98(%rsp,%rcx,4)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %ebx
               	leaq	0x568(%rsp), %rdi
               	leaq	0xa98(%rsp), %rsi
               	movl	$0x298, %edx            # imm = 0x298
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	%cs:0xd30(%rsp), %esi
               	leaq	0x568(%rsp), %rdi
               	callq	<addr>
               	movl	$0x0, 0xd38(%rsp)
               	jmp	<addr>
               	movl	0xd38(%rsp), %ecx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movslq	0xd38(%rsp), %rdx
               	movl	0xa98(%rsp,%rdx,4), %edx
               	incl	%edx
               	movl	%edx, 0xa98(%rsp,%rcx,4)
               	movl	0xd38(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xd38(%rsp)
               	movl	0xd38(%rsp), %eax
               	movl	0xd30(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0xd30(%rsp), %ebx
               	leaq	0x568(%rsp), %rdi
               	leaq	0xa98(%rsp), %rsi
               	movl	$0x298, %edx            # imm = 0x298
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	setne	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xd28, %rsp            # imm = 0xD28
               	retq
