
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
               	subq	$0x438, %rsp            # imm = 0x438
               	xorl	%edx, %edx
               	leaq	0x1b0(%rsp), %rcx
               	movq	%rdx, %rax
               	shlq	$0x4, %rax
               	leaq	(%rcx,%rax), %rsi
               	movl	%edx, %edi
               	shll	$0x2, %edi
               	leal	0x1(%rdi), %ecx
               	imull	$0x9e3779b9, %ecx, %eax # imm = 0x9E3779B9
               	movl	%eax, (%rsi)
               	leal	0x1(%rcx), %eax
               	imull	$0x9e3779b9, %eax, %eax # imm = 0x9E3779B9
               	movl	%eax, 0x4(%rsi)
               	leal	0x2(%rdi), %eax
               	incl	%eax
               	imull	$0x9e3779b9, %eax, %eax # imm = 0x9E3779B9
               	movl	%eax, 0x8(%rsi)
               	leaq	0x1b0(%rsp), %rax
               	movq	%rdx, %rcx
               	shlq	$0x4, %rcx
               	leaq	(%rax,%rcx), %rsi
               	movl	%edx, %eax
               	shll	$0x2, %eax
               	addl	$0x3, %eax
               	incl	%eax
               	imull	$0x9e3779b9, %eax, %eax # imm = 0x9E3779B9
               	movl	%eax, 0xc(%rsi)
               	leaq	(%rsp), %rax
               	addq	%rcx, %rax
               	movups	(%rsi), %xmm0
               	movups	%xmm0, (%rax)
               	incq	%rdx
               	nopl	(%rax)
               	cmpl	$0x14, %edx
               	jl	<addr>
               	xorl	%esi, %esi
               	movups	(%rsp), %xmm14
               	movups	%xmm14, 0x170(%rsp)
               	movups	0x10(%rsp), %xmm14
               	movups	%xmm14, 0x180(%rsp)
               	movups	0x20(%rsp), %xmm14
               	movups	%xmm14, 0x190(%rsp)
               	movups	0x30(%rsp), %xmm1
               	movups	0x40(%rsp), %xmm14
               	movups	%xmm14, 0x1a0(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	%xmm14, 0x150(%rsp)
               	movups	0x60(%rsp), %xmm14
               	movups	%xmm14, 0x160(%rsp)
               	movups	0x70(%rsp), %xmm13
               	movups	0x80(%rsp), %xmm12
               	movups	0x90(%rsp), %xmm11
               	movups	0xa0(%rsp), %xmm10
               	movups	0xb0(%rsp), %xmm9
               	movups	0xc0(%rsp), %xmm8
               	movups	0xd0(%rsp), %xmm7
               	movups	0xe0(%rsp), %xmm6
               	movups	0xf0(%rsp), %xmm14
               	movups	%xmm14, 0x140(%rsp)
               	movups	0x100(%rsp), %xmm5
               	movups	0x110(%rsp), %xmm4
               	movups	0x120(%rsp), %xmm3
               	movups	0x130(%rsp), %xmm2
               	movups	0x170(%rsp), %xmm14
               	vpaddd	%xmm2, %xmm14, %xmm14
               	movups	%xmm14, 0x170(%rsp)
               	movups	0x180(%rsp), %xmm14
               	movups	0x170(%rsp), %xmm15
               	vpxor	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x180(%rsp)
               	movups	0x190(%rsp), %xmm14
               	movups	0x180(%rsp), %xmm15
               	vpsubd	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x190(%rsp)
               	pslld	$0x7, %xmm1
               	movups	0x190(%rsp), %xmm14
               	vpsrld	$0x19, %xmm14, %xmm0
               	vpor	%xmm0, %xmm1, %xmm1
               	movups	0x1a0(%rsp), %xmm14
               	vpand	%xmm1, %xmm14, %xmm14
               	movups	%xmm14, 0x1a0(%rsp)
               	movups	0x1a0(%rsp), %xmm14
               	movups	0x150(%rsp), %xmm15
               	vpaddd	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x150(%rsp)
               	movl	$0x3, %ecx
               	vmovd	%ecx, %xmm0
               	xorl	%eax, %eax
               	vpinsrd	$0x1, %eax, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovaq	%rdx, %rcx
               	movups	0x160(%rsp), %xmm14
               	vmovq	%rcx, %xmm15
               	vpslld	%xmm15, %xmm14, %xmm15
               	movups	%xmm15, 0x160(%rsp)
               	pshufd	$0x1b, %xmm13, %xmm13   # xmm13 = xmm13[3,2,1,0]
               	vpmulld	%xmm13, %xmm12, %xmm12
               	pextrd	$0x2, %xmm12, %eax
               	movslq	%eax, %rax
               	pinsrd	$0x1, %eax, %xmm11
               	vpmaxud	%xmm11, %xmm10, %xmm10
               	vpminsd	%xmm10, %xmm9, %xmm9
               	vpunpckldq	%xmm9, %xmm8, %xmm8 # xmm8 = xmm8[0],xmm9[0],xmm8[1],xmm9[1]
               	vpaddd	%xmm8, %xmm7, %xmm7
               	vpxor	%xmm6, %xmm7, %xmm6
               	movups	0x140(%rsp), %xmm0
               	vpcmpeqd	%xmm0, %xmm0, %xmm14
               	movups	%xmm14, 0x140(%rsp)
               	vpsubd	%xmm6, %xmm5, %xmm5
               	vpaddd	%xmm5, %xmm4, %xmm4
               	vpxor	%xmm4, %xmm3, %xmm3
               	vpaddd	%xmm3, %xmm2, %xmm2
               	incl	%esi
               	nopl	(%rax)
               	cmpl	$0x4, %esi
               	jl	<addr>
               	xorl	%ecx, %ecx
               	leaq	0x2f0(%rsp), %rax
               	movq	%rcx, %rdx
               	shlq	$0x4, %rdx
               	leaq	(%rax,%rdx), %rdi
               	leaq	0x1b0(%rsp), %rax
               	leaq	(%rax,%rdx), %rsi
               	movl	(%rsi), %eax
               	movl	%eax, (%rdi)
               	movl	0x4(%rsi), %eax
               	movl	%eax, 0x4(%rdi)
               	leaq	0x2f0(%rsp), %rsi
               	leaq	(%rsi,%rdx), %r8
               	leaq	0x1b0(%rsp), %rdi
               	leaq	(%rdi,%rdx), %rax
               	movl	0x8(%rax), %eax
               	movl	%eax, 0x8(%r8)
               	movq	%rcx, %rax
               	shlq	$0x4, %rax
               	leaq	(%rsi,%rax), %rdx
               	addq	%rdi, %rax
               	movl	0xc(%rax), %eax
               	movl	%eax, 0xc(%rdx)
               	incq	%rcx
               	cmpl	$0x14, %ecx
               	jl	<addr>
               	xorl	%r8d, %r8d
               	movl	0x2f0(%rsp), %ecx
               	movl	%ecx, %eax
               	addl	0x420(%rsp), %eax
               	movl	%eax, 0x2f0(%rsp)
               	movl	0x2f4(%rsp), %ecx
               	movl	%ecx, %eax
               	addl	0x424(%rsp), %eax
               	movl	%eax, 0x2f4(%rsp)
               	movl	0x2f8(%rsp), %ecx
               	movl	%ecx, %eax
               	addl	0x428(%rsp), %eax
               	movl	%eax, 0x2f8(%rsp)
               	movl	0x2fc(%rsp), %ecx
               	movl	%ecx, %eax
               	addl	0x42c(%rsp), %eax
               	movl	%eax, 0x2fc(%rsp)
               	movl	0x300(%rsp), %ecx
               	xorl	0x2f0(%rsp), %ecx
               	movl	%ecx, 0x300(%rsp)
               	movl	0x304(%rsp), %ecx
               	xorl	0x2f4(%rsp), %ecx
               	movl	%ecx, 0x304(%rsp)
               	movl	0x308(%rsp), %ecx
               	xorl	0x2f8(%rsp), %ecx
               	movl	%ecx, 0x308(%rsp)
               	movl	0x30c(%rsp), %ecx
               	xorl	0x2fc(%rsp), %ecx
               	movl	%ecx, 0x30c(%rsp)
               	movl	0x310(%rsp), %ecx
               	subl	0x300(%rsp), %ecx
               	movl	%ecx, 0x310(%rsp)
               	movl	0x314(%rsp), %ecx
               	subl	0x304(%rsp), %ecx
               	movl	%ecx, 0x314(%rsp)
               	movl	0x318(%rsp), %ecx
               	subl	0x308(%rsp), %ecx
               	movl	%ecx, 0x318(%rsp)
               	movl	0x31c(%rsp), %ecx
               	subl	0x30c(%rsp), %ecx
               	movl	%ecx, 0x31c(%rsp)
               	movl	0x320(%rsp), %ecx
               	shll	$0x7, %ecx
               	movl	0x310(%rsp), %eax
               	shrq	$0x19, %rax
               	orl	%eax, %ecx
               	movl	%ecx, 0x320(%rsp)
               	movl	0x324(%rsp), %ecx
               	shll	$0x7, %ecx
               	movl	0x314(%rsp), %eax
               	shrq	$0x19, %rax
               	orl	%eax, %ecx
               	movl	%ecx, 0x324(%rsp)
               	movl	0x328(%rsp), %ecx
               	shll	$0x7, %ecx
               	movl	0x318(%rsp), %eax
               	shrq	$0x19, %rax
               	orl	%eax, %ecx
               	movl	%ecx, 0x328(%rsp)
               	movl	0x32c(%rsp), %ecx
               	shll	$0x7, %ecx
               	movl	0x31c(%rsp), %eax
               	shrq	$0x19, %rax
               	orl	%eax, %ecx
               	movl	%ecx, 0x32c(%rsp)
               	movl	0x330(%rsp), %ecx
               	andl	0x320(%rsp), %ecx
               	movl	%ecx, 0x330(%rsp)
               	movl	0x334(%rsp), %ecx
               	andl	0x324(%rsp), %ecx
               	movl	%ecx, 0x334(%rsp)
               	movl	0x338(%rsp), %ecx
               	andl	0x328(%rsp), %ecx
               	movl	%ecx, 0x338(%rsp)
               	movl	0x33c(%rsp), %ecx
               	andl	0x32c(%rsp), %ecx
               	movl	%ecx, 0x33c(%rsp)
               	movl	0x330(%rsp), %ecx
               	addl	%ecx, 0x340(%rsp)
               	movl	0x334(%rsp), %ecx
               	addl	%ecx, 0x344(%rsp)
               	movl	0x338(%rsp), %ecx
               	addl	%ecx, 0x348(%rsp)
               	movl	0x33c(%rsp), %ecx
               	addl	%ecx, 0x34c(%rsp)
               	movl	0x350(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x350(%rsp)
               	movl	0x354(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x354(%rsp)
               	movl	0x358(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x358(%rsp)
               	movl	0x35c(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x35c(%rsp)
               	movl	0x36c(%rsp), %ecx
               	movl	0x368(%rsp), %edx
               	movl	0x364(%rsp), %edi
               	movl	0x360(%rsp), %esi
               	movl	%ecx, 0x360(%rsp)
               	movl	%edx, 0x364(%rsp)
               	movl	%edi, 0x368(%rsp)
               	movl	%esi, 0x36c(%rsp)
               	movl	%ecx, %eax
               	imull	0x370(%rsp), %eax
               	movl	%eax, 0x370(%rsp)
               	movl	%edx, %eax
               	imull	0x374(%rsp), %eax
               	movl	%eax, 0x374(%rsp)
               	movl	0x378(%rsp), %edx
               	imull	0x368(%rsp), %edx
               	movl	%edx, 0x378(%rsp)
               	movl	0x37c(%rsp), %ecx
               	imull	0x36c(%rsp), %ecx
               	movl	%ecx, 0x37c(%rsp)
               	movl	%edx, 0x384(%rsp)
               	xorl	%edx, %edx
               	jmp	<addr>
               	movl	%ecx, 0x390(%rsp,%rdx,4)
               	incq	%rdx
               	nopl	(%rax)
               	cmpl	$0x4, %edx
               	jge	<addr>
               	movl	0x390(%rsp,%rdx,4), %ecx
               	cmpl	0x380(%rsp,%rdx,4), %ecx
               	ja	<addr>
               	movl	0x380(%rsp,%rdx,4), %ecx
               	nopl	(%rax)
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	movl	0x3a0(%rsp,%rcx,4), %esi
               	movl	0x390(%rsp,%rcx,4), %edx
               	cmpl	%edx, %esi
               	cmovlq	%rsi, %rdx
               	movl	%edx, 0x3a0(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	movl	0x3b0(%rsp), %ecx
               	movl	0x3a0(%rsp), %edx
               	movl	0x3b4(%rsp), %esi
               	movl	0x3a4(%rsp), %edi
               	movl	%ecx, 0x3b0(%rsp)
               	movl	%edx, 0x3b4(%rsp)
               	movl	%esi, 0x3b8(%rsp)
               	movl	%edi, 0x3bc(%rsp)
               	addl	%ecx, 0x3c0(%rsp)
               	addl	%edx, 0x3c4(%rsp)
               	movl	0x3c8(%rsp), %ecx
               	movl	%ecx, %eax
               	addl	0x3b8(%rsp), %eax
               	movl	%eax, 0x3c8(%rsp)
               	movl	0x3cc(%rsp), %ecx
               	movl	%ecx, %eax
               	addl	0x3bc(%rsp), %eax
               	movl	%eax, 0x3cc(%rsp)
               	movl	0x3d0(%rsp), %ecx
               	xorl	0x3c0(%rsp), %ecx
               	movl	%ecx, 0x3d0(%rsp)
               	movl	0x3d4(%rsp), %ecx
               	xorl	0x3c4(%rsp), %ecx
               	movl	%ecx, 0x3d4(%rsp)
               	movl	0x3d8(%rsp), %ecx
               	xorl	0x3c8(%rsp), %ecx
               	movl	%ecx, 0x3d8(%rsp)
               	movl	0x3dc(%rsp), %ecx
               	xorl	0x3cc(%rsp), %ecx
               	movl	%ecx, 0x3dc(%rsp)
               	movq	$-0x1, 0x3e0(%rsp)
               	movq	$-0x1, 0x3e8(%rsp)
               	xorl	%ecx, %ecx
               	movl	0x3f0(%rsp,%rcx,4), %edx
               	subl	0x3d0(%rsp,%rcx,4), %edx
               	movl	%edx, 0x3f0(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	0x400(%rsp,%rcx,4), %esi
               	movl	%esi, %eax
               	addl	0x3f0(%rsp,%rcx,4), %eax
               	movl	%eax, 0x400(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	0x410(%rsp,%rcx,4), %edx
               	xorl	0x400(%rsp,%rcx,4), %edx
               	movl	%edx, 0x410(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	0x420(%rsp,%rcx,4), %esi
               	movl	%esi, %eax
               	addl	0x410(%rsp,%rcx,4), %eax
               	movl	%eax, 0x420(%rsp,%rcx,4)
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	incl	%r8d
               	cmpl	$0x4, %r8d
               	jl	<addr>
               	movups	0x170(%rsp), %xmm14
               	movups	%xmm14, (%rsp)
               	movups	0x180(%rsp), %xmm14
               	movups	%xmm14, 0x10(%rsp)
               	movups	0x190(%rsp), %xmm14
               	movups	%xmm14, 0x20(%rsp)
               	movups	%xmm1, 0x30(%rsp)
               	movups	0x1a0(%rsp), %xmm14
               	movups	%xmm14, 0x40(%rsp)
               	movups	0x150(%rsp), %xmm14
               	movups	%xmm14, 0x50(%rsp)
               	movups	0x160(%rsp), %xmm14
               	movups	%xmm14, 0x60(%rsp)
               	movups	%xmm13, 0x70(%rsp)
               	movups	%xmm12, 0x80(%rsp)
               	movups	%xmm11, 0x90(%rsp)
               	movups	%xmm10, 0xa0(%rsp)
               	movups	%xmm9, 0xb0(%rsp)
               	movups	%xmm8, 0xc0(%rsp)
               	movups	%xmm7, 0xd0(%rsp)
               	movups	%xmm6, 0xe0(%rsp)
               	movups	0x140(%rsp), %xmm14
               	movups	%xmm14, 0xf0(%rsp)
               	movups	%xmm5, 0x100(%rsp)
               	movups	%xmm4, 0x110(%rsp)
               	movups	%xmm3, 0x120(%rsp)
               	movups	%xmm2, 0x130(%rsp)
               	xorl	%r8d, %r8d
               	xorl	%ecx, %ecx
               	movq	%r8, %rdx
               	shlq	$0x4, %rdx
               	leaq	(%rsp), %rax
               	leaq	(%rax,%rdx), %rdi
               	leaq	0x2f0(%rsp), %rax
               	leaq	(%rax,%rdx), %rsi
               	movups	(%rdi), %xmm0
               	movups	%xmm0, 0x2e0(%rsp)
               	movl	0x2e0(%rsp,%rcx,4), %edx
               	nopl	(%rax)
               	cmpl	(%rsi,%rcx,4), %edx
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	incq	%r8
               	cmpl	$0x14, %r8d
               	jl	<addr>
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	movups	0x140(%rsp), %xmm14
               	vpcmpeqd	%xmm0, %xmm14, %xmm0
               	pmovmskb	%xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0x1e, %eax
               	addq	$0x438, %rsp            # imm = 0x438
               	retq
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm0
               	movapd	%xmm0, %xmm1
               	sqrtss	%xmm0, %xmm1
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
               	addq	$0x438, %rsp            # imm = 0x438
               	retq
               	xorl	%eax, %eax
               	addq	$0x438, %rsp            # imm = 0x438
               	retq
               	leal	0x1(%r8), %eax
               	addq	$0x438, %rsp            # imm = 0x438
               	retq
