
gcc_vector_arith_float.x64:	file format elf64-x86-64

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
               	subq	$0x80, %rsp
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	vmovdqu	<rip>, %xmm2
               	vmovdqu	<rip>, %xmm4
               	vmovdqu	<rip>, %xmm7
               	vmovdqu	<rip>, %xmm8
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm5
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm6
               	vaddps	%xmm4, %xmm2, %xmm0
               	vmovups	%xmm0, (%rsp)
               	vmovaps	%xmm2, %xmm1
               	vmovaps	%xmm4, %xmm0
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x10(%rbp)
               	vpermilps	$0x1, %xmm2, %xmm1 # xmm1 = xmm2[1,0,0,0]
               	vpermilps	$0x1, %xmm4, %xmm0 # xmm0 = xmm4[1,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0xc(%rbp)
               	vpermilps	$0x2, %xmm2, %xmm1 # xmm1 = xmm2[2,0,0,0]
               	vpermilps	$0x2, %xmm4, %xmm0 # xmm0 = xmm4[2,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x8(%rbp)
               	vpermilps	$0x3, %xmm2, %xmm1 # xmm1 = xmm2[3,0,0,0]
               	vpermilps	$0x3, %xmm4, %xmm0 # xmm0 = xmm4[3,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x4(%rbp)
               	movzbq	(%rsp), %rcx
               	movzbq	-0x10(%rbp), %rax
               	cmpl	%eax, %ecx
               	je	<addr>
               	vzeroupper
               	movl	$0x1, %eax
               	leave
               	retq
               	movzbq	0x1(%rsp), %rcx
               	movzbq	-0xf(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x2(%rsp), %rcx
               	movzbq	-0xe(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x3(%rsp), %rcx
               	movzbq	-0xd(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x4(%rsp), %rcx
               	movzbq	-0xc(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x5(%rsp), %rcx
               	movzbq	-0xb(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movzbq	-0xa(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rcx
               	movzbq	-0x9(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movzbq	-0x8(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movzbq	-0x7(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movzbq	-0x6(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movzbq	-0x5(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movzbq	-0x4(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movzbq	-0x3(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movzbq	-0x2(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rcx
               	movzbq	-0x1(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vsubps	%xmm4, %xmm2, %xmm0
               	vmovups	%xmm0, (%rsp)
               	vmovaps	%xmm2, %xmm1
               	vmovaps	%xmm4, %xmm0
               	vsubss	%xmm0, %xmm1, %xmm1
               	vmovss	%xmm1, -0x10(%rbp)
               	vpermilps	$0x1, %xmm2, %xmm1 # xmm1 = xmm2[1,0,0,0]
               	vpermilps	$0x1, %xmm4, %xmm0 # xmm0 = xmm4[1,0,0,0]
               	vsubss	%xmm0, %xmm1, %xmm1
               	vmovss	%xmm1, -0xc(%rbp)
               	vpermilps	$0x2, %xmm2, %xmm1 # xmm1 = xmm2[2,0,0,0]
               	vpermilps	$0x2, %xmm4, %xmm0 # xmm0 = xmm4[2,0,0,0]
               	vsubss	%xmm0, %xmm1, %xmm1
               	vmovss	%xmm1, -0x8(%rbp)
               	vpermilps	$0x3, %xmm2, %xmm1 # xmm1 = xmm2[3,0,0,0]
               	vpermilps	$0x3, %xmm4, %xmm0 # xmm0 = xmm4[3,0,0,0]
               	vsubss	%xmm0, %xmm1, %xmm1
               	vmovss	%xmm1, -0x4(%rbp)
               	movzbq	(%rsp), %rcx
               	movzbq	-0x10(%rbp), %rax
               	cmpl	%eax, %ecx
               	je	<addr>
               	vzeroupper
               	movl	$0x2, %eax
               	leave
               	retq
               	movzbq	0x1(%rsp), %rcx
               	movzbq	-0xf(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x2(%rsp), %rcx
               	movzbq	-0xe(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x3(%rsp), %rcx
               	movzbq	-0xd(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x4(%rsp), %rcx
               	movzbq	-0xc(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x5(%rsp), %rcx
               	movzbq	-0xb(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movzbq	-0xa(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rcx
               	movzbq	-0x9(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movzbq	-0x8(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movzbq	-0x7(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movzbq	-0x6(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movzbq	-0x5(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movzbq	-0x4(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movzbq	-0x3(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movzbq	-0x2(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rcx
               	movzbq	-0x1(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vmulps	%xmm4, %xmm2, %xmm0
               	vmovups	%xmm0, (%rsp)
               	vmovaps	%xmm2, %xmm1
               	vmovaps	%xmm4, %xmm0
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x10(%rbp)
               	vpermilps	$0x1, %xmm2, %xmm1 # xmm1 = xmm2[1,0,0,0]
               	vpermilps	$0x1, %xmm4, %xmm0 # xmm0 = xmm4[1,0,0,0]
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0xc(%rbp)
               	vpermilps	$0x2, %xmm2, %xmm1 # xmm1 = xmm2[2,0,0,0]
               	vpermilps	$0x2, %xmm4, %xmm0 # xmm0 = xmm4[2,0,0,0]
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x8(%rbp)
               	vpermilps	$0x3, %xmm2, %xmm1 # xmm1 = xmm2[3,0,0,0]
               	vpermilps	$0x3, %xmm4, %xmm0 # xmm0 = xmm4[3,0,0,0]
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x4(%rbp)
               	movzbq	(%rsp), %rcx
               	movzbq	-0x10(%rbp), %rax
               	cmpl	%eax, %ecx
               	je	<addr>
               	vzeroupper
               	movl	$0x3, %eax
               	leave
               	retq
               	movzbq	0x1(%rsp), %rcx
               	movzbq	-0xf(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x2(%rsp), %rcx
               	movzbq	-0xe(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x3(%rsp), %rcx
               	movzbq	-0xd(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x4(%rsp), %rcx
               	movzbq	-0xc(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x5(%rsp), %rcx
               	movzbq	-0xb(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movzbq	-0xa(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rcx
               	movzbq	-0x9(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movzbq	-0x8(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movzbq	-0x7(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movzbq	-0x6(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movzbq	-0x5(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movzbq	-0x4(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movzbq	-0x3(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movzbq	-0x2(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rcx
               	movzbq	-0x1(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vdivps	%xmm4, %xmm2, %xmm0
               	vmovups	%xmm0, (%rsp)
               	vmovaps	%xmm2, %xmm1
               	vmovaps	%xmm4, %xmm0
               	vdivss	%xmm0, %xmm1, %xmm1
               	vmovss	%xmm1, -0x10(%rbp)
               	vpermilps	$0x1, %xmm2, %xmm1 # xmm1 = xmm2[1,0,0,0]
               	vpermilps	$0x1, %xmm4, %xmm0 # xmm0 = xmm4[1,0,0,0]
               	vdivss	%xmm0, %xmm1, %xmm1
               	vmovss	%xmm1, -0xc(%rbp)
               	vpermilps	$0x2, %xmm2, %xmm1 # xmm1 = xmm2[2,0,0,0]
               	vpermilps	$0x2, %xmm4, %xmm0 # xmm0 = xmm4[2,0,0,0]
               	vdivss	%xmm0, %xmm1, %xmm1
               	vmovss	%xmm1, -0x8(%rbp)
               	vpermilps	$0x3, %xmm2, %xmm1 # xmm1 = xmm2[3,0,0,0]
               	vpermilps	$0x3, %xmm4, %xmm0 # xmm0 = xmm4[3,0,0,0]
               	vdivss	%xmm0, %xmm1, %xmm1
               	vmovss	%xmm1, -0x4(%rbp)
               	movzbq	(%rsp), %rcx
               	movzbq	-0x10(%rbp), %rax
               	cmpl	%eax, %ecx
               	je	<addr>
               	vzeroupper
               	movl	$0x4, %eax
               	leave
               	retq
               	movzbq	0x1(%rsp), %rcx
               	movzbq	-0xf(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x2(%rsp), %rcx
               	movzbq	-0xe(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x3(%rsp), %rcx
               	movzbq	-0xd(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x4(%rsp), %rcx
               	movzbq	-0xc(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x5(%rsp), %rcx
               	movzbq	-0xb(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movzbq	-0xa(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rcx
               	movzbq	-0x9(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movzbq	-0x8(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movzbq	-0x7(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movzbq	-0x6(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movzbq	-0x5(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movzbq	-0x4(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movzbq	-0x3(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movzbq	-0x2(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rcx
               	movzbq	-0x1(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vaddpd	%xmm8, %xmm7, %xmm3
               	vmovups	%xmm3, (%rsp)
               	vmovapd	%xmm7, %xmm1
               	vmovapd	%xmm8, %xmm0
               	vaddsd	%xmm0, %xmm1, %xmm0
               	vmovq	%xmm0, %rdx
               	vpermilpd	$0x1, %xmm7, %xmm1 # xmm1 = xmm7[1,0]
               	vpermilpd	$0x1, %xmm8, %xmm0 # xmm0 = xmm8[1,0]
               	vaddsd	%xmm0, %xmm1, %xmm0
               	vmovq	%xmm0, %rsi
               	vpextrb	$0x0, %xmm3, %ecx
               	movl	%edx, %eax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	vzeroupper
               	movl	$0x5, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm3, %ecx
               	movq	%rdx, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x2, %xmm3, %ecx
               	movq	%rdx, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x3(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x4(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x5(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rax
               	shrq	$0x38, %rdx
               	cmpl	%edx, %eax
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movl	%esi, %eax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rax
               	shrq	$0x38, %rsi
               	cmpl	%esi, %eax
               	jne	<addr>
               	vsubpd	%xmm8, %xmm7, %xmm3
               	vmovups	%xmm3, (%rsp)
               	vmovapd	%xmm7, %xmm1
               	vmovapd	%xmm8, %xmm0
               	vsubsd	%xmm0, %xmm1, %xmm1
               	vmovq	%xmm1, %rdx
               	vpermilpd	$0x1, %xmm7, %xmm1 # xmm1 = xmm7[1,0]
               	vpermilpd	$0x1, %xmm8, %xmm0 # xmm0 = xmm8[1,0]
               	vsubsd	%xmm0, %xmm1, %xmm1
               	vmovq	%xmm1, %rsi
               	vpextrb	$0x0, %xmm3, %ecx
               	movl	%edx, %eax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	vzeroupper
               	movl	$0x6, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm3, %ecx
               	movq	%rdx, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x2, %xmm3, %ecx
               	movq	%rdx, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x3(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x4(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x5(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rax
               	shrq	$0x38, %rdx
               	cmpl	%edx, %eax
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movl	%esi, %eax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rax
               	shrq	$0x38, %rsi
               	cmpl	%esi, %eax
               	jne	<addr>
               	vmulpd	%xmm8, %xmm7, %xmm3
               	vmovups	%xmm3, (%rsp)
               	vmovapd	%xmm7, %xmm1
               	vmovapd	%xmm8, %xmm0
               	vmulsd	%xmm0, %xmm1, %xmm0
               	vmovq	%xmm0, %rdx
               	vpermilpd	$0x1, %xmm7, %xmm1 # xmm1 = xmm7[1,0]
               	vpermilpd	$0x1, %xmm8, %xmm0 # xmm0 = xmm8[1,0]
               	vmulsd	%xmm0, %xmm1, %xmm0
               	vmovq	%xmm0, %rsi
               	vpextrb	$0x0, %xmm3, %ecx
               	movl	%edx, %eax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	vzeroupper
               	movl	$0x7, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm3, %ecx
               	movq	%rdx, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x2, %xmm3, %ecx
               	movq	%rdx, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x3(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x4(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x5(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rax
               	shrq	$0x38, %rdx
               	cmpl	%edx, %eax
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movl	%esi, %eax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rax
               	shrq	$0x38, %rsi
               	cmpl	%esi, %eax
               	jne	<addr>
               	vdivpd	%xmm8, %xmm7, %xmm3
               	vmovups	%xmm3, (%rsp)
               	vmovapd	%xmm7, %xmm1
               	vmovapd	%xmm8, %xmm0
               	vdivsd	%xmm0, %xmm1, %xmm1
               	vmovq	%xmm1, %rdx
               	vpermilpd	$0x1, %xmm7, %xmm1 # xmm1 = xmm7[1,0]
               	vpermilpd	$0x1, %xmm8, %xmm0 # xmm0 = xmm8[1,0]
               	vdivsd	%xmm0, %xmm1, %xmm1
               	vmovq	%xmm1, %rsi
               	vpextrb	$0x0, %xmm3, %ecx
               	movl	%edx, %eax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	vzeroupper
               	movl	$0x8, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm3, %ecx
               	movq	%rdx, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x2, %xmm3, %ecx
               	movq	%rdx, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x3(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x4(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x5(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movq	%rdx, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rax
               	shrq	$0x38, %rdx
               	cmpl	%edx, %eax
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movl	%esi, %eax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movq	%rsi, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rax
               	shrq	$0x38, %rsi
               	cmpl	%esi, %eax
               	jne	<addr>
               	vaddps	%ymm6, %ymm5, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vmovaps	%xmm5, %xmm1
               	vmovaps	%xmm6, %xmm0
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x20(%rbp)
               	vpermilps	$0x1, %xmm5, %xmm1 # xmm1 = xmm5[1,0,0,0]
               	vpermilps	$0x1, %xmm6, %xmm0 # xmm0 = xmm6[1,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x1c(%rbp)
               	vpermilps	$0x2, %xmm5, %xmm1 # xmm1 = xmm5[2,0,0,0]
               	vpermilps	$0x2, %xmm6, %xmm0 # xmm0 = xmm6[2,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x18(%rbp)
               	vpermilps	$0x3, %xmm5, %xmm1 # xmm1 = xmm5[3,0,0,0]
               	vpermilps	$0x3, %xmm6, %xmm0 # xmm0 = xmm6[3,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x14(%rbp)
               	vextracti128	$0x1, %ymm5, %xmm0
               	vmovaps	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm6, %xmm0
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x10(%rbp)
               	vextracti128	$0x1, %ymm5, %xmm0
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	vextracti128	$0x1, %ymm6, %xmm0
               	vpermilps	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0xc(%rbp)
               	vextracti128	$0x1, %ymm5, %xmm0
               	vpermilps	$0x2, %xmm0, %xmm1 # xmm1 = xmm0[2,0,0,0]
               	vextracti128	$0x1, %ymm6, %xmm0
               	vpermilps	$0x2, %xmm0, %xmm0 # xmm0 = xmm0[2,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x8(%rbp)
               	vextracti128	$0x1, %ymm5, %xmm0
               	vpermilps	$0x3, %xmm0, %xmm1 # xmm1 = xmm0[3,0,0,0]
               	vextracti128	$0x1, %ymm6, %xmm0
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x4(%rbp)
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdx
               	movzbq	-0x20(%rbp,%rax), %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmulps	%ymm6, %ymm5, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vmovaps	%xmm5, %xmm1
               	vmovaps	%xmm6, %xmm0
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x20(%rbp)
               	vpermilps	$0x1, %xmm5, %xmm1 # xmm1 = xmm5[1,0,0,0]
               	vpermilps	$0x1, %xmm6, %xmm0 # xmm0 = xmm6[1,0,0,0]
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x1c(%rbp)
               	vpermilps	$0x2, %xmm5, %xmm1 # xmm1 = xmm5[2,0,0,0]
               	vpermilps	$0x2, %xmm6, %xmm0 # xmm0 = xmm6[2,0,0,0]
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x18(%rbp)
               	vpermilps	$0x3, %xmm5, %xmm1 # xmm1 = xmm5[3,0,0,0]
               	vpermilps	$0x3, %xmm6, %xmm0 # xmm0 = xmm6[3,0,0,0]
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x14(%rbp)
               	vextracti128	$0x1, %ymm5, %xmm0
               	vmovaps	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm6, %xmm0
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x10(%rbp)
               	vextracti128	$0x1, %ymm5, %xmm0
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	vextracti128	$0x1, %ymm6, %xmm0
               	vpermilps	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0,0,0]
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0xc(%rbp)
               	vextracti128	$0x1, %ymm5, %xmm0
               	vpermilps	$0x2, %xmm0, %xmm1 # xmm1 = xmm0[2,0,0,0]
               	vextracti128	$0x1, %ymm6, %xmm0
               	vpermilps	$0x2, %xmm0, %xmm0 # xmm0 = xmm0[2,0,0,0]
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x8(%rbp)
               	vextracti128	$0x1, %ymm5, %xmm0
               	vpermilps	$0x3, %xmm0, %xmm1 # xmm1 = xmm0[3,0,0,0]
               	vextracti128	$0x1, %ymm6, %xmm0
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vmulss	%xmm0, %xmm1, %xmm0
               	vmovss	%xmm0, -0x4(%rbp)
               	xorl	%eax, %eax
               	vzeroupper
               	movzbq	(%rsp,%rax), %rdx
               	movzbq	-0x20(%rbp,%rax), %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vmovaps	%xmm2, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, (%rsp)
               	vpermilps	$0x1, %xmm2, %xmm0 # xmm0 = xmm2[1,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x4(%rsp)
               	vpermilps	$0x2, %xmm2, %xmm0 # xmm0 = xmm2[2,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x8(%rsp)
               	vpermilps	$0x3, %xmm2, %xmm0 # xmm0 = xmm2[3,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0xc(%rsp)
               	movzbq	(%rsp), %rcx
               	movzbq	0x1(%rsp), %rdx
               	movzbq	0x2(%rsp), %rsi
               	movzbq	0x3(%rsp), %rdi
               	movzbq	0x4(%rsp), %r8
               	movzbq	0x5(%rsp), %r9
               	movzbq	0x6(%rsp), %r10
               	movzbq	0x7(%rsp), %r11
               	movq	%r10, -0x78(%rbp)
               	movzbq	0x8(%rsp), %r10
               	movq	%r10, -0x28(%rbp)
               	movzbq	0x9(%rsp), %r10
               	movq	%r10, -0x30(%rbp)
               	movzbq	0xa(%rsp), %r10
               	movq	%r10, -0x38(%rbp)
               	movzbq	0xb(%rsp), %r10
               	movq	%r10, -0x40(%rbp)
               	movzbq	0xc(%rsp), %r10
               	movq	%r10, -0x48(%rbp)
               	movzbq	0xd(%rsp), %r10
               	movq	%r10, -0x50(%rbp)
               	movzbq	0xe(%rsp), %r10
               	movq	%r10, -0x58(%rbp)
               	movzbq	0xf(%rsp), %r10
               	movq	%r10, -0x60(%rbp)
               	vmovaps	%xmm2, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0x10(%rbp)
               	vpermilps	$0x1, %xmm2, %xmm0 # xmm0 = xmm2[1,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0xc(%rbp)
               	vpermilps	$0x2, %xmm2, %xmm0 # xmm0 = xmm2[2,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0x8(%rbp)
               	vpermilps	$0x3, %xmm2, %xmm0 # xmm0 = xmm2[3,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0x4(%rbp)
               	movzbq	-0x10(%rbp), %rax
               	cmpl	%eax, %ecx
               	movq	-0x78(%rbp), %r10
               	je	<addr>
               	movl	$0xb, %eax
               	leave
               	retq
               	movzbq	-0xf(%rbp), %rax
               	cmpl	%eax, %edx
               	jne	<addr>
               	movzbq	-0xe(%rbp), %rax
               	cmpl	%eax, %esi
               	jne	<addr>
               	movzbq	-0xd(%rbp), %rax
               	cmpl	%eax, %edi
               	jne	<addr>
               	movzbq	-0xc(%rbp), %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	movzbq	-0xb(%rbp), %rax
               	cmpl	%eax, %r9d
               	jne	<addr>
               	movzbq	-0xa(%rbp), %rax
               	cmpl	%eax, %r10d
               	jne	<addr>
               	movzbq	-0x9(%rbp), %rax
               	cmpl	%eax, %r11d
               	jne	<addr>
               	movzbq	-0x8(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x28(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x7(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x30(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x6(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x38(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x5(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x40(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x4(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x48(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x3(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x50(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x2(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x58(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x1(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x60(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	vmovaps	%xmm2, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, (%rsp)
               	vpermilps	$0x1, %xmm2, %xmm0 # xmm0 = xmm2[1,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x4(%rsp)
               	vpermilps	$0x2, %xmm2, %xmm0 # xmm0 = xmm2[2,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x8(%rsp)
               	vpermilps	$0x3, %xmm2, %xmm0 # xmm0 = xmm2[3,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0xc(%rsp)
               	movzbq	(%rsp), %rcx
               	movzbq	0x1(%rsp), %rdx
               	movzbq	0x2(%rsp), %rsi
               	movzbq	0x3(%rsp), %rdi
               	movzbq	0x4(%rsp), %r8
               	movzbq	0x5(%rsp), %r9
               	movzbq	0x6(%rsp), %r10
               	movzbq	0x7(%rsp), %r11
               	movq	%r10, -0x78(%rbp)
               	movzbq	0x8(%rsp), %r10
               	movq	%r10, -0x28(%rbp)
               	movzbq	0x9(%rsp), %r10
               	movq	%r10, -0x30(%rbp)
               	movzbq	0xa(%rsp), %r10
               	movq	%r10, -0x38(%rbp)
               	movzbq	0xb(%rsp), %r10
               	movq	%r10, -0x40(%rbp)
               	movzbq	0xc(%rsp), %r10
               	movq	%r10, -0x48(%rbp)
               	movzbq	0xd(%rsp), %r10
               	movq	%r10, -0x50(%rbp)
               	movzbq	0xe(%rsp), %r10
               	movq	%r10, -0x58(%rbp)
               	movzbq	0xf(%rsp), %r10
               	movq	%r10, -0x60(%rbp)
               	vmovaps	%xmm2, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0x10(%rbp)
               	vpermilps	$0x1, %xmm2, %xmm0 # xmm0 = xmm2[1,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0xc(%rbp)
               	vpermilps	$0x2, %xmm2, %xmm0 # xmm0 = xmm2[2,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0x8(%rbp)
               	vpermilps	$0x3, %xmm2, %xmm0 # xmm0 = xmm2[3,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0x4(%rbp)
               	movzbq	-0x10(%rbp), %rax
               	cmpl	%eax, %ecx
               	movq	-0x78(%rbp), %r10
               	je	<addr>
               	movl	$0xc, %eax
               	leave
               	retq
               	movzbq	-0xf(%rbp), %rax
               	cmpl	%eax, %edx
               	jne	<addr>
               	movzbq	-0xe(%rbp), %rax
               	cmpl	%eax, %esi
               	jne	<addr>
               	movzbq	-0xd(%rbp), %rax
               	cmpl	%eax, %edi
               	jne	<addr>
               	movzbq	-0xc(%rbp), %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	movzbq	-0xb(%rbp), %rax
               	cmpl	%eax, %r9d
               	jne	<addr>
               	movzbq	-0xa(%rbp), %rax
               	cmpl	%eax, %r10d
               	jne	<addr>
               	movzbq	-0x9(%rbp), %rax
               	cmpl	%eax, %r11d
               	jne	<addr>
               	movzbq	-0x8(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x28(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x7(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x30(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x6(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x38(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x5(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x40(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x4(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x48(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x3(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x50(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x2(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x58(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x1(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x60(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	vmovapd	%xmm7, %xmm0
               	vdivsd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rsi
               	vpermilpd	$0x1, %xmm7, %xmm0 # xmm0 = xmm7[1,0]
               	vdivsd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rdi
               	movl	%esi, %r10d
               	andl	$0xff, %r10d
               	movq	%r10, -0x68(%rbp)
               	movq	%rsi, %r8
               	shrq	$0x8, %r8
               	andl	$0xff, %r8d
               	movq	%rsi, %r9
               	shrq	$0x10, %r9
               	andl	$0xff, %r9d
               	movq	%rsi, %r10
               	shrq	$0x18, %r10
               	andl	$0xff, %r10d
               	movq	%rsi, %r11
               	shrq	$0x20, %r11
               	andl	$0xff, %r11d
               	movq	%r10, -0x78(%rbp)
               	movq	%rsi, %r10
               	shrq	$0x28, %r10
               	movq	%r10, -0x28(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x28(%rbp)
               	movq	%rsi, %r10
               	shrq	$0x30, %r10
               	movq	%r10, -0x30(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x30(%rbp)
               	shrq	$0x38, %rsi
               	movl	%edi, %r10d
               	andl	$0xff, %r10d
               	movq	%r10, -0x70(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x8, %r10
               	movq	%r10, -0x38(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x38(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x10, %r10
               	movq	%r10, -0x40(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x40(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x18, %r10
               	movq	%r10, -0x48(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x48(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x20, %r10
               	movq	%r10, -0x50(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x50(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x28, %r10
               	movq	%r10, -0x58(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x58(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x30, %r10
               	movq	%r10, -0x60(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x60(%rbp)
               	shrq	$0x38, %rdi
               	vmovapd	%xmm7, %xmm0
               	vdivsd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	vpermilpd	$0x1, %xmm7, %xmm0 # xmm0 = xmm7[1,0]
               	vdivsd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rdx
               	movl	%ecx, %eax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x68(%rbp), %rax
               	cmpl	%r10d, %eax
               	movq	-0x78(%rbp), %r10
               	je	<addr>
               	movl	$0xd, %eax
               	leave
               	retq
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r9d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r10d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r11d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x28(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x30(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	shrq	$0x38, %rcx
               	cmpl	%ecx, %esi
               	jne	<addr>
               	movl	%edx, %eax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x70(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x38(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x40(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x48(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x50(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x58(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x60(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	shrq	$0x38, %rdx
               	cmpl	%edx, %edi
               	jne	<addr>
               	vmovapd	%xmm7, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rsi
               	vpermilpd	$0x1, %xmm7, %xmm0 # xmm0 = xmm7[1,0]
               	vaddsd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rdi
               	movl	%esi, %r10d
               	andl	$0xff, %r10d
               	movq	%r10, -0x68(%rbp)
               	movq	%rsi, %r8
               	shrq	$0x8, %r8
               	andl	$0xff, %r8d
               	movq	%rsi, %r9
               	shrq	$0x10, %r9
               	andl	$0xff, %r9d
               	movq	%rsi, %r10
               	shrq	$0x18, %r10
               	andl	$0xff, %r10d
               	movq	%rsi, %r11
               	shrq	$0x20, %r11
               	andl	$0xff, %r11d
               	movq	%r10, -0x78(%rbp)
               	movq	%rsi, %r10
               	shrq	$0x28, %r10
               	movq	%r10, -0x28(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x28(%rbp)
               	movq	%rsi, %r10
               	shrq	$0x30, %r10
               	movq	%r10, -0x30(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x30(%rbp)
               	shrq	$0x38, %rsi
               	movl	%edi, %r10d
               	andl	$0xff, %r10d
               	movq	%r10, -0x70(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x8, %r10
               	movq	%r10, -0x38(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x38(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x10, %r10
               	movq	%r10, -0x40(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x40(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x18, %r10
               	movq	%r10, -0x48(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x48(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x20, %r10
               	movq	%r10, -0x50(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x50(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x28, %r10
               	movq	%r10, -0x58(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x58(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x30, %r10
               	movq	%r10, -0x60(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x60(%rbp)
               	shrq	$0x38, %rdi
               	vmovapd	%xmm7, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	vpermilpd	$0x1, %xmm7, %xmm0 # xmm0 = xmm7[1,0]
               	vaddsd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rdx
               	movl	%ecx, %eax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x68(%rbp), %rax
               	cmpl	%r10d, %eax
               	movq	-0x78(%rbp), %r10
               	je	<addr>
               	movl	$0xe, %eax
               	leave
               	retq
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r9d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r10d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r11d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x28(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x30(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	shrq	$0x38, %rcx
               	cmpl	%ecx, %esi
               	jne	<addr>
               	movl	%edx, %eax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x70(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x38(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x40(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x48(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x50(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x58(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x60(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	shrq	$0x38, %rdx
               	cmpl	%edx, %edi
               	jne	<addr>
               	vmulps	%xmm4, %xmm2, %xmm0
               	vmovups	%xmm0, 0x20(%rsp)
               	vmulps	%xmm4, %xmm2, %xmm1
               	vmovups	%xmm1, (%rsp)
               	vpextrb	$0x0, %xmm1, %ecx
               	movzbq	0x20(%rsp), %rax
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0xf, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm1, %ecx
               	movzbq	0x21(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x2, %xmm1, %ecx
               	movzbq	0x22(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x3, %xmm1, %ecx
               	movzbq	0x23(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x4, %xmm1, %ecx
               	movzbq	0x24(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x5, %xmm1, %ecx
               	movzbq	0x25(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movzbq	0x26(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rcx
               	movzbq	0x27(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movzbq	0x28(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movzbq	0x29(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movzbq	0x2a(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movzbq	0x2b(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movzbq	0x2c(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movzbq	0x2d(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movzbq	0x2e(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rcx
               	movzbq	0x2f(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vaddps	%xmm4, %xmm2, %xmm0
               	vmovups	%xmm0, 0x20(%rsp)
               	vaddps	%xmm4, %xmm2, %xmm1
               	vmovups	%xmm1, (%rsp)
               	vpextrb	$0x0, %xmm1, %ecx
               	movzbq	0x20(%rsp), %rax
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0x10, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm1, %ecx
               	movzbq	0x21(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x2, %xmm1, %ecx
               	movzbq	0x22(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x3, %xmm1, %ecx
               	movzbq	0x23(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x4, %xmm1, %ecx
               	movzbq	0x24(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x5, %xmm1, %ecx
               	movzbq	0x25(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movzbq	0x26(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rcx
               	movzbq	0x27(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movzbq	0x28(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movzbq	0x29(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movzbq	0x2a(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movzbq	0x2b(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movzbq	0x2c(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movzbq	0x2d(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movzbq	0x2e(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rcx
               	movzbq	0x2f(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vdivpd	%xmm8, %xmm7, %xmm0
               	vmovups	%xmm0, 0x20(%rsp)
               	vdivpd	%xmm8, %xmm7, %xmm1
               	vmovups	%xmm1, (%rsp)
               	vpextrb	$0x0, %xmm1, %ecx
               	movzbq	0x20(%rsp), %rax
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0x11, %eax
               	leave
               	retq
               	vpextrb	$0x1, %xmm1, %ecx
               	movzbq	0x21(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x2, %xmm1, %ecx
               	movzbq	0x22(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x3, %xmm1, %ecx
               	movzbq	0x23(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x4, %xmm1, %ecx
               	movzbq	0x24(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vpextrb	$0x5, %xmm1, %ecx
               	movzbq	0x25(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movzbq	0x26(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rcx
               	movzbq	0x27(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movzbq	0x28(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movzbq	0x29(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movzbq	0x2a(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movzbq	0x2b(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movzbq	0x2c(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movzbq	0x2d(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movzbq	0x2e(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rcx
               	movzbq	0x2f(%rsp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	vmovups	%xmm2, 0x20(%rsp)
               	vmovaps	%xmm2, %xmm0
               	vmulss	<rip>, %xmm0, %xmm6
               	vpermilps	$0x1, %xmm2, %xmm0 # xmm0 = xmm2[1,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm5
               	vpermilps	$0x2, %xmm2, %xmm0 # xmm0 = xmm2[2,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm3
               	vpermilps	$0x3, %xmm2, %xmm0 # xmm0 = xmm2[3,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm1
               	vmovss	%xmm6, 0x20(%rsp)
               	vmovss	%xmm5, 0x24(%rsp)
               	vmovss	%xmm3, 0x28(%rsp)
               	vmovss	%xmm1, 0x2c(%rsp)
               	vmovaps	%xmm2, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, (%rsp)
               	vpermilps	$0x1, %xmm2, %xmm0 # xmm0 = xmm2[1,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x4(%rsp)
               	vpermilps	$0x2, %xmm2, %xmm0 # xmm0 = xmm2[2,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x8(%rsp)
               	vpermilps	$0x3, %xmm2, %xmm0 # xmm0 = xmm2[3,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0xc(%rsp)
               	movzbq	(%rsp), %rcx
               	movzbq	0x1(%rsp), %rdx
               	movzbq	0x2(%rsp), %rsi
               	movzbq	0x3(%rsp), %rdi
               	movzbq	0x4(%rsp), %r8
               	movzbq	0x5(%rsp), %r9
               	movzbq	0x6(%rsp), %r10
               	movzbq	0x7(%rsp), %r11
               	movq	%r10, -0x78(%rbp)
               	movzbq	0x8(%rsp), %r10
               	movq	%r10, -0x28(%rbp)
               	movzbq	0x9(%rsp), %r10
               	movq	%r10, -0x30(%rbp)
               	movzbq	0xa(%rsp), %r10
               	movq	%r10, -0x38(%rbp)
               	movzbq	0xb(%rsp), %r10
               	movq	%r10, -0x40(%rbp)
               	movzbq	0xc(%rsp), %r10
               	movq	%r10, -0x48(%rbp)
               	movzbq	0xd(%rsp), %r10
               	movq	%r10, -0x50(%rbp)
               	movzbq	0xe(%rsp), %r10
               	movq	%r10, -0x58(%rbp)
               	movzbq	0xf(%rsp), %r10
               	movq	%r10, -0x60(%rbp)
               	movzbq	0x20(%rsp), %rax
               	cmpl	%ecx, %eax
               	movq	-0x78(%rbp), %r10
               	je	<addr>
               	movl	$0x12, %eax
               	leave
               	retq
               	movzbq	0x21(%rsp), %rax
               	cmpl	%edx, %eax
               	jne	<addr>
               	movzbq	0x22(%rsp), %rax
               	cmpl	%esi, %eax
               	jne	<addr>
               	movzbq	0x23(%rsp), %rax
               	cmpl	%edi, %eax
               	jne	<addr>
               	movzbq	0x24(%rsp), %rax
               	cmpl	%r8d, %eax
               	jne	<addr>
               	movzbq	0x25(%rsp), %rax
               	cmpl	%r9d, %eax
               	jne	<addr>
               	movzbq	0x26(%rsp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	0x27(%rsp), %rax
               	cmpl	%r11d, %eax
               	jne	<addr>
               	movzbq	0x28(%rsp), %rax
               	cmpl	-0x28(%rbp), %eax
               	jne	<addr>
               	movzbq	0x29(%rsp), %rax
               	cmpl	-0x30(%rbp), %eax
               	jne	<addr>
               	movzbq	0x2a(%rsp), %rax
               	cmpl	-0x38(%rbp), %eax
               	jne	<addr>
               	movzbq	0x2b(%rsp), %rax
               	cmpl	-0x40(%rbp), %eax
               	jne	<addr>
               	movzbq	0x2c(%rsp), %rax
               	cmpl	-0x48(%rbp), %eax
               	jne	<addr>
               	movzbq	0x2d(%rsp), %rax
               	cmpl	-0x50(%rbp), %eax
               	jne	<addr>
               	movzbq	0x2e(%rsp), %rax
               	cmpl	-0x58(%rbp), %eax
               	jne	<addr>
               	movzbq	0x2f(%rsp), %rax
               	cmpl	-0x60(%rbp), %eax
               	jne	<addr>
               	vmovaps	%xmm2, %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, (%rsp)
               	vpermilps	$0x1, %xmm2, %xmm0 # xmm0 = xmm2[1,0,0,0]
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x4(%rsp)
               	vpermilps	$0x2, %xmm2, %xmm0 # xmm0 = xmm2[2,0,0,0]
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x8(%rsp)
               	vpermilps	$0x3, %xmm2, %xmm0 # xmm0 = xmm2[3,0,0,0]
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0xc(%rsp)
               	movzbq	(%rsp), %rcx
               	movzbq	0x1(%rsp), %rdx
               	movzbq	0x2(%rsp), %rsi
               	movzbq	0x3(%rsp), %r8
               	movzbq	0x4(%rsp), %r9
               	movzbq	0x5(%rsp), %r10
               	movzbq	0x6(%rsp), %r11
               	movq	%r10, -0x78(%rbp)
               	movzbq	0x7(%rsp), %r10
               	movq	%r10, -0x28(%rbp)
               	movzbq	0x8(%rsp), %r10
               	movq	%r10, -0x30(%rbp)
               	movzbq	0x9(%rsp), %r10
               	movq	%r10, -0x38(%rbp)
               	movzbq	0xa(%rsp), %r10
               	movq	%r10, -0x40(%rbp)
               	movzbq	0xb(%rsp), %r10
               	movq	%r10, -0x48(%rbp)
               	movzbq	0xc(%rsp), %r10
               	movq	%r10, -0x50(%rbp)
               	movzbq	0xd(%rsp), %r10
               	movq	%r10, -0x58(%rbp)
               	movzbq	0xe(%rsp), %r10
               	movq	%r10, -0x60(%rbp)
               	movzbq	0xf(%rsp), %rdi
               	vmovaps	%xmm2, %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0x10(%rbp)
               	vpermilps	$0x1, %xmm2, %xmm0 # xmm0 = xmm2[1,0,0,0]
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0xc(%rbp)
               	vpermilps	$0x2, %xmm2, %xmm0 # xmm0 = xmm2[2,0,0,0]
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0x8(%rbp)
               	vpermilps	$0x3, %xmm2, %xmm0 # xmm0 = xmm2[3,0,0,0]
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, -0x4(%rbp)
               	movzbq	-0x10(%rbp), %rax
               	cmpl	%eax, %ecx
               	movq	-0x78(%rbp), %r10
               	je	<addr>
               	movl	$0x13, %eax
               	leave
               	retq
               	movzbq	-0xf(%rbp), %rax
               	cmpl	%eax, %edx
               	jne	<addr>
               	movzbq	-0xe(%rbp), %rax
               	cmpl	%eax, %esi
               	jne	<addr>
               	movzbq	-0xd(%rbp), %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	movzbq	-0xc(%rbp), %rax
               	cmpl	%eax, %r9d
               	jne	<addr>
               	movzbq	-0xb(%rbp), %rax
               	cmpl	%eax, %r10d
               	jne	<addr>
               	movzbq	-0xa(%rbp), %rax
               	cmpl	%eax, %r11d
               	jne	<addr>
               	movzbq	-0x9(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x28(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x8(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x30(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x7(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x38(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x6(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x40(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x5(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x48(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x4(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x50(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x3(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x58(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x2(%rbp), %rax
               	movq	%rax, %r10
               	movq	-0x60(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movzbq	-0x1(%rbp), %rax
               	cmpl	%eax, %edi
               	jne	<addr>
               	cmpl	$0x80, %edi
               	je	<addr>
               	movl	$0x14, %eax
               	leave
               	retq
               	vmovapd	%xmm7, %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rdx
               	vpermilpd	$0x1, %xmm7, %xmm0 # xmm0 = xmm7[1,0]
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rdi
               	movl	%edx, %r10d
               	andl	$0xff, %r10d
               	movq	%r10, -0x68(%rbp)
               	movq	%rdx, %r8
               	shrq	$0x8, %r8
               	andl	$0xff, %r8d
               	movq	%rdx, %r9
               	shrq	$0x10, %r9
               	andl	$0xff, %r9d
               	movq	%rdx, %r10
               	shrq	$0x18, %r10
               	andl	$0xff, %r10d
               	movq	%rdx, %r11
               	shrq	$0x20, %r11
               	andl	$0xff, %r11d
               	movq	%r10, -0x78(%rbp)
               	movq	%rdx, %r10
               	shrq	$0x28, %r10
               	movq	%r10, -0x28(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x28(%rbp)
               	movq	%rdx, %r10
               	shrq	$0x30, %r10
               	movq	%r10, -0x30(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x30(%rbp)
               	shrq	$0x38, %rdx
               	movl	%edi, %r10d
               	andl	$0xff, %r10d
               	movq	%r10, -0x70(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x8, %r10
               	movq	%r10, -0x38(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x38(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x10, %r10
               	movq	%r10, -0x40(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x40(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x18, %r10
               	movq	%r10, -0x48(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x48(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x20, %r10
               	movq	%r10, -0x50(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x50(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x28, %r10
               	movq	%r10, -0x58(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x58(%rbp)
               	movq	%rdi, %r10
               	shrq	$0x30, %r10
               	movq	%r10, -0x60(%rbp)
               	andl	$0xff, %r10d
               	movq	%r10, -0x60(%rbp)
               	shrq	$0x38, %rdi
               	vmovapd	%xmm7, %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	vpermilpd	$0x1, %xmm7, %xmm0 # xmm0 = xmm7[1,0]
               	vxorpd	<rip>, %xmm0, %xmm0
               	vmovq	%xmm0, %rsi
               	movl	%ecx, %eax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x68(%rbp), %rax
               	cmpl	%r10d, %eax
               	movq	-0x78(%rbp), %r10
               	je	<addr>
               	movl	$0x15, %eax
               	leave
               	retq
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r9d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r10d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	cmpl	%eax, %r11d
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x28(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rcx, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x30(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	shrq	$0x38, %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	movl	%esi, %eax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x70(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rsi, %rax
               	shrq	$0x8, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x38(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rsi, %rax
               	shrq	$0x10, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x40(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rsi, %rax
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x48(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rsi, %rax
               	shrq	$0x20, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x50(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rsi, %rax
               	shrq	$0x28, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x58(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	movq	%rsi, %rax
               	shrq	$0x30, %rax
               	andl	$0xff, %eax
               	movq	%rax, %r10
               	movq	-0x60(%rbp), %rax
               	cmpl	%r10d, %eax
               	jne	<addr>
               	shrq	$0x38, %rsi
               	cmpl	%esi, %edi
               	jne	<addr>
               	vaddps	%xmm4, %xmm2, %xmm1
               	vmovaps	%xmm1, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vinsertps	$0x0, %xmm0, %xmm0, %xmm3 # xmm3 = xmm0[0,1,2,3]
               	vpermilps	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vinsertps	$0x10, %xmm0, %xmm3, %xmm3 # xmm3 = xmm3[0],xmm0[0],xmm3[2,3]
               	vpermilps	$0x2, %xmm1, %xmm0 # xmm0 = xmm1[2,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vinsertps	$0x20, %xmm0, %xmm3, %xmm3 # xmm3 = xmm3[0,1],xmm0[0],xmm3[3]
               	vpermilps	$0x3, %xmm1, %xmm0 # xmm0 = xmm1[3,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vinsertps	$0x30, %xmm0, %xmm3, %xmm0 # xmm0 = xmm3[0,1,2],xmm0[0]
               	vsubps	%xmm2, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	vmovaps	%xmm2, %xmm1
               	vmovaps	%xmm4, %xmm0
               	vaddss	%xmm0, %xmm1, %xmm1
               	vmovaps	%xmm2, %xmm0
               	vfmsub231ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) - xmm0
               	vmovss	%xmm0, -0x10(%rbp)
               	vpermilps	$0x1, %xmm2, %xmm1 # xmm1 = xmm2[1,0,0,0]
               	vpermilps	$0x1, %xmm4, %xmm0 # xmm0 = xmm4[1,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm1
               	vpermilps	$0x1, %xmm2, %xmm0 # xmm0 = xmm2[1,0,0,0]
               	vfmsub231ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) - xmm0
               	vmovss	%xmm0, -0xc(%rbp)
               	vpermilps	$0x2, %xmm2, %xmm1 # xmm1 = xmm2[2,0,0,0]
               	vpermilps	$0x2, %xmm4, %xmm0 # xmm0 = xmm4[2,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm1
               	vpermilps	$0x2, %xmm2, %xmm0 # xmm0 = xmm2[2,0,0,0]
               	vfmsub231ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) - xmm0
               	vmovss	%xmm0, -0x8(%rbp)
               	vpermilps	$0x3, %xmm2, %xmm1 # xmm1 = xmm2[3,0,0,0]
               	vpermilps	$0x3, %xmm4, %xmm0 # xmm0 = xmm4[3,0,0,0]
               	vaddss	%xmm0, %xmm1, %xmm1
               	vpermilps	$0x3, %xmm2, %xmm0 # xmm0 = xmm2[3,0,0,0]
               	vfmsub231ss	<rip>, %xmm1, %xmm0 # xmm0 = (xmm1 * mem) - xmm0
               	vmovss	%xmm0, -0x4(%rbp)
               	movzbq	(%rsp), %rcx
               	movzbq	-0x10(%rbp), %rax
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0x16, %eax
               	leave
               	retq
               	movzbq	0x1(%rsp), %rcx
               	movzbq	-0xf(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x2(%rsp), %rcx
               	movzbq	-0xe(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x3(%rsp), %rcx
               	movzbq	-0xd(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x4(%rsp), %rcx
               	movzbq	-0xc(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x5(%rsp), %rcx
               	movzbq	-0xb(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x6(%rsp), %rcx
               	movzbq	-0xa(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x7(%rsp), %rcx
               	movzbq	-0x9(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x8(%rsp), %rcx
               	movzbq	-0x8(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0x9(%rsp), %rcx
               	movzbq	-0x7(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xa(%rsp), %rcx
               	movzbq	-0x6(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xb(%rsp), %rcx
               	movzbq	-0x5(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xc(%rsp), %rcx
               	movzbq	-0x4(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xd(%rsp), %rcx
               	movzbq	-0x3(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xe(%rsp), %rcx
               	movzbq	-0x2(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movzbq	0xf(%rsp), %rcx
               	movzbq	-0x1(%rbp), %rax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	$0xa, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x9, %eax
               	leave
               	retq
