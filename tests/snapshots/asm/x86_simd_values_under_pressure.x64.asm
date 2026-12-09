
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
               	subq	$0x440, %rsp            # imm = 0x440
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	xorl	%eax, %eax
               	leaq	0x1d0(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x4, %rdx
               	addq	%rdx, %rcx
               	movl	%eax, %edx
               	shll	$0x2, %edx
               	leal	0x1(%rdx), %esi
               	imull	$0x9e3779b9, %esi, %edi # imm = 0x9E3779B9
               	movl	%edi, (%rcx)
               	incl	%esi
               	imull	$0x9e3779b9, %esi, %esi # imm = 0x9E3779B9
               	movl	%esi, 0x4(%rcx)
               	addl	$0x2, %edx
               	incl	%edx
               	imull	$0x9e3779b9, %edx, %edx # imm = 0x9E3779B9
               	movl	%edx, 0x8(%rcx)
               	leaq	0x1d0(%rsp), %rdx
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rdx
               	movl	%eax, %esi
               	shll	$0x2, %esi
               	addl	$0x3, %esi
               	incl	%esi
               	imull	$0x9e3779b9, %esi, %esi # imm = 0x9E3779B9
               	movl	%esi, 0xc(%rdx)
               	leaq	0x20(%rsp), %rsi
               	addq	%rsi, %rcx
               	movups	(%rdx), %xmm0
               	movups	%xmm0, (%rcx)
               	incq	%rax
               	nop
               	cmpl	$0x14, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movups	0x20(%rsp), %xmm14
               	movups	%xmm14, 0x190(%rsp)
               	movups	0x30(%rsp), %xmm14
               	movups	%xmm14, 0x1a0(%rsp)
               	movups	0x40(%rsp), %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	movups	0x50(%rsp), %xmm14
               	movups	%xmm14, 0x1c0(%rsp)
               	movups	0x60(%rsp), %xmm13
               	movups	0x70(%rsp), %xmm14
               	movups	%xmm14, 0x170(%rsp)
               	movups	0x80(%rsp), %xmm14
               	movups	%xmm14, 0x180(%rsp)
               	movups	0x90(%rsp), %xmm12
               	movups	0xa0(%rsp), %xmm11
               	movups	0xb0(%rsp), %xmm10
               	movups	0xc0(%rsp), %xmm9
               	movups	0xd0(%rsp), %xmm8
               	movups	0xe0(%rsp), %xmm7
               	movups	0xf0(%rsp), %xmm6
               	movups	0x100(%rsp), %xmm5
               	movups	0x110(%rsp), %xmm1
               	movups	0x120(%rsp), %xmm4
               	movups	0x130(%rsp), %xmm3
               	movups	0x140(%rsp), %xmm2
               	movups	0x150(%rsp), %xmm0
               	movups	0x190(%rsp), %xmm14
               	vpaddd	%xmm0, %xmm14, %xmm14
               	movups	%xmm14, 0x190(%rsp)
               	movups	0x1a0(%rsp), %xmm14
               	movups	0x190(%rsp), %xmm15
               	vpxor	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x1a0(%rsp)
               	movups	0x1b0(%rsp), %xmm14
               	movups	0x1a0(%rsp), %xmm15
               	vpsubd	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x1b0(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	vpslld	$0x7, %xmm14, %xmm15
               	movups	%xmm15, 0x1c0(%rsp)
               	movups	0x1b0(%rsp), %xmm14
               	vpsrld	$0x19, %xmm14, %xmm15
               	movups	%xmm15, 0x160(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	movups	0x160(%rsp), %xmm15
               	vpor	%xmm15, %xmm14, %xmm14
               	movups	%xmm14, 0x1c0(%rsp)
               	movups	0x1c0(%rsp), %xmm15
               	vpand	%xmm15, %xmm13, %xmm13
               	movups	0x170(%rsp), %xmm15
               	vpaddd	%xmm15, %xmm13, %xmm14
               	movups	%xmm14, 0x170(%rsp)
               	movl	$0x3, %ecx
               	vmovd	%ecx, %xmm14
               	movups	%xmm14, 0x160(%rsp)
               	xorl	%ecx, %ecx
               	movups	0x160(%rsp), %xmm14
               	vpinsrd	$0x1, %ecx, %xmm14, %xmm14
               	movups	%xmm14, 0x160(%rsp)
               	vmovq	%xmm14, %rcx
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovaq	%rdx, %rcx
               	movups	0x180(%rsp), %xmm14
               	vmovq	%rcx, %xmm15
               	vpslld	%xmm15, %xmm14, %xmm15
               	movups	%xmm15, 0x180(%rsp)
               	pshufd	$0x1b, %xmm12, %xmm12   # xmm12 = xmm12[3,2,1,0]
               	vpmulld	%xmm12, %xmm11, %xmm11
               	pextrd	$0x2, %xmm11, %ecx
               	movslq	%ecx, %rcx
               	pinsrd	$0x1, %ecx, %xmm10
               	vpmaxud	%xmm10, %xmm9, %xmm9
               	vpminsd	%xmm9, %xmm8, %xmm8
               	vpunpckldq	%xmm8, %xmm7, %xmm7 # xmm7 = xmm7[0],xmm8[0],xmm7[1],xmm8[1]
               	vpaddd	%xmm7, %xmm6, %xmm6
               	vpxor	%xmm5, %xmm6, %xmm5
               	vpcmpeqd	%xmm1, %xmm1, %xmm1
               	vpsubd	%xmm5, %xmm4, %xmm4
               	vpaddd	%xmm4, %xmm3, %xmm3
               	vpxor	%xmm3, %xmm2, %xmm2
               	vpaddd	%xmm2, %xmm0, %xmm0
               	incl	%eax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0x310(%rsp), %rdx
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rdx
               	leaq	0x1d0(%rsp), %rsi
               	addq	%rcx, %rsi
               	movl	(%rsi), %edi
               	movl	%edi, (%rdx)
               	movl	0x4(%rsi), %esi
               	movl	%esi, 0x4(%rdx)
               	leaq	0x310(%rsp), %rdx
               	leaq	(%rdx,%rcx), %rdi
               	leaq	0x1d0(%rsp), %rsi
               	addq	%rsi, %rcx
               	movl	0x8(%rcx), %ecx
               	movl	%ecx, 0x8(%rdi)
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rdx
               	addq	%rsi, %rcx
               	movl	0xc(%rcx), %ecx
               	movl	%ecx, 0xc(%rdx)
               	incq	%rax
               	cmpl	$0x14, %eax
               	jl	<addr>
               	xorl	%r13d, %r13d
               	leaq	0x310(%rsp), %rax
               	leaq	0xa0(%rax), %rdx
               	leaq	0x90(%rax), %r10
               	leaq	0x310(%rsp), %rax
               	leaq	0x90(%rax), %r12
               	leaq	0x310(%rsp), %rax
               	leaq	0xb0(%rax), %rsi
               	leaq	0xa0(%rax), %r11
               	leaq	0x310(%rsp), %rax
               	leaq	0x100(%rax), %rdi
               	leaq	0x310(%rsp), %rax
               	leaq	0xe0(%rax), %rbx
               	movl	0x310(%rsp), %eax
               	movl	0x440(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	%eax, 0x310(%rsp)
               	movl	0x314(%rsp), %eax
               	movl	0x444(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	%eax, 0x314(%rsp)
               	movl	0x318(%rsp), %eax
               	movl	0x448(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	%eax, 0x318(%rsp)
               	movl	0x31c(%rsp), %eax
               	movl	0x44c(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	%eax, 0x31c(%rsp)
               	movl	0x320(%rsp), %eax
               	movl	0x310(%rsp), %ecx
               	xorl	%ecx, %eax
               	movl	%eax, 0x320(%rsp)
               	movl	0x324(%rsp), %eax
               	movl	0x314(%rsp), %ecx
               	xorl	%ecx, %eax
               	movl	%eax, 0x324(%rsp)
               	movl	0x328(%rsp), %eax
               	movl	0x318(%rsp), %ecx
               	xorl	%ecx, %eax
               	movl	%eax, 0x328(%rsp)
               	movl	0x32c(%rsp), %eax
               	movl	0x31c(%rsp), %ecx
               	xorl	%ecx, %eax
               	movl	%eax, 0x32c(%rsp)
               	movl	0x330(%rsp), %eax
               	movl	0x320(%rsp), %ecx
               	subl	%ecx, %eax
               	movl	%eax, 0x330(%rsp)
               	movl	0x334(%rsp), %eax
               	movl	0x324(%rsp), %ecx
               	subl	%ecx, %eax
               	movl	%eax, 0x334(%rsp)
               	movl	0x338(%rsp), %eax
               	movl	0x328(%rsp), %ecx
               	subl	%ecx, %eax
               	movl	%eax, 0x338(%rsp)
               	movl	0x33c(%rsp), %eax
               	movl	0x32c(%rsp), %ecx
               	subl	%ecx, %eax
               	movl	%eax, 0x33c(%rsp)
               	movl	0x340(%rsp), %eax
               	shll	$0x7, %eax
               	movl	0x330(%rsp), %ecx
               	shrq	$0x19, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x340(%rsp)
               	movl	0x344(%rsp), %eax
               	shll	$0x7, %eax
               	movl	0x334(%rsp), %ecx
               	shrq	$0x19, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x344(%rsp)
               	movl	0x348(%rsp), %eax
               	shll	$0x7, %eax
               	movl	0x338(%rsp), %ecx
               	shrq	$0x19, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x348(%rsp)
               	movl	0x34c(%rsp), %eax
               	shll	$0x7, %eax
               	movl	0x33c(%rsp), %ecx
               	shrq	$0x19, %rcx
               	orl	%ecx, %eax
               	movl	%eax, 0x34c(%rsp)
               	movl	0x350(%rsp), %eax
               	movl	0x340(%rsp), %ecx
               	andl	%ecx, %eax
               	movl	%eax, 0x350(%rsp)
               	movl	0x354(%rsp), %eax
               	movl	0x344(%rsp), %ecx
               	andl	%ecx, %eax
               	movl	%eax, 0x354(%rsp)
               	movl	0x358(%rsp), %eax
               	movl	0x348(%rsp), %ecx
               	andl	%ecx, %eax
               	movl	%eax, 0x358(%rsp)
               	movl	0x35c(%rsp), %eax
               	movl	0x34c(%rsp), %ecx
               	andl	%ecx, %eax
               	movl	%eax, 0x35c(%rsp)
               	movl	0x350(%rsp), %eax
               	addl	%eax, 0x360(%rsp)
               	movl	0x354(%rsp), %eax
               	addl	%eax, 0x364(%rsp)
               	movl	0x358(%rsp), %eax
               	addl	%eax, 0x368(%rsp)
               	movl	0x35c(%rsp), %eax
               	addl	%eax, 0x36c(%rsp)
               	movl	0x370(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x370(%rsp)
               	movl	0x374(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x374(%rsp)
               	movl	0x378(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x378(%rsp)
               	movl	0x37c(%rsp), %eax
               	shll	$0x3, %eax
               	movl	%eax, 0x37c(%rsp)
               	movl	0x38c(%rsp), %eax
               	movl	0x388(%rsp), %ecx
               	movl	0x384(%rsp), %r8d
               	movl	0x380(%rsp), %r9d
               	movl	%eax, 0x380(%rsp)
               	movl	%ecx, 0x384(%rsp)
               	movl	%r8d, 0x388(%rsp)
               	movl	%r9d, 0x38c(%rsp)
               	movl	0x390(%rsp), %r8d
               	imull	%eax, %r8d
               	movl	%r8d, 0x390(%rsp)
               	movl	0x394(%rsp), %eax
               	imull	%ecx, %eax
               	movl	%eax, 0x394(%rsp)
               	movl	0x398(%rsp), %eax
               	movl	0x388(%rsp), %ecx
               	imull	%ecx, %eax
               	movl	%eax, 0x398(%rsp)
               	movl	%eax, %ecx
               	movl	0x39c(%rsp), %eax
               	movl	0x38c(%rsp), %r8d
               	imull	%r8d, %eax
               	movl	%eax, 0x39c(%rsp)
               	movl	%ecx, 0x3a4(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	%ecx, (%rdx,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	(%rdx,%rax,4), %ecx
               	movl	(%r10,%rax,4), %r8d
               	cmpl	%r8d, %ecx
               	ja	<addr>
               	movl	(%r12,%rax,4), %ecx
               	jmp	<addr>
               	xorl	%eax, %eax
               	movl	(%rsi,%rax,4), %ecx
               	movl	(%r11,%rax,4), %r8d
               	cmpl	%r8d, %ecx
               	cmovgeq	%r8, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movl	0x3d0(%rsp), %eax
               	movl	0x3c0(%rsp), %ecx
               	movl	0x3d4(%rsp), %r8d
               	movl	0x3c4(%rsp), %r9d
               	movl	%eax, 0x3d0(%rsp)
               	movl	%ecx, 0x3d4(%rsp)
               	movl	%r8d, 0x3d8(%rsp)
               	movl	%r9d, 0x3dc(%rsp)
               	addl	%eax, 0x3e0(%rsp)
               	addl	%ecx, 0x3e4(%rsp)
               	movl	0x3e8(%rsp), %eax
               	movl	0x3d8(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	%eax, 0x3e8(%rsp)
               	movl	0x3ec(%rsp), %eax
               	movl	0x3dc(%rsp), %ecx
               	addl	%ecx, %eax
               	movl	%eax, 0x3ec(%rsp)
               	movl	0x3f0(%rsp), %eax
               	movl	0x3e0(%rsp), %ecx
               	xorl	%ecx, %eax
               	movl	%eax, 0x3f0(%rsp)
               	movl	0x3f4(%rsp), %eax
               	movl	0x3e4(%rsp), %ecx
               	xorl	%ecx, %eax
               	movl	%eax, 0x3f4(%rsp)
               	movl	0x3f8(%rsp), %eax
               	movl	0x3e8(%rsp), %ecx
               	xorl	%ecx, %eax
               	movl	%eax, 0x3f8(%rsp)
               	movl	0x3fc(%rsp), %eax
               	movl	0x3ec(%rsp), %ecx
               	xorl	%ecx, %eax
               	movl	%eax, 0x3fc(%rsp)
               	movq	$-0x1, 0x400(%rsp)
               	movq	$-0x1, 0x408(%rsp)
               	xorl	%eax, %eax
               	movl	(%rdi,%rax,4), %ecx
               	movl	(%rbx,%rax,4), %r8d
               	subl	%r8d, %ecx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0x310(%rsp), %rcx
               	leaq	0x110(%rcx), %r8
               	movl	(%r8,%rax,4), %r9d
               	addq	$0x100, %rcx            # imm = 0x100
               	movl	(%rcx,%rax,4), %ecx
               	addl	%r9d, %ecx
               	movl	%ecx, (%r8,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0x310(%rsp), %rcx
               	leaq	0x120(%rcx), %r8
               	movl	(%r8,%rax,4), %r9d
               	addq	$0x110, %rcx            # imm = 0x110
               	movl	(%rcx,%rax,4), %ecx
               	xorl	%ecx, %r9d
               	movl	%r9d, (%r8,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0x310(%rsp), %rcx
               	leaq	0x130(%rcx), %r8
               	movl	(%r8,%rax,4), %r9d
               	addq	$0x120, %rcx            # imm = 0x120
               	movl	(%rcx,%rax,4), %ecx
               	addl	%r9d, %ecx
               	movl	%ecx, (%r8,%rax,4)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	incl	%r13d
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %r13d
               	jl	<addr>
               	movups	0x190(%rsp), %xmm14
               	movups	%xmm14, 0x20(%rsp)
               	movups	0x1a0(%rsp), %xmm14
               	movups	%xmm14, 0x30(%rsp)
               	movups	0x1b0(%rsp), %xmm14
               	movups	%xmm14, 0x40(%rsp)
               	movups	0x1c0(%rsp), %xmm14
               	movups	%xmm14, 0x50(%rsp)
               	movups	%xmm13, 0x60(%rsp)
               	movups	0x170(%rsp), %xmm14
               	movups	%xmm14, 0x70(%rsp)
               	movups	0x180(%rsp), %xmm14
               	movups	%xmm14, 0x80(%rsp)
               	movups	%xmm12, 0x90(%rsp)
               	movups	%xmm11, 0xa0(%rsp)
               	movups	%xmm10, 0xb0(%rsp)
               	movups	%xmm9, 0xc0(%rsp)
               	movups	%xmm8, 0xd0(%rsp)
               	movups	%xmm7, 0xe0(%rsp)
               	movups	%xmm6, 0xf0(%rsp)
               	movups	%xmm5, 0x100(%rsp)
               	movups	%xmm1, 0x110(%rsp)
               	movups	%xmm4, 0x120(%rsp)
               	movups	%xmm3, 0x130(%rsp)
               	movups	%xmm2, 0x140(%rsp)
               	movups	%xmm0, 0x150(%rsp)
               	xorl	%r8d, %r8d
               	xorl	%eax, %eax
               	movq	%r8, %rdx
               	shlq	$0x4, %rdx
               	leaq	0x20(%rsp), %rcx
               	addq	%rdx, %rcx
               	leaq	0x310(%rsp), %rsi
               	addq	%rsi, %rdx
               	movups	(%rcx), %xmm0
               	movups	%xmm0, 0x300(%rsp)
               	movl	0x300(%rsp,%rax,4), %esi
               	movl	(%rdx,%rax,4), %edi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	incq	%r8
               	cmpl	$0x14, %r8d
               	jl	<addr>
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	vpcmpeqd	%xmm0, %xmm1, %xmm0
               	pmovmskb	%xmm0, %eax
               	cmpl	$0xffff, %eax           # imm = 0xFFFF
               	je	<addr>
               	movl	$0x1e, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x440, %rsp            # imm = 0x440
               	retq
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm0
               	sqrtss	%xmm0, %xmm0
               	vmovaps	%xmm0, %xmm1
               	ucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	ucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	ucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1f, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x440, %rsp            # imm = 0x440
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x440, %rsp            # imm = 0x440
               	retq
               	leal	0x1(%r8), %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x440, %rsp            # imm = 0x440
               	retq
