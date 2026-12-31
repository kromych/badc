
loops_that_end_at_a_pointer.x64:	file format elf64-x86-64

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

<until>:
               	xorl	%eax, %eax
               	movq	%rsi, %rcx
               	subq	%rdi, %rcx
               	shrq	$0x3, %rcx
               	cmpq	$0x8, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vbroadcastsd	%xmm0, %ymm1
               	leaq	(%rdi,%rcx), %rdx
               	vmulpd	(%rdx), %ymm1, %ymm2
               	vmulpd	0x20(%rdx), %ymm1, %ymm3
               	vmovups	%ymm2, (%rdx)
               	vmovups	%ymm3, 0x20(%rdx)
               	addq	$0x40, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdi, %rcx
               	cmpq	%rsi, %rcx
               	je	<addr>
               	vmulsd	(%rcx), %xmm0, %xmm1
               	vmovsd	%xmm1, (%rcx)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdi, %rcx
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	retq

<below>:
               	xorl	%eax, %eax
               	movq	%rsi, %rcx
               	subq	%rdi, %rcx
               	xorl	%edx, %edx
               	cmpq	%rsi, %rdi
               	cmovaq	%rdx, %rcx
               	shrq	$0x3, %rcx
               	cmpq	$0x8, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vbroadcastsd	%xmm0, %ymm1
               	leaq	(%rdi,%rcx), %rdx
               	vmulpd	(%rdx), %ymm1, %ymm2
               	vmulpd	0x20(%rdx), %ymm1, %ymm3
               	vmovups	%ymm2, (%rdx)
               	vmovups	%ymm3, 0x20(%rdx)
               	addq	$0x40, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdi, %rcx
               	cmpq	%rsi, %rcx
               	jae	<addr>
               	vmulsd	(%rcx), %xmm0, %xmm1
               	vmovsd	%xmm1, (%rcx)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdi, %rcx
               	cmpq	%rsi, %rcx
               	jb	<addr>
               	retq

<up_to>:
               	xorl	%eax, %eax
               	movq	%rsi, %rcx
               	subq	%rdi, %rcx
               	xorl	%edx, %edx
               	cmpq	%rsi, %rdi
               	cmovaq	%rdx, %rcx
               	shrq	$0x2, %rcx
               	cmpq	$0x10, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vbroadcastss	%xmm0, %ymm1
               	leaq	(%rdi,%rcx), %rdx
               	vaddps	(%rdx), %ymm1, %ymm2
               	vaddps	0x20(%rdx), %ymm1, %ymm3
               	vmovups	%ymm2, (%rdx)
               	vmovups	%ymm3, 0x20(%rdx)
               	addq	$0x40, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	movq	%rax, %rcx
               	shlq	$0x2, %rcx
               	addq	%rdi, %rcx
               	cmpq	%rsi, %rcx
               	ja	<addr>
               	vaddss	(%rcx), %xmm0, %xmm1
               	vmovss	%xmm1, (%rcx)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	$0x2, %rcx
               	addq	%rdi, %rcx
               	cmpq	%rsi, %rcx
               	jbe	<addr>
               	retq

<above>:
               	cmpq	%rdi, %rsi
               	jbe	<addr>
               	subw	$0x5, (%rdi)
               	addq	$0x2, %rdi
               	cmpq	%rdi, %rsi
               	ja	<addr>
               	retq

<tail>:
               	leaq	0x10(%rdi), %r8
               	xorl	%eax, %eax
               	movq	%rsi, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdi, %rcx
               	movq	%rcx, %rdx
               	subq	%r8, %rdx
               	xorl	%r9d, %r9d
               	cmpq	%rcx, %r8
               	movq	%r9, %rcx
               	cmovbeq	%rdx, %rcx
               	shrq	$0x3, %rcx
               	shlq	$0x3, %rsi
               	addq	%rdi, %rsi
               	cmpq	$0x8, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	xorl	%ecx, %ecx
               	vbroadcastsd	%xmm0, %ymm1
               	leaq	(%r8,%rcx), %rdx
               	vmulpd	(%rdx), %ymm1, %ymm2
               	vmulpd	0x20(%rdx), %ymm1, %ymm3
               	vmovups	%ymm2, (%rdx)
               	vmovups	%ymm3, 0x20(%rdx)
               	addq	$0x40, %rcx
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	vzeroupper
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%r8, %rcx
               	cmpq	%rsi, %rcx
               	jae	<addr>
               	vmulsd	(%rcx), %xmm0, %xmm1
               	vmovsd	%xmm1, (%rcx)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%r8, %rcx
               	cmpq	%rsi, %rcx
               	jb	<addr>
               	retq

<flip>:
               	xorl	%eax, %eax
               	movq	%rsi, %rcx
               	subq	%rdi, %rcx
               	xorl	%edx, %edx
               	cmpq	%rsi, %rdi
               	cmovaq	%rdx, %rcx
               	cmpq	$0x40, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	leaq	(%rdi,%rcx), %rdx
               	vmovups	(%rdx), %ymm0
               	vpxor	<rip>, %ymm0, %ymm0
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vzeroupper
               	leaq	(%rdi,%rax), %rcx
               	cmpq	%rsi, %rcx
               	jae	<addr>
               	xorb	$-0x7f, (%rcx)
               	incq	%rax
               	leaq	(%rdi,%rax), %rcx
               	cmpq	%rsi, %rcx
               	jb	<addr>
               	retq

<eights>:
               	xorl	%eax, %eax
               	movq	%rsi, %rcx
               	subq	%rdi, %rcx
               	xorl	%edx, %edx
               	cmpq	%rsi, %rdi
               	cmovaq	%rdx, %rcx
               	shrq	$0x3, %rcx
               	cmpq	$0x8, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vbroadcastsd	%xmm0, %ymm1
               	leaq	(%rdi,%rcx), %rdx
               	vmulpd	(%rdx), %ymm1, %ymm2
               	vmulpd	0x20(%rdx), %ymm1, %ymm3
               	vmovups	%ymm2, (%rdx)
               	vmovups	%ymm3, 0x20(%rdx)
               	addq	$0x40, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdi, %rcx
               	cmpq	%rsi, %rcx
               	jae	<addr>
               	vmovsd	(%rcx), %xmm1
               	vmulsd	%xmm0, %xmm1, %xmm1
               	vmovsd	%xmm1, (%rcx)
               	incq	%rax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rdi, %rcx
               	cmpq	%rsi, %rcx
               	jb	<addr>
               	retq

<zeros>:
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	movq	%rsi, %rdx
               	subq	%rdi, %rdx
               	cmpq	$0x40, %rdx
               	jb	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x20, %rcx
               	xorl	%eax, %eax
               	vpxor	%xmm2, %xmm2, %xmm2
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rdi,%rax), %rdx
               	vmovups	(%rdx), %ymm3
               	vpcmpeqb	%ymm2, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3
               	vpsadbw	%ymm1, %ymm3, %ymm3
               	vpaddq	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	leaq	(%rdi,%rcx), %rdx
               	cmpq	%rsi, %rdx
               	je	<addr>
               	cmpb	$0x0, (%rdx)
               	sete	%dl
               	movzbq	%dl, %rdx
               	addq	%rdx, %rax
               	incq	%rcx
               	leaq	(%rdi,%rcx), %rdx
               	cmpq	%rsi, %rdx
               	jne	<addr>
               	retq

<others>:
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	movq	%rsi, %rdx
               	subq	%rdi, %rdx
               	xorl	%r8d, %r8d
               	cmpq	%rsi, %rdi
               	cmovaq	%r8, %rdx
               	cmpq	$0x40, %rdx
               	jb	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x20, %rcx
               	xorl	%eax, %eax
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rdi,%rax), %rdx
               	vmovups	(%rdx), %ymm3
               	vpcmpeqb	<rip>, %ymm3, %ymm3
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpand	<rip>, %ymm3, %ymm3
               	vpsadbw	%ymm1, %ymm3, %ymm3
               	vpaddq	%ymm3, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	leaq	(%rdi,%rcx), %rdx
               	cmpq	%rsi, %rdx
               	jae	<addr>
               	leaq	%cs:0x1(%rax), %r8
               	cmpb	$0x2, (%rdx)
               	cmovneq	%r8, %rax
               	incq	%rcx
               	leaq	(%rdi,%rcx), %rdx
               	cmpq	%rsi, %rdx
               	jb	<addr>
               	retq

<sum>:
               	xorps	%xmm0, %xmm0
               	cmpq	%rsi, %rdi
               	jae	<addr>
               	addq	$0x8, %rdi
               	vaddsd	-0x8(%rdi), %xmm0, %xmm0
               	cmpq	%rsi, %rdi
               	jb	<addr>
               	retq

<differences>:
               	xorl	%eax, %eax
               	leaq	-0x1(%rdx), %rcx
               	xorl	%r8d, %r8d
               	testq	%rdx, %rdx
               	cmoveq	%r8, %rcx
               	cmpq	$0x10, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rsi,%rcx), %r8
               	vmovups	0x4(%r8), %ymm0
               	vpsubd	(%r8), %ymm0, %ymm0
               	leaq	(%rdi,%rcx), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	vzeroupper
               	leaq	0x1(%rax), %rcx
               	cmpq	%rdx, %rcx
               	jae	<addr>
               	movl	0x4(%rsi,%rax,4), %r8d
               	subl	(%rsi,%rax,4), %r8d
               	movl	%r8d, (%rdi,%rax,4)
               	movq	%rcx, %rax
               	leaq	0x1(%rax), %rcx
               	cmpq	%rdx, %rcx
               	jb	<addr>
               	retq

<pairs>:
               	xorl	%eax, %eax
               	leaq	-0x2(%rdx), %rcx
               	leaq	0x1(%rcx), %r8
               	xorl	%r9d, %r9d
               	cmpq	$-0x1, %rcx
               	movq	%r9, %rcx
               	cmovgeq	%r8, %rcx
               	leaq	-0x2(%rdx), %r9
               	cmpq	$0x10, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	leaq	(%rsi,%rcx), %rdx
               	vmovups	(%rdx), %ymm0
               	vpaddd	0x4(%rdx), %ymm0, %ymm0
               	leaq	(%rdi,%rcx), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpq	%r9, %rax
               	jg	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	leaq	0x1(%rax), %rdx
               	addl	0x4(%rsi,%rax,4), %ecx
               	movl	%ecx, (%rdi,%rax,4)
               	movq	%rdx, %rax
               	cmpq	%r9, %rax
               	jle	<addr>
               	retq

<meet>:
               	cmpq	%rsi, %rdi
               	jae	<addr>
               	addq	$0x4, %rdi
               	addl	$0x1, -0x4(%rdi)
               	addq	$-0x4, %rsi
               	cmpq	%rsi, %rdi
               	jb	<addr>
               	retq

<found>:
               	xorl	%ecx, %ecx
               	movq	%rsi, %rax
               	subq	%rdi, %rax
               	xorl	%edx, %edx
               	cmpq	%rsi, %rdi
               	cmovaq	%rdx, %rax
               	shrq	$0x3, %rax
               	cmpq	$0x8, %rax
               	jb	<addr>
               	movq	%rax, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r8
               	shlq	$0x3, %r8
               	xorl	%eax, %eax
               	vmovsd	<rip>, %xmm0
               	vbroadcastsd	%xmm0, %ymm0
               	leaq	(%rdi,%rax), %rdx
               	vaddpd	(%rdx), %ymm0, %ymm1
               	vaddpd	0x20(%rdx), %ymm0, %ymm2
               	vmovups	%ymm1, (%rdx)
               	vmovups	%ymm2, 0x20(%rdx)
               	addq	$0x40, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rdi, %rax
               	cmpq	%rsi, %rax
               	jae	<addr>
               	vmovsd	(%rax), %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	vmovsd	%xmm0, (%rax)
               	incq	%rcx
               	movq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rdi, %rax
               	cmpq	%rsi, %rax
               	jb	<addr>
               	retq

<main>:
               	subq	$0x6b8, %rsp            # imm = 0x6B8
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	leaq	0x180(%rsp), %rax
               	leaq	0x40(%rax), %rbp
               	leaq	0x2c8(%rsp), %rax
               	leaq	0x20(%rax), %r12
               	leaq	0x3c0(%rsp), %rax
               	leaq	0x8(%rax), %r14
               	leaq	0x30(%rsp), %rax
               	leaq	0x20(%rax), %r13
               	movl	$0x0, 0x6b0(%rsp)
               	jmp	<addr>
               	movl	0x6b0(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b0(%rsp)
               	movl	0x6b0(%rsp), %eax
               	cmpl	$0x43, %eax
               	jg	<addr>
               	leaq	0x180(%rsp), %rsi
               	leaq	0x418(%rsp), %rbx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x24924925, %rcx, %rdx # imm = 0x24924925
               	shrq	$0x20, %rdx
               	imulq	$0x7, %rdx, %rdx
               	subq	%rdx, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	movsd	%xmm0, 0x418(%rsp,%rax,8)
               	movsd	%xmm0, 0x180(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movslq	0x6b0(%rsp), %rax
               	shlq	$0x3, %rax
               	leaq	(%rbp,%rax), %rsi
               	movsd	<rip>, %xmm0
               	movq	%rbp, %rdi
               	callq	<addr>
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rax
               	vmovq	0x458(%rsp,%rax,8), %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, 0x458(%rsp,%rax,8)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %r15d
               	leaq	0x180(%rsp), %rdi
               	leaq	0x418(%rsp), %rsi
               	movl	$0x298, %edx            # imm = 0x298
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movslq	0x6b0(%rsp), %rax
               	shlq	$0x3, %rax
               	addq	%rbp, %rax
               	leaq	-0x8(%rax), %rsi
               	movsd	<rip>, %xmm0
               	movq	%rbp, %rdi
               	callq	<addr>
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rax
               	vmovq	0x458(%rsp,%rax,8), %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, 0x458(%rsp,%rax,8)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	decl	%ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %r15d
               	leaq	0x180(%rsp), %rdi
               	leaq	0x418(%rsp), %rsi
               	movl	$0x298, %edx            # imm = 0x298
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movslq	0x6b0(%rsp), %rsi
               	movsd	<rip>, %xmm0
               	movq	%rbp, %rdi
               	callq	<addr>
               	movl	$0x2, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rax
               	vmovq	0x458(%rsp,%rax,8), %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, 0x458(%rsp,%rax,8)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %r15d
               	leaq	0x180(%rsp), %rdi
               	leaq	0x418(%rsp), %rsi
               	movl	$0x298, %edx            # imm = 0x298
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movq	$0x0, 0x6c0(%rsp)
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movsd	0x6c0(%rsp), %xmm0
               	movslq	%cs:0x6b8(%rsp), %rax
               	vaddsd	0x458(%rsp,%rax,8), %xmm0, %xmm0
               	movsd	%xmm0, 0x6c0(%rsp)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %r15d
               	movslq	0x6b0(%rsp), %rax
               	shlq	$0x3, %rax
               	leaq	(%rbp,%rax), %rsi
               	movq	%rbp, %rdi
               	callq	<addr>
               	movsd	0x6c0(%rsp), %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	0x6b0(%rsp), %r15d
               	movslq	0x6b0(%rsp), %rax
               	shlq	$0x3, %rax
               	leaq	(%rbp,%rax), %rdi
               	movq	%rbp, %rsi
               	callq	<addr>
               	xorps	%xmm1, %xmm1
               	nopl	(%rax)
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	0x6b0(%rsp), %r15d
               	movslq	0x6b0(%rsp), %rax
               	shlq	$0x3, %rax
               	leaq	(%rbp,%rax), %rsi
               	movq	%rbp, %rdi
               	callq	<addr>
               	subq	%rbp, %rax
               	sarq	$0x3, %rax
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movslq	0x6b0(%rsp), %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	$0x0, %cs:0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rax
               	vmovq	0x458(%rsp,%rax,8), %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, 0x458(%rsp,%rax,8)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %r15d
               	leaq	0x180(%rsp), %rdi
               	leaq	0x418(%rsp), %rsi
               	movl	$0x298, %edx            # imm = 0x298
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	$0x0, 0x6c8(%rsp)
               	jmp	<addr>
               	movl	0x6c8(%rsp), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x6c8(%rsp)
               	movl	0x6c8(%rsp), %eax
               	cmpl	$0x8, %eax
               	jge	<addr>
               	movl	0x6b0(%rsp), %eax
               	testl	%eax, %eax
               	jle	<addr>
               	movslq	0x6b0(%rsp), %rax
               	shlq	$0x3, %rax
               	addq	%rbp, %rax
               	subq	$0x8, %rax
               	movslq	0x6c8(%rsp), %rcx
               	leaq	(%rax,%rcx), %rsi
               	movsd	<rip>, %xmm0
               	movq	%rbp, %rdi
               	callq	<addr>
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x6b8(%rsp), %rax
               	vmovq	0x458(%rsp,%rax,8), %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, 0x458(%rsp,%rax,8)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	decl	%ecx
               	movl	0x6c8(%rsp), %edx
               	testl	%edx, %edx
               	setg	%dl
               	movzbq	%dl, %rdx
               	addl	%edx, %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %r15d
               	leaq	0x180(%rsp), %rdi
               	leaq	0x418(%rsp), %rsi
               	movl	$0x298, %edx            # imm = 0x298
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	leaq	%cs:0x2c8(%rsp), %rsi
               	leaq	0x560(%rsp), %rbx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x24924925, %rcx, %rdx # imm = 0x24924925
               	shrq	$0x20, %rdx
               	imulq	$0x7, %rdx, %rdx
               	subq	%rdx, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rcx, %xmm0
               	movss	%xmm0, 0x560(%rsp,%rax,4)
               	movss	%xmm0, 0x2c8(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movslq	0x6b0(%rsp), %rax
               	shlq	$0x2, %rax
               	leaq	(%r12,%rax), %rsi
               	movss	<rip>, %xmm0
               	movq	%r12, %rdi
               	callq	<addr>
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rax
               	movss	0x580(%rsp,%rax,4), %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	movss	%xmm0, 0x580(%rsp,%rax,4)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jle	<addr>
               	movl	0x6b0(%rsp), %ebx
               	leaq	0x2c8(%rsp), %rdi
               	leaq	0x560(%rsp), %rsi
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
               	leaq	0x370(%rsp), %rsi
               	leaq	0x10(%rsi), %rdi
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x24924925, %rcx, %rdx # imm = 0x24924925
               	shrq	$0x20, %rdx
               	imull	$0x7, %edx, %edx
               	subl	%edx, %ecx
               	movw	%cx, 0x608(%rsp,%rax,2)
               	movw	%cx, 0x370(%rsp,%rax,2)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movslq	0x6b0(%rsp), %rax
               	shlq	%rax
               	leaq	(%rdi,%rax), %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movl	$0x0, %cs:0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rax
               	subw	$0x5, 0x618(%rsp,%rax,2)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %ebx
               	leaq	0x370(%rsp), %rdi
               	leaq	0x608(%rsp), %rsi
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
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x24924925, %rcx, %rdx # imm = 0x24924925
               	shrq	$0x20, %rdx
               	imull	$0x7, %edx, %edx
               	subl	%edx, %ecx
               	movb	%cl, 0x658(%rsp,%rax)
               	movb	%cl, 0x3c0(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movl	$0x0, 0x6d0(%rsp)
               	movl	$0x0, 0x6d8(%rsp)
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movl	0x6d0(%rsp), %eax
               	movslq	0x6b8(%rsp), %rcx
               	cmpb	$0x0, 0x660(%rsp,%rcx)
               	sete	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %eax
               	movl	%eax, 0x6d0(%rsp)
               	movl	0x6d8(%rsp), %eax
               	movslq	0x6b8(%rsp), %rcx
               	cmpb	$0x2, 0x660(%rsp,%rcx)
               	setne	%cl
               	movzbq	%cl, %rcx
               	addl	%ecx, %eax
               	movl	%eax, 0x6d8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %r15d
               	movslq	0x6b0(%rsp), %rax
               	leaq	(%r14,%rax), %rsi
               	movq	%r14, %rdi
               	callq	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movslq	0x6d0(%rsp), %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	0x6b0(%rsp), %r15d
               	movslq	0x6b0(%rsp), %rax
               	leaq	(%r14,%rax), %rsi
               	movq	%r14, %rdi
               	movl	$0x2, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movslq	0x6d8(%rsp), %rax
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x2, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movslq	0x6b0(%rsp), %rax
               	leaq	(%r14,%rax), %rsi
               	movq	%r14, %rdi
               	movl	$0x81, %edx
               	callq	<addr>
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rax
               	xorb	$-0x7f, 0x660(%rsp,%rax)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %ebx
               	leaq	0x3c0(%rsp), %rdi
               	leaq	0x658(%rsp), %rsi
               	movl	$0x53, %edx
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
               	movq	%rax, %rcx
               	imulq	%rax, %rcx
               	imulq	$0x24924925, %rcx, %rdx # imm = 0x24924925
               	shrq	$0x20, %rdx
               	imull	$0x7, %edx, %edx
               	subl	%edx, %ecx
               	movl	%ecx, 0x2c8(%rsp,%rax,4)
               	movl	%ecx, 0x30(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rsi
               	movl	0x6b8(%rsp), %eax
               	movl	0x6b8(%rsp), %ecx
               	imull	%ecx, %eax
               	movslq	%eax, %rcx
               	imulq	$0x51eb851f, %rcx, %rax # imm = 0x51EB851F
               	sarq	$0x24, %rax
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	addl	%edi, %eax
               	imull	$0x32, %eax, %eax
               	subl	%eax, %ecx
               	movl	%ecx, 0x560(%rsp,%rsi,4)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	cmpl	$0x53, %eax
               	jl	<addr>
               	movslq	0x6b0(%rsp), %rdx
               	movq	%r13, %rdi
               	leaq	0x560(%rsp), %rsi
               	callq	<addr>
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rdx
               	movl	0x6b8(%rsp), %ecx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movl	0x560(%rsp,%rcx,4), %ecx
               	movslq	0x6b8(%rsp), %rsi
               	subl	0x560(%rsp,%rsi,4), %ecx
               	movl	%ecx, 0x2e8(%rsp,%rdx,4)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %r15d
               	leaq	0x30(%rsp), %rdi
               	leaq	0x2c8(%rsp), %rsi
               	movl	$0x14c, %edx            # imm = 0x14C
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movslq	0x6b0(%rsp), %rdx
               	movq	%r13, %rdi
               	leaq	0x560(%rsp), %rsi
               	callq	<addr>
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rcx
               	movslq	0x6b8(%rsp), %rdx
               	movl	0x560(%rsp,%rdx,4), %edx
               	movl	0x6b8(%rsp), %esi
               	incl	%esi
               	movslq	%esi, %rsi
               	movl	%edx, %eax
               	addl	0x560(%rsp,%rsi,4), %eax
               	movl	%eax, 0x2e8(%rsp,%rcx,4)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	0x6b0(%rsp), %ecx
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movl	0x6b0(%rsp), %r15d
               	leaq	0x30(%rsp), %rdi
               	leaq	0x2c8(%rsp), %rsi
               	movl	$0x14c, %edx            # imm = 0x14C
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	movslq	0x6b0(%rsp), %rax
               	shlq	$0x2, %rax
               	leaq	(%r13,%rax), %rsi
               	movq	%r13, %rdi
               	callq	<addr>
               	movl	$0x0, 0x6b8(%rsp)
               	jmp	<addr>
               	movslq	0x6b8(%rsp), %rax
               	addl	$0x1, 0x2e8(%rsp,%rax,4)
               	movl	0x6b8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x6b8(%rsp)
               	movl	0x6b8(%rsp), %ecx
               	movl	0x6b0(%rsp), %eax
               	incl	%eax
               	movslq	%eax, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	sarq	%rax
               	cmpl	%eax, %ecx
               	jl	<addr>
               	movl	0x6b0(%rsp), %ebx
               	leaq	0x30(%rsp), %rdi
               	leaq	0x2c8(%rsp), %rsi
               	movl	$0x14c, %edx            # imm = 0x14C
               	callq	<addr>
               	movslq	%eax, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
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
               	addq	$0x6b8, %rsp            # imm = 0x6B8
               	retq
