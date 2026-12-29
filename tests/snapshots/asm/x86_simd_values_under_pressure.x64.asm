
x86_simd_values_under_pressure.x64:	file format elf64-x86-64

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
               	subq	$0x448, %rsp            # imm = 0x448
               	xorl	%ecx, %ecx
               	leaq	0x1c0(%rsp), %rax
               	movq	%rcx, %rdi
               	shlq	$0x4, %rdi
               	leaq	(%rax,%rdi), %rdx
               	movl	%ecx, %esi
               	shll	$0x2, %esi
               	leal	0x1(%rsi), %eax
               	imull	$0x9e3779b9, %eax, %eax # imm = 0x9E3779B9
               	movl	%eax, (%rdx)
               	leal	0x2(%rsi), %eax
               	imull	$0x9e3779b9, %eax, %eax # imm = 0x9E3779B9
               	movl	%eax, 0x4(%rdx)
               	leal	0x3(%rsi), %eax
               	imull	$0x9e3779b9, %eax, %eax # imm = 0x9E3779B9
               	movl	%eax, 0x8(%rdx)
               	leal	0x4(%rsi), %eax
               	imull	$0x9e3779b9, %eax, %eax # imm = 0x9E3779B9
               	movl	%eax, 0xc(%rdx)
               	leaq	(%rsp), %rax
               	addq	%rdi, %rax
               	movups	(%rdx), %xmm0
               	movups	%xmm0, (%rax)
               	incq	%rcx
               	cmpl	$0x14, %ecx
               	jl	<addr>
               	movups	0x30(%rsp), %xmm0
               	vpslld	$0x7, %xmm0, %xmm1
               	movups	(%rsp), %xmm0
               	movups	0x130(%rsp), %xmm3
               	vpaddd	%xmm3, %xmm0, %xmm4
               	movups	0x10(%rsp), %xmm0
               	vpxor	%xmm4, %xmm0, %xmm5
               	movups	0x20(%rsp), %xmm0
               	vpsubd	%xmm5, %xmm0, %xmm6
               	vpsrld	$0x19, %xmm6, %xmm0
               	vpor	%xmm0, %xmm1, %xmm14
               	movups	%xmm14, 0x160(%rsp)
               	movups	0x70(%rsp), %xmm0
               	pshufd	$0x1b, %xmm0, %xmm7     # xmm7 = xmm0[3,2,1,0]
               	movups	0x80(%rsp), %xmm0
               	vpmulld	%xmm7, %xmm0, %xmm8
               	pextrd	$0x2, %xmm8, %eax
               	movslq	%eax, %rax
               	movups	0x90(%rsp), %xmm0
               	movapd	%xmm0, %xmm9
               	pinsrd	$0x1, %eax, %xmm9
               	movups	0xa0(%rsp), %xmm0
               	vpmaxud	%xmm9, %xmm0, %xmm10
               	movups	0xb0(%rsp), %xmm0
               	vpminsd	%xmm10, %xmm0, %xmm11
               	movups	0xc0(%rsp), %xmm0
               	vpunpckldq	%xmm11, %xmm0, %xmm12 # xmm12 = xmm0[0],xmm11[0],xmm0[1],xmm11[1]
               	movups	0xd0(%rsp), %xmm0
               	vpaddd	%xmm12, %xmm0, %xmm13
               	movups	0xe0(%rsp), %xmm0
               	vpxor	%xmm0, %xmm13, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	movups	0x100(%rsp), %xmm0
               	movups	0x1b0(%rsp), %xmm15
               	vpsubd	%xmm15, %xmm0, %xmm14
               	movups	%xmm14, 0x1a0(%rsp)
               	movups	0x110(%rsp), %xmm0
               	movups	0x1a0(%rsp), %xmm15
               	vpaddd	%xmm15, %xmm0, %xmm14
               	movups	%xmm14, 0x190(%rsp)
               	movups	0x120(%rsp), %xmm0
               	movups	0x190(%rsp), %xmm15
               	vpxor	%xmm15, %xmm0, %xmm2
               	vpaddd	%xmm2, %xmm3, %xmm3
               	vpaddd	%xmm3, %xmm4, %xmm4
               	vpxor	%xmm4, %xmm5, %xmm5
               	vpsubd	%xmm5, %xmm6, %xmm6
               	movups	0x160(%rsp), %xmm14
               	vpslld	$0x7, %xmm14, %xmm1
               	vpsrld	$0x19, %xmm6, %xmm0
               	vpor	%xmm0, %xmm1, %xmm14
               	movups	%xmm14, 0x170(%rsp)
               	pshufd	$0x1b, %xmm7, %xmm7     # xmm7 = xmm7[3,2,1,0]
               	vpmulld	%xmm7, %xmm8, %xmm8
               	pextrd	$0x2, %xmm8, %eax
               	movslq	%eax, %rax
               	pinsrd	$0x1, %eax, %xmm9
               	vpmaxud	%xmm9, %xmm10, %xmm10
               	vpminsd	%xmm10, %xmm11, %xmm11
               	vpunpckldq	%xmm11, %xmm12, %xmm12 # xmm12 = xmm12[0],xmm11[0],xmm12[1],xmm11[1]
               	vpaddd	%xmm12, %xmm13, %xmm13
               	movups	0x1b0(%rsp), %xmm15
               	vpxor	%xmm15, %xmm13, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	movups	0x1a0(%rsp), %xmm14
               	movups	0x1b0(%rsp), %xmm15
               	vpsubd	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x1a0(%rsp)
               	movups	0x190(%rsp), %xmm14
               	movups	0x1a0(%rsp), %xmm15
               	vpaddd	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x190(%rsp)
               	movups	0x190(%rsp), %xmm15
               	vpxor	%xmm15, %xmm2, %xmm2
               	vpaddd	%xmm2, %xmm3, %xmm3
               	vpaddd	%xmm3, %xmm4, %xmm4
               	vpxor	%xmm4, %xmm5, %xmm5
               	vpsubd	%xmm5, %xmm6, %xmm6
               	movups	0x170(%rsp), %xmm14
               	vpslld	$0x7, %xmm14, %xmm1
               	vpsrld	$0x19, %xmm6, %xmm0
               	vpor	%xmm0, %xmm1, %xmm14
               	movups	%xmm14, 0x180(%rsp)
               	pshufd	$0x1b, %xmm7, %xmm7     # xmm7 = xmm7[3,2,1,0]
               	vpmulld	%xmm7, %xmm8, %xmm8
               	pextrd	$0x2, %xmm8, %eax
               	movslq	%eax, %rax
               	pinsrd	$0x1, %eax, %xmm9
               	vpmaxud	%xmm9, %xmm10, %xmm10
               	vpminsd	%xmm10, %xmm11, %xmm11
               	vpunpckldq	%xmm11, %xmm12, %xmm12 # xmm12 = xmm12[0],xmm11[0],xmm12[1],xmm11[1]
               	vpaddd	%xmm12, %xmm13, %xmm13
               	movups	0x1b0(%rsp), %xmm15
               	vpxor	%xmm15, %xmm13, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	movups	0x1a0(%rsp), %xmm14
               	movups	0x1b0(%rsp), %xmm15
               	vpsubd	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x1a0(%rsp)
               	movups	0x190(%rsp), %xmm14
               	movups	0x1a0(%rsp), %xmm15
               	vpaddd	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x190(%rsp)
               	movups	0x190(%rsp), %xmm15
               	vpxor	%xmm15, %xmm2, %xmm14
               	movups	%xmm14, 0x150(%rsp)
               	movups	0x150(%rsp), %xmm15
               	vpaddd	%xmm15, %xmm3, %xmm3
               	vpaddd	%xmm3, %xmm4, %xmm4
               	vpxor	%xmm4, %xmm5, %xmm5
               	vpsubd	%xmm5, %xmm6, %xmm6
               	movups	0x180(%rsp), %xmm14
               	vpslld	$0x7, %xmm14, %xmm1
               	vpsrld	$0x19, %xmm6, %xmm0
               	vpor	%xmm0, %xmm1, %xmm14
               	movups	%xmm14, 0x140(%rsp)
               	movups	0x40(%rsp), %xmm0
               	movups	0x160(%rsp), %xmm15
               	vpand	%xmm15, %xmm0, %xmm1
               	movups	0x50(%rsp), %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm2
               	movups	0x170(%rsp), %xmm15
               	vpand	%xmm15, %xmm1, %xmm0
               	vpaddd	%xmm2, %xmm0, %xmm2
               	movups	0x180(%rsp), %xmm15
               	vpand	%xmm15, %xmm0, %xmm1
               	movl	$0x3, %eax
               	movups	0x60(%rsp), %xmm0
               	movq	%rax, %xmm14
               	pslld	%xmm14, %xmm0
               	movq	%rax, %xmm14
               	pslld	%xmm14, %xmm0
               	movq	%rax, %xmm14
               	pslld	%xmm14, %xmm0
               	vmovq	%rax, %xmm14
               	vpslld	%xmm14, %xmm0, %xmm15
               	movups	%xmm15, 0x180(%rsp)
               	pshufd	$0x1b, %xmm7, %xmm7     # xmm7 = xmm7[3,2,1,0]
               	vpmulld	%xmm7, %xmm8, %xmm8
               	pextrd	$0x2, %xmm8, %eax
               	movslq	%eax, %rax
               	pinsrd	$0x1, %eax, %xmm9
               	vpaddd	%xmm2, %xmm1, %xmm0
               	movups	0x140(%rsp), %xmm15
               	vpand	%xmm15, %xmm1, %xmm1
               	vpaddd	%xmm0, %xmm1, %xmm2
               	movups	0xf0(%rsp), %xmm0
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	vpcmpeqd	%xmm0, %xmm0, %xmm14
               	movups	%xmm14, 0x170(%rsp)
               	vpmaxud	%xmm9, %xmm10, %xmm10
               	vpminsd	%xmm10, %xmm11, %xmm11
               	vpunpckldq	%xmm11, %xmm12, %xmm12 # xmm12 = xmm12[0],xmm11[0],xmm12[1],xmm11[1]
               	vpaddd	%xmm12, %xmm13, %xmm13
               	movups	0x1b0(%rsp), %xmm15
               	vpxor	%xmm15, %xmm13, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	movups	0x1a0(%rsp), %xmm14
               	movups	0x1b0(%rsp), %xmm15
               	vpsubd	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x1a0(%rsp)
               	movups	0x190(%rsp), %xmm14
               	movups	0x1a0(%rsp), %xmm15
               	vpaddd	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x190(%rsp)
               	movups	0x150(%rsp), %xmm14
               	movups	0x190(%rsp), %xmm15
               	vpxor	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x160(%rsp)
               	movups	0x160(%rsp), %xmm15
               	vpaddd	%xmm15, %xmm3, %xmm3
               	xorl	%edx, %edx
               	leaq	0x300(%rsp), %rax
               	movq	%rdx, %rcx
               	shlq	$0x4, %rcx
               	leaq	(%rax,%rcx), %rsi
               	leaq	0x1c0(%rsp), %rax
               	addq	%rcx, %rax
               	movups	(%rax), %xmm0
               	movups	%xmm0, (%rsi)
               	incq	%rdx
               	cmpl	$0x14, %edx
               	jl	<addr>
               	xorl	%r11d, %r11d
               	movl	%cs:0x300(%rsp), %ecx
               	movl	%ecx, %edx
               	addl	0x430(%rsp), %edx
               	movl	%edx, 0x300(%rsp)
               	movl	0x304(%rsp), %ecx
               	movl	%ecx, %esi
               	addl	0x434(%rsp), %esi
               	movl	%esi, 0x304(%rsp)
               	movl	0x308(%rsp), %ecx
               	movl	%ecx, %edi
               	addl	0x438(%rsp), %edi
               	movl	%edi, 0x308(%rsp)
               	movl	0x30c(%rsp), %ecx
               	movl	%ecx, %r8d
               	addl	0x43c(%rsp), %r8d
               	movl	%r8d, 0x30c(%rsp)
               	movl	%edx, %ecx
               	xorl	0x310(%rsp), %ecx
               	movl	%ecx, 0x310(%rsp)
               	movl	%esi, %edx
               	xorl	0x314(%rsp), %edx
               	movl	%edx, 0x314(%rsp)
               	movl	%edi, %esi
               	xorl	0x318(%rsp), %esi
               	movl	%esi, 0x318(%rsp)
               	movl	%r8d, %edi
               	xorl	0x31c(%rsp), %edi
               	movl	%edi, 0x31c(%rsp)
               	movl	0x320(%rsp), %eax
               	subl	%ecx, %eax
               	movl	%eax, 0x320(%rsp)
               	movl	%eax, %r8d
               	movl	0x324(%rsp), %eax
               	subl	%edx, %eax
               	movl	%eax, 0x324(%rsp)
               	movl	%eax, %edx
               	movl	0x328(%rsp), %eax
               	subl	%esi, %eax
               	movl	%eax, 0x328(%rsp)
               	movl	%eax, %r9d
               	movl	0x32c(%rsp), %eax
               	subl	%edi, %eax
               	movl	%eax, 0x32c(%rsp)
               	movl	%eax, %r10d
               	movl	0x330(%rsp), %edi
               	shll	$0x7, %edi
               	shrq	$0x19, %r8
               	orl	%r8d, %edi
               	movl	%edi, 0x330(%rsp)
               	movl	0x334(%rsp), %esi
               	shll	$0x7, %esi
               	shrq	$0x19, %rdx
               	orl	%edx, %esi
               	movl	%esi, 0x334(%rsp)
               	movl	0x338(%rsp), %edx
               	shll	$0x7, %edx
               	shrq	$0x19, %r9
               	orl	%r9d, %edx
               	movl	%edx, 0x338(%rsp)
               	movl	0x33c(%rsp), %ecx
               	shll	$0x7, %ecx
               	shrq	$0x19, %r10
               	orl	%r10d, %ecx
               	movl	%ecx, 0x33c(%rsp)
               	movl	%edi, %r8d
               	andl	0x340(%rsp), %r8d
               	movl	%r8d, 0x340(%rsp)
               	movl	%esi, %edi
               	andl	0x344(%rsp), %edi
               	movl	%edi, 0x344(%rsp)
               	movl	%edx, %esi
               	andl	0x348(%rsp), %esi
               	movl	%esi, 0x348(%rsp)
               	movl	%ecx, %edx
               	andl	0x34c(%rsp), %edx
               	movl	%edx, 0x34c(%rsp)
               	addl	%r8d, 0x350(%rsp)
               	addl	%edi, 0x354(%rsp)
               	addl	%esi, 0x358(%rsp)
               	addl	%edx, 0x35c(%rsp)
               	movl	0x360(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x360(%rsp)
               	movl	0x364(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x364(%rsp)
               	movl	0x368(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x368(%rsp)
               	movl	0x36c(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x36c(%rsp)
               	movl	0x37c(%rsp), %edi
               	movl	0x378(%rsp), %ecx
               	movl	0x374(%rsp), %esi
               	movl	0x370(%rsp), %edx
               	movl	%edi, 0x370(%rsp)
               	movl	%ecx, 0x374(%rsp)
               	movl	%esi, 0x378(%rsp)
               	movl	%edx, 0x37c(%rsp)
               	movl	%edi, %eax
               	imull	0x380(%rsp), %eax
               	movl	%eax, 0x380(%rsp)
               	movl	%ecx, %eax
               	imull	0x384(%rsp), %eax
               	movl	%eax, 0x384(%rsp)
               	movl	%esi, %ecx
               	imull	0x388(%rsp), %ecx
               	movl	%ecx, 0x388(%rsp)
               	movl	%edx, %eax
               	imull	0x38c(%rsp), %eax
               	movl	%eax, 0x38c(%rsp)
               	movl	%ecx, 0x394(%rsp)
               	movl	0x3a0(%rsp), %edx
               	movl	0x390(%rsp), %eax
               	cmpl	%eax, %edx
               	cmovaq	%rdx, %rax
               	movl	%eax, 0x3a0(%rsp)
               	movl	0x3a4(%rsp), %edx
               	movl	0x394(%rsp), %eax
               	cmpl	%eax, %edx
               	cmovaq	%rdx, %rax
               	movl	%eax, 0x3a4(%rsp)
               	movl	0x3a8(%rsp), %edx
               	movl	0x398(%rsp), %eax
               	cmpl	%eax, %edx
               	cmovaq	%rdx, %rax
               	movl	%eax, 0x3a8(%rsp)
               	movl	0x3ac(%rsp), %edx
               	movl	0x39c(%rsp), %eax
               	cmpl	%eax, %edx
               	cmovaq	%rdx, %rax
               	movl	%eax, 0x3ac(%rsp)
               	movl	0x3b0(%rsp), %edx
               	movl	0x3a0(%rsp), %ecx
               	cmpl	%ecx, %edx
               	cmovlq	%rdx, %rcx
               	movl	%ecx, 0x3b0(%rsp)
               	movl	0x3b4(%rsp), %edx
               	movl	0x3a4(%rsp), %ecx
               	cmpl	%ecx, %edx
               	cmovlq	%rdx, %rcx
               	movl	%ecx, 0x3b4(%rsp)
               	movl	0x3b8(%rsp), %edx
               	movl	0x3a8(%rsp), %ecx
               	cmpl	%ecx, %edx
               	cmovlq	%rdx, %rcx
               	movl	%ecx, 0x3b8(%rsp)
               	movl	0x3bc(%rsp), %edx
               	movl	0x3ac(%rsp), %ecx
               	cmpl	%ecx, %edx
               	cmovlq	%rdx, %rcx
               	movl	%ecx, 0x3bc(%rsp)
               	movl	0x3c0(%rsp), %ecx
               	movl	0x3b0(%rsp), %edx
               	movl	0x3c4(%rsp), %esi
               	movl	0x3b4(%rsp), %r9d
               	movl	%ecx, 0x3c0(%rsp)
               	movl	%edx, 0x3c4(%rsp)
               	movl	%esi, 0x3c8(%rsp)
               	movl	%r9d, 0x3cc(%rsp)
               	addl	0x3d0(%rsp), %ecx
               	movl	%ecx, 0x3d0(%rsp)
               	movl	%edx, %edi
               	addl	0x3d4(%rsp), %edi
               	movl	%edi, 0x3d4(%rsp)
               	movl	%esi, %r8d
               	addl	0x3d8(%rsp), %r8d
               	movl	%r8d, 0x3d8(%rsp)
               	addl	0x3dc(%rsp), %r9d
               	movl	%r9d, 0x3dc(%rsp)
               	movl	%ecx, %edx
               	xorl	0x3e0(%rsp), %edx
               	movl	%edx, 0x3e0(%rsp)
               	movl	%edi, %esi
               	xorl	0x3e4(%rsp), %esi
               	movl	%esi, 0x3e4(%rsp)
               	movl	%r8d, %edi
               	xorl	0x3e8(%rsp), %edi
               	movl	%edi, 0x3e8(%rsp)
               	movl	%r9d, %r8d
               	xorl	0x3ec(%rsp), %r8d
               	movl	%r8d, 0x3ec(%rsp)
               	movq	$-0x1, 0x3f0(%rsp)
               	movq	$-0x1, 0x3f8(%rsp)
               	movl	0x400(%rsp), %ecx
               	subl	%edx, %ecx
               	movl	%ecx, 0x400(%rsp)
               	movl	0x404(%rsp), %edx
               	subl	%esi, %edx
               	movl	%edx, 0x404(%rsp)
               	movl	0x408(%rsp), %esi
               	subl	%edi, %esi
               	movl	%esi, 0x408(%rsp)
               	movl	0x40c(%rsp), %edi
               	subl	%r8d, %edi
               	movl	%edi, 0x40c(%rsp)
               	addl	0x410(%rsp), %ecx
               	movl	%ecx, 0x410(%rsp)
               	addl	0x414(%rsp), %edx
               	movl	%edx, 0x414(%rsp)
               	movl	%esi, %r8d
               	addl	0x418(%rsp), %r8d
               	movl	%r8d, 0x418(%rsp)
               	movl	%edi, %r9d
               	addl	0x41c(%rsp), %r9d
               	movl	%r9d, 0x41c(%rsp)
               	movl	%ecx, %edi
               	xorl	0x420(%rsp), %edi
               	movl	%edi, 0x420(%rsp)
               	movl	%edx, %esi
               	xorl	0x424(%rsp), %esi
               	movl	%esi, 0x424(%rsp)
               	movl	%r8d, %edx
               	xorl	0x428(%rsp), %edx
               	movl	%edx, 0x428(%rsp)
               	movl	%r9d, %ecx
               	xorl	0x42c(%rsp), %ecx
               	movl	%ecx, 0x42c(%rsp)
               	addl	%edi, 0x430(%rsp)
               	addl	%esi, 0x434(%rsp)
               	addl	%edx, 0x438(%rsp)
               	addl	%ecx, 0x43c(%rsp)
               	incl	%r11d
               	cmpl	$0x4, %r11d
               	jl	<addr>
               	leaq	(%rsp), %r8
               	movups	%xmm4, (%rsp)
               	movups	%xmm5, 0x10(%rsp)
               	movups	%xmm6, 0x20(%rsp)
               	movups	0x140(%rsp), %xmm14
               	movups	%xmm14, 0x30(%rsp)
               	movups	%xmm1, 0x40(%rsp)
               	movups	%xmm2, 0x50(%rsp)
               	movups	0x180(%rsp), %xmm14
               	movups	%xmm14, 0x60(%rsp)
               	movups	%xmm7, 0x70(%rsp)
               	movups	%xmm8, 0x80(%rsp)
               	movups	%xmm9, 0x90(%rsp)
               	movups	%xmm10, 0xa0(%rsp)
               	movups	%xmm11, 0xb0(%rsp)
               	movups	%xmm12, 0xc0(%rsp)
               	movups	%xmm13, 0xd0(%rsp)
               	movups	0x1b0(%rsp), %xmm14
               	movups	%xmm14, 0xe0(%rsp)
               	movups	0x170(%rsp), %xmm14
               	movups	%xmm14, 0xf0(%rsp)
               	movups	0x1a0(%rsp), %xmm14
               	movups	%xmm14, 0x100(%rsp)
               	movups	0x190(%rsp), %xmm14
               	movups	%xmm14, 0x110(%rsp)
               	movups	0x160(%rsp), %xmm14
               	movups	%xmm14, 0x120(%rsp)
               	movups	%xmm3, 0x130(%rsp)
               	xorl	%edx, %edx
               	movq	%rdx, %rcx
               	shlq	$0x4, %rcx
               	leaq	(%r8,%rcx), %rax
               	movups	(%rax), %xmm0
               	vmovd	%xmm0, %esi
               	leaq	0x300(%rsp), %rax
               	leaq	(%rax,%rcx), %rdi
               	cmpl	(%rdi), %esi
               	jne	<addr>
               	vpextrd	$0x1, %xmm0, %ecx
               	cmpl	0x4(%rdi), %ecx
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %ecx
               	nop
               	cmpl	0x8(%rdi), %ecx
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %ecx
               	cmpl	0xc(%rdi), %ecx
               	jne	<addr>
               	incq	%rdx
               	nopl	(%rax,%rax)
               	cmpl	$0x14, %edx
               	jl	<addr>
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	movups	0x170(%rsp), %xmm14
               	vpcmpeqd	%xmm0, %xmm14, %xmm0
               	pmovmskb	%xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0x1e, %eax
               	addq	$0x448, %rsp            # imm = 0x448
               	retq
               	vmovdqu	<rip>, %xmm0
               	vsqrtss	%xmm0, %xmm0, %xmm1
               	vmovaps	%xmm1, %xmm0
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x1, %xmm1, %xmm0 # xmm0 = xmm1[1,0,0,0]
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x3, %xmm1, %xmm0 # xmm0 = xmm1[3,0,0,0]
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1f, %eax
               	addq	$0x448, %rsp            # imm = 0x448
               	retq
               	xorl	%eax, %eax
               	addq	$0x448, %rsp            # imm = 0x448
               	retq
               	leal	0x1(%rdx), %eax
               	addq	$0x448, %rsp            # imm = 0x448
               	retq
