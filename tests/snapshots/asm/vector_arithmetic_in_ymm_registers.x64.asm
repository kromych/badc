
vector_arithmetic_in_ymm_registers.x64:	file format elf64-x86-64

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

<c_ops>:
               	vpaddb	%ymm1, %ymm0, %ymm2
               	vpsubb	%ymm1, %ymm0, %ymm3
               	vpxor	%ymm3, %ymm2, %ymm2
               	vpand	%ymm1, %ymm0, %ymm0
               	vpor	%ymm0, %ymm2, %ymm0
               	retq

<s_ops>:
               	vpmullw	%ymm1, %ymm0, %ymm2
               	vpsubw	%ymm1, %ymm0, %ymm0
               	vpaddw	%ymm0, %ymm2, %ymm0
               	retq

<i_ops>:
               	vpaddd	%ymm1, %ymm0, %ymm2
               	vpsubd	%ymm1, %ymm0, %ymm0
               	vpxor	%ymm0, %ymm2, %ymm0
               	retq

<u_ops>:
               	vpsubd	%ymm1, %ymm0, %ymm2
               	vpor	%ymm1, %ymm0, %ymm0
               	vpxor	%ymm0, %ymm2, %ymm0
               	retq

<l_ops>:
               	vpaddq	%ymm1, %ymm0, %ymm2
               	vpand	%ymm1, %ymm0, %ymm0
               	vpsubq	%ymm0, %ymm2, %ymm0
               	retq

<f_ops>:
               	vmulps	%ymm1, %ymm0, %ymm2
               	vaddps	%ymm0, %ymm2, %ymm2
               	vsubps	%ymm0, %ymm1, %ymm0
               	vdivps	%ymm0, %ymm2, %ymm0
               	retq

<d_ops>:
               	vsubpd	%ymm1, %ymm0, %ymm2
               	vaddpd	%ymm1, %ymm0, %ymm0
               	vmulpd	%ymm0, %ymm2, %ymm0
               	vdivpd	%ymm1, %ymm0, %ymm0
               	retq

<touch>:
               	movl	<rip>, %eax # <addr>
               	addl	%edi, %eax
               	movl	%eax, <rip> # <addr>
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x4a8, %rsp            # imm = 0x4A8
               	pushq	%rbx
               	subq	$0x400, %rsp            # imm = 0x400
               	andq	$-0x20, %rsp
               	xorl	%eax, %eax
               	imull	$0x25, %eax, %ecx
               	subl	$0x64, %ecx
               	movb	%cl, (%rsp,%rax)
               	movl	$0x7f, %ecx
               	imull	$0x13, %eax, %edi
               	movl	%ecx, %r8d
               	subl	%edi, %r8d
               	movb	%r8b, 0x20(%rsp,%rax)
               	leal	0x1(%rax), %edi
               	imull	$0x25, %edi, %r8d
               	subl	$0x64, %r8d
               	movb	%r8b, 0x1(%rsp,%rax)
               	imull	$0x13, %edi, %edi
               	movl	%ecx, %r8d
               	subl	%edi, %r8d
               	movb	%r8b, 0x21(%rsp,%rax)
               	leal	0x2(%rax), %edi
               	imull	$0x25, %edi, %r8d
               	subl	$0x64, %r8d
               	movb	%r8b, 0x2(%rsp,%rax)
               	imull	$0x13, %edi, %edx
               	subl	%edx, %ecx
               	movb	%cl, 0x22(%rsp,%rax)
               	leal	0x3(%rax), %ecx
               	imull	$0x25, %ecx, %esi
               	subl	$0x64, %esi
               	movb	%sil, 0x3(%rsp,%rax)
               	movl	$0x7f, %edx
               	imull	$0x13, %ecx, %ecx
               	subl	%ecx, %edx
               	movb	%dl, 0x23(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movl	$0xadf98ad0, 0x40(%rsp) # imm = 0xADF98AD0
               	movl	$0xa0003, 0x60(%rsp)    # imm = 0xA0003
               	movl	$0xf44bd122, 0x44(%rsp) # imm = 0xF44BD122
               	movl	$0x180011, 0x64(%rsp)   # imm = 0x180011
               	movl	$0x3a9d1774, 0x48(%rsp) # imm = 0x3A9D1774
               	movl	$0x26001f, 0x68(%rsp)   # imm = 0x26001F
               	movl	$0x80ef5dc6, 0x4c(%rsp) # imm = 0x80EF5DC6
               	movl	$0x34002d, 0x6c(%rsp)   # imm = 0x34002D
               	movl	$0xc741a418, 0x50(%rsp) # imm = 0xC741A418
               	movl	$0x42003b, 0x70(%rsp)   # imm = 0x42003B
               	movl	$0xd93ea6a, 0x54(%rsp)  # imm = 0xD93EA6A
               	movl	$0x500049, 0x74(%rsp)   # imm = 0x500049
               	movl	$0x53e530bc, 0x58(%rsp) # imm = 0x53E530BC
               	movl	$0x5e0057, 0x78(%rsp)   # imm = 0x5E0057
               	movl	$0x9a37770e, 0x5c(%rsp) # imm = 0x9A37770E
               	movl	$0x6c0065, 0x7c(%rsp)   # imm = 0x6C0065
               	movl	$0x88ca6c00, 0x80(%rsp) # imm = 0x88CA6C00
               	movl	$0x9c40, 0xa0(%rsp)     # imm = 0x9C40
               	movl	$0xf0000000, 0xc0(%rsp) # imm = 0xF0000000
               	movl	$0x12345678, 0xe0(%rsp) # imm = 0x12345678
               	movl	$0x3fc00000, 0x140(%rsp) # imm = 0x3FC00000
               	movl	$0x3f000000, 0x160(%rsp) # imm = 0x3F000000
               	movl	$0x88d9ae43, 0x84(%rsp) # imm = 0x88D9AE43
               	movl	$0x9c41, 0xa4(%rsp)     # imm = 0x9C41
               	movl	$0xf0000001, 0xc4(%rsp) # imm = 0xF0000001
               	movl	$0x2468acf0, 0xe4(%rsp) # imm = 0x2468ACF0
               	movl	$0x40200000, 0x144(%rsp) # imm = 0x40200000
               	movl	$0x3f400000, 0x164(%rsp) # imm = 0x3F400000
               	movl	$0x88e8f086, 0x88(%rsp) # imm = 0x88E8F086
               	movl	$0x9c42, 0xa8(%rsp)     # imm = 0x9C42
               	movl	$0xf0000002, 0xc8(%rsp) # imm = 0xF0000002
               	movl	$0x369d0368, 0xe8(%rsp) # imm = 0x369D0368
               	movl	$0x40600000, 0x148(%rsp) # imm = 0x40600000
               	movl	$0x3f800000, 0x168(%rsp) # imm = 0x3F800000
               	movl	$0x88f832c9, 0x8c(%rsp) # imm = 0x88F832C9
               	movl	$0x9c43, 0xac(%rsp)     # imm = 0x9C43
               	movl	$0xf0000003, 0xcc(%rsp) # imm = 0xF0000003
               	movl	$0x48d159e0, 0xec(%rsp) # imm = 0x48D159E0
               	movl	$0x40900000, 0x14c(%rsp) # imm = 0x40900000
               	movl	$0x3fa00000, 0x16c(%rsp) # imm = 0x3FA00000
               	movl	$0x8907750c, 0x90(%rsp) # imm = 0x8907750C
               	movl	$0x9c44, 0xb0(%rsp)     # imm = 0x9C44
               	movl	$0xf0000004, 0xd0(%rsp) # imm = 0xF0000004
               	movl	$0x5b05b058, 0xf0(%rsp) # imm = 0x5B05B058
               	movl	$0x40b00000, 0x150(%rsp) # imm = 0x40B00000
               	movl	$0x3fc00000, 0x170(%rsp) # imm = 0x3FC00000
               	movl	$0x8916b74f, 0x94(%rsp) # imm = 0x8916B74F
               	movl	$0x9c45, 0xb4(%rsp)     # imm = 0x9C45
               	movl	$0xf0000005, 0xd4(%rsp) # imm = 0xF0000005
               	movl	$0x6d3a06d0, 0xf4(%rsp) # imm = 0x6D3A06D0
               	movl	$0x40d00000, 0x154(%rsp) # imm = 0x40D00000
               	movl	$0x3fe00000, 0x174(%rsp) # imm = 0x3FE00000
               	movl	$0x8925f992, 0x98(%rsp) # imm = 0x8925F992
               	movl	$0x9c46, 0xb8(%rsp)     # imm = 0x9C46
               	movl	$0xf0000006, 0xd8(%rsp) # imm = 0xF0000006
               	movl	$0x7f6e5d48, 0xf8(%rsp) # imm = 0x7F6E5D48
               	movl	$0x40f00000, 0x158(%rsp) # imm = 0x40F00000
               	movl	$0x40000000, 0x178(%rsp) # imm = 0x40000000
               	movl	$0x89353bd5, 0x9c(%rsp) # imm = 0x89353BD5
               	movl	$0x9c47, 0xbc(%rsp)     # imm = 0x9C47
               	movl	$0xf0000007, 0xdc(%rsp) # imm = 0xF0000007
               	movl	$0x91a2b3c0, 0xfc(%rsp) # imm = 0x91A2B3C0
               	movl	$0x41080000, 0x15c(%rsp) # imm = 0x41080000
               	movl	$0x40100000, 0x17c(%rsp) # imm = 0x40100000
               	movabsq	$0x7ffffffffffffff0, %rax # imm = 0x7FFFFFFFFFFFFFF0
               	movq	%rax, 0x100(%rsp)
               	movq	$0x10, 0x120(%rsp)
               	vmovsd	<rip>, %xmm0
               	movsd	%xmm0, 0x180(%rsp)
               	vmovsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1a0(%rsp)
               	movabsq	$0x7ffffffffffffff1, %rax # imm = 0x7FFFFFFFFFFFFFF1
               	movq	%rax, 0x108(%rsp)
               	movq	$0x11, 0x128(%rsp)
               	vmovsd	<rip>, %xmm0
               	movsd	%xmm0, 0x188(%rsp)
               	vmovsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1a8(%rsp)
               	movabsq	$0x7ffffffffffffff2, %rax # imm = 0x7FFFFFFFFFFFFFF2
               	movq	%rax, 0x110(%rsp)
               	movq	$0x12, 0x130(%rsp)
               	vmovsd	<rip>, %xmm0
               	movsd	%xmm0, 0x190(%rsp)
               	vmovsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1b0(%rsp)
               	movabsq	$0x7ffffffffffffff3, %rax # imm = 0x7FFFFFFFFFFFFFF3
               	movq	%rax, 0x118(%rsp)
               	movq	$0x13, 0x138(%rsp)
               	vmovsd	<rip>, %xmm0
               	movsd	%xmm0, 0x198(%rsp)
               	vmovsd	<rip>, %xmm0
               	movsd	%xmm0, 0x1b8(%rsp)
               	leaq	(%rsp), %rbx
               	leaq	0x20(%rsp), %r9
               	movq	%rbx, %r10
               	vmovups	(%r10), %ymm0
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x1c0(%rsp)
               	xorl	%eax, %eax
               	movsbq	(%rsp,%rax), %rcx
               	movsbq	0x20(%rsp,%rax), %rdx
               	movsbq	0x1c0(%rsp,%rax), %r8
               	leal	(%rcx,%rdx), %esi
               	movsbq	%sil, %rsi
               	movl	%ecx, %r9d
               	subl	%edx, %r9d
               	movsbq	%r9b, %r9
               	xorl	%r9d, %esi
               	andl	%edx, %ecx
               	orl	%ecx, %esi
               	movsbq	%sil, %rcx
               	nop
               	cmpl	%ecx, %r8d
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x20, %eax
               	jl	<addr>
               	leaq	0x40(%rsp), %rbx
               	leaq	0x60(%rsp), %r9
               	movq	%rbx, %r10
               	vmovups	(%r10), %ymm0
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x1c0(%rsp)
               	xorl	%eax, %eax
               	movswq	0x1c0(%rsp,%rax,2), %rdi
               	movswq	0x40(%rsp,%rax,2), %rdx
               	movswq	0x60(%rsp,%rax,2), %rcx
               	imull	%ecx, %edx
               	movswq	%dx, %r8
               	movswq	0x40(%rsp,%rax,2), %rdx
               	subl	%ecx, %edx
               	movswq	%dx, %rcx
               	addl	%r8d, %ecx
               	movswq	%cx, %rcx
               	cmpl	%ecx, %edi
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x80(%rsp), %rbx
               	leaq	0xa0(%rsp), %r9
               	movq	%rbx, %r10
               	vmovups	(%r10), %ymm0
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x1c0(%rsp)
               	xorl	%eax, %eax
               	movl	0x1c0(%rsp,%rax,4), %r8d
               	movl	0x80(%rsp,%rax,4), %edx
               	movl	0xa0(%rsp,%rax,4), %ecx
               	leal	(%rdx,%rcx), %esi
               	movl	0x80(%rsp,%rax,4), %edx
               	subl	%ecx, %edx
               	xorl	%edx, %esi
               	nopl	(%rax)
               	cmpl	%esi, %r8d
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	0xc0(%rsp), %rbx
               	leaq	0xe0(%rsp), %r9
               	movq	%rbx, %r10
               	vmovups	(%r10), %ymm0
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x1c0(%rsp)
               	xorl	%eax, %eax
               	movl	0x1c0(%rsp,%rax,4), %r8d
               	movl	0xc0(%rsp,%rax,4), %ecx
               	movl	0xe0(%rsp,%rax,4), %edx
               	subl	%edx, %ecx
               	movl	0xc0(%rsp,%rax,4), %esi
               	orl	%edx, %esi
               	xorl	%esi, %ecx
               	cmpl	%ecx, %r8d
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	0x100(%rsp), %r9
               	leaq	0x120(%rsp), %rax
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm0
               	movq	%rax, %r10
               	vmovups	(%r10), %ymm1
               	callq	<addr>
               	vmovq	%xmm0, %rsi
               	movq	0x100(%rsp), %rax
               	movq	0x120(%rsp), %rcx
               	leaq	(%rax,%rcx), %rdx
               	andq	%rcx, %rax
               	subq	%rax, %rdx
               	cmpq	%rdx, %rsi
               	je	<addr>
               	vzeroupper
               	movl	$0x5, %eax
               	leaq	-0x4b0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrq	$0x1, %xmm0, %rsi
               	movq	0x108(%rsp), %rax
               	movq	0x128(%rsp), %rcx
               	leaq	(%rax,%rcx), %rdx
               	andq	%rcx, %rax
               	subq	%rax, %rdx
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rsi
               	movq	0x110(%rsp), %rax
               	movq	0x130(%rsp), %rcx
               	leaq	(%rax,%rcx), %rdx
               	andq	%rcx, %rax
               	subq	%rax, %rdx
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rsi
               	movq	0x118(%rsp), %rax
               	movq	0x138(%rsp), %rcx
               	leaq	(%rax,%rcx), %rdx
               	andq	%rcx, %rax
               	subq	%rax, %rdx
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	vzeroupper
               	leaq	0x140(%rsp), %rbx
               	leaq	0x160(%rsp), %r9
               	movq	%rbx, %r10
               	vmovups	(%r10), %ymm0
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm1
               	callq	<addr>
               	leaq	0x1c0(%rsp), %rcx
               	vmovups	%ymm0, 0x1c0(%rsp)
               	xorl	%eax, %eax
               	vmovss	0x140(%rsp,%rax,4), %xmm1
               	leaq	0x160(%rsp), %rdx
               	vmovss	0x160(%rsp,%rax,4), %xmm0
               	vmulss	%xmm0, %xmm1, %xmm2
               	leaq	0x140(%rsp), %rdx
               	vmovss	0x140(%rsp,%rax,4), %xmm1
               	addss	%xmm1, %xmm2
               	vmovss	0x1c0(%rsp,%rax,4), %xmm3
               	subss	%xmm1, %xmm0
               	vdivss	%xmm0, %xmm2, %xmm1
               	nopw	%cs:(%rax,%rax)
               	nop
               	ucomiss	%xmm1, %xmm3
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	0x180(%rsp), %r9
               	leaq	0x1a0(%rsp), %rax
               	movq	%r9, %r10
               	vmovups	(%r10), %ymm0
               	movq	%rax, %r10
               	vmovups	(%r10), %ymm1
               	callq	<addr>
               	movsd	0x180(%rsp), %xmm2
               	movsd	0x1a0(%rsp), %xmm1
               	vsubsd	%xmm1, %xmm2, %xmm3
               	addsd	%xmm1, %xmm2
               	vmulsd	%xmm2, %xmm3, %xmm2
               	vmovapd	%xmm0, %xmm3
               	divsd	%xmm1, %xmm2
               	ucomisd	%xmm2, %xmm3
               	jp	<addr>
               	je	<addr>
               	vzeroupper
               	movl	$0x7, %eax
               	leaq	-0x4b0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movsd	0x188(%rsp), %xmm2
               	movsd	0x1a8(%rsp), %xmm1
               	vsubsd	%xmm1, %xmm2, %xmm3
               	addsd	%xmm1, %xmm2
               	vmulsd	%xmm2, %xmm3, %xmm2
               	vpermilpd	$0x1, %xmm0, %xmm3 # xmm3 = xmm0[1,0]
               	divsd	%xmm1, %xmm2
               	ucomisd	%xmm2, %xmm3
               	jp	<addr>
               	jne	<addr>
               	movsd	0x190(%rsp), %xmm2
               	movsd	0x1b0(%rsp), %xmm1
               	vsubsd	%xmm1, %xmm2, %xmm3
               	addsd	%xmm1, %xmm2
               	vmulsd	%xmm2, %xmm3, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm3
               	divsd	%xmm1, %xmm2
               	ucomisd	%xmm2, %xmm3
               	jp	<addr>
               	jne	<addr>
               	movsd	0x198(%rsp), %xmm2
               	movsd	0x1b8(%rsp), %xmm1
               	vsubsd	%xmm1, %xmm2, %xmm3
               	addsd	%xmm1, %xmm2
               	vmulsd	%xmm2, %xmm3, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	divsd	%xmm1, %xmm2
               	ucomisd	%xmm2, %xmm0
               	jp	<addr>
               	jne	<addr>
               	vzeroupper
               	xorl	%eax, %eax
               	leaq	0x1c0(%rsp), %rcx
               	movq	%rax, %rsi
               	shlq	$0x5, %rsi
               	addq	%rsi, %rcx
               	movl	%eax, %edx
               	shll	$0x3, %edx
               	movl	%edx, (%rcx)
               	leal	0x1(%rdx), %edi
               	movl	%edi, 0x4(%rcx)
               	addl	$0x2, %edx
               	movl	%edx, 0x8(%rcx)
               	leaq	0x1c0(%rsp), %rdx
               	addq	%rdx, %rsi
               	movl	%eax, %ecx
               	shll	$0x3, %ecx
               	leal	0x3(%rcx), %edi
               	movl	%edi, 0xc(%rsi)
               	movq	%rax, %rsi
               	shlq	$0x5, %rsi
               	addq	%rsi, %rdx
               	leal	0x4(%rcx), %esi
               	movl	%esi, 0x10(%rdx)
               	leal	0x5(%rcx), %esi
               	movl	%esi, 0x14(%rdx)
               	addl	$0x6, %ecx
               	movl	%ecx, 0x18(%rdx)
               	leaq	0x1c0(%rsp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x5, %rdx
               	addq	%rdx, %rcx
               	movl	%eax, %edx
               	shll	$0x3, %edx
               	addl	$0x7, %edx
               	movl	%edx, 0x1c(%rcx)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x12, %eax
               	jl	<addr>
               	xorl	%ebx, %ebx
               	vmovups	0x1c0(%rsp), %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	0x1e0(%rsp), %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	0x200(%rsp), %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	0x220(%rsp), %ymm13
               	vmovups	0x240(%rsp), %ymm12
               	vmovups	0x260(%rsp), %ymm11
               	vmovups	0x280(%rsp), %ymm10
               	vmovups	0x2a0(%rsp), %ymm9
               	vmovups	0x2c0(%rsp), %ymm8
               	vmovups	0x2e0(%rsp), %ymm7
               	vmovups	0x300(%rsp), %ymm6
               	vmovups	0x320(%rsp), %ymm5
               	vmovups	0x340(%rsp), %ymm4
               	vmovups	0x360(%rsp), %ymm3
               	vmovups	0x380(%rsp), %ymm2
               	vmovups	0x3a0(%rsp), %ymm1
               	vmovups	0x3c0(%rsp), %ymm0
               	vmovups	0x3e0(%rsp), %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	0xa0(%rsp), %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x2e0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x260(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovaps	%ymm14, %ymm15
               	vpsubd	%ymm15, %ymm13, %ymm13
               	vpaddd	%ymm13, %ymm12, %ymm12
               	vpxor	%ymm12, %ymm11, %ymm11
               	vmovups	%ymm0, -0x300(%rbp)
               	vmovups	%ymm1, -0x320(%rbp)
               	vmovups	%ymm2, -0x340(%rbp)
               	vmovups	%ymm3, -0x360(%rbp)
               	vmovups	%ymm4, -0x380(%rbp)
               	vmovups	%ymm5, -0x3a0(%rbp)
               	vmovups	%ymm6, -0x3c0(%rbp)
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	movq	%rbx, %rdi
               	vzeroupper
               	nop
               	callq	<addr>
               	vmovups	-0x300(%rbp), %ymm0
               	vmovups	-0x320(%rbp), %ymm1
               	vmovups	-0x340(%rbp), %ymm2
               	vmovups	-0x360(%rbp), %ymm3
               	vmovups	-0x380(%rbp), %ymm4
               	vmovups	-0x3a0(%rbp), %ymm5
               	vmovups	-0x3c0(%rbp), %ymm6
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x460(%rbp), %ymm11
               	vpaddd	%ymm11, %ymm10, %ymm10
               	vpsubd	%ymm10, %ymm9, %ymm9
               	vpaddd	%ymm9, %ymm8, %ymm8
               	vpxor	%ymm8, %ymm7, %ymm7
               	vpaddd	%ymm7, %ymm6, %ymm6
               	vpsubd	%ymm6, %ymm5, %ymm5
               	vpaddd	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm4, %ymm3, %ymm3
               	vpaddd	%ymm3, %ymm2, %ymm2
               	vpsubd	%ymm2, %ymm1, %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm0
               	vmovups	-0x2c0(%rbp), %ymm14
               	vpxor	%ymm0, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	incl	%ebx
               	nopl	(%rax,%rax)
               	cmpl	$0xa, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	-0x240(%rbp), %rcx
               	movq	%rax, %rsi
               	shlq	$0x5, %rsi
               	addq	%rsi, %rcx
               	movl	%eax, %edx
               	shll	$0x3, %edx
               	movl	%edx, (%rcx)
               	leal	0x1(%rdx), %edi
               	movl	%edi, 0x4(%rcx)
               	addl	$0x2, %edx
               	movl	%edx, 0x8(%rcx)
               	leaq	-0x240(%rbp), %rdx
               	addq	%rdx, %rsi
               	movl	%eax, %ecx
               	shll	$0x3, %ecx
               	leal	0x3(%rcx), %edi
               	movl	%edi, 0xc(%rsi)
               	movq	%rax, %rsi
               	shlq	$0x5, %rsi
               	addq	%rsi, %rdx
               	leal	0x4(%rcx), %esi
               	movl	%esi, 0x10(%rdx)
               	leal	0x5(%rcx), %esi
               	movl	%esi, 0x14(%rdx)
               	addl	$0x6, %ecx
               	movl	%ecx, 0x18(%rdx)
               	leaq	-0x240(%rbp), %rcx
               	movq	%rax, %rdx
               	shlq	$0x5, %rdx
               	addq	%rdx, %rcx
               	movl	%eax, %edx
               	shll	$0x3, %edx
               	addl	$0x7, %edx
               	movl	%edx, 0x1c(%rcx)
               	incq	%rax
               	nop
               	cmpl	$0x12, %eax
               	jl	<addr>
               	xorl	%r11d, %r11d
               	xorl	%edx, %edx
               	leaq	-0x240(%rbp), %rdi
               	movl	-0x240(%rbp,%rdx,4), %eax
               	movl	0xa0(%rsp,%rdx,4), %ecx
               	addl	%ecx, %eax
               	movl	%eax, -0x240(%rbp,%rdx,4)
               	movl	$0x1, %eax
               	jmp	<addr>
               	movl	%ecx, (%r8,%rdx,4)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x12, %eax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x5, %rcx
               	leaq	(%rdi,%rcx), %r8
               	movl	(%r8,%rdx,4), %ecx
               	leaq	-0x1(%rax), %rsi
               	shlq	$0x5, %rsi
               	addq	%rdi, %rsi
               	movl	(%rsi,%rdx,4), %esi
               	movl	%eax, %r9d
               	andl	$0x3, %r9d
               	cmpl	$0x3, %r9d
               	jl	<addr>
               	subl	%esi, %ecx
               	jmp	<addr>
               	cmpl	$0x1, %r9d
               	je	<addr>
               	addl	%esi, %ecx
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	xorl	%esi, %ecx
               	jmp	<addr>
               	incq	%rdx
               	cmpl	$0x8, %edx
               	jl	<addr>
               	incl	%r11d
               	cmpl	$0xa, %r11d
               	jl	<addr>
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	%ymm14, 0x1c0(%rsp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	%ymm14, 0x1e0(%rsp)
               	vmovups	-0x260(%rbp), %ymm14
               	vmovups	%ymm14, 0x200(%rsp)
               	vmovups	%ymm13, 0x220(%rsp)
               	vmovups	%ymm12, 0x240(%rsp)
               	vmovups	%ymm11, 0x260(%rsp)
               	vmovups	%ymm10, 0x280(%rsp)
               	vmovups	%ymm9, 0x2a0(%rsp)
               	vmovups	%ymm8, 0x2c0(%rsp)
               	vmovups	%ymm7, 0x2e0(%rsp)
               	leaq	0x1c0(%rsp), %rdi
               	vmovups	%ymm6, 0x300(%rsp)
               	vmovups	%ymm5, 0x320(%rsp)
               	vmovups	%ymm4, 0x340(%rsp)
               	vmovups	%ymm3, 0x360(%rsp)
               	vmovups	%ymm2, 0x380(%rsp)
               	vmovups	%ymm1, 0x3a0(%rsp)
               	vmovups	%ymm0, 0x3c0(%rsp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	%ymm14, 0x3e0(%rsp)
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x5, %rcx
               	leaq	(%rdi,%rcx), %rdx
               	movl	(%rdx), %r8d
               	leaq	-0x240(%rbp), %rsi
               	addq	%rcx, %rsi
               	movl	(%rsi), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	movl	0x4(%rdx), %edx
               	movl	0x4(%rsi), %esi
               	cmpl	%esi, %edx
               	jne	<addr>
               	leaq	0x1c0(%rsp), %rdx
               	addq	%rdx, %rcx
               	movl	0x8(%rcx), %r8d
               	leaq	-0x240(%rbp), %rsi
               	movq	%rax, %rcx
               	shlq	$0x5, %rcx
               	addq	%rcx, %rsi
               	movl	0x8(%rsi), %r9d
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	addq	%rcx, %rdx
               	movl	0xc(%rdx), %edx
               	movl	0xc(%rsi), %esi
               	cmpl	%esi, %edx
               	jne	<addr>
               	leaq	0x1c0(%rsp), %rdx
               	addq	%rdx, %rcx
               	movl	0x10(%rcx), %r8d
               	leaq	-0x240(%rbp), %rsi
               	movq	%rax, %rcx
               	shlq	$0x5, %rcx
               	addq	%rcx, %rsi
               	movl	0x10(%rsi), %r9d
               	nop
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	addq	%rcx, %rdx
               	movl	0x14(%rdx), %edx
               	movl	0x14(%rsi), %esi
               	cmpl	%esi, %edx
               	jne	<addr>
               	leaq	0x1c0(%rsp), %rdx
               	addq	%rdx, %rcx
               	movl	0x18(%rcx), %r8d
               	leaq	-0x240(%rbp), %rsi
               	movq	%rax, %rcx
               	shlq	$0x5, %rcx
               	addq	%rcx, %rsi
               	movl	0x18(%rsi), %r9d
               	nop
               	cmpl	%r9d, %r8d
               	jne	<addr>
               	addq	%rdx, %rcx
               	movl	0x1c(%rcx), %ecx
               	movl	0x1c(%rsi), %edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	vzeroupper
               	nopl	(%rax,%rax)
               	cmpl	$0x12, %eax
               	jl	<addr>
               	movl	<rip>, %eax # <addr>
               	xorl	%ecx, %ecx
               	movl	$0x1e, %edx
               	cmpl	$0x2d, %eax
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	leaq	-0x4b0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	addl	$0xa, %eax
               	leaq	-0x4b0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x6, %eax
               	leaq	-0x4b0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x4, %eax
               	leaq	-0x4b0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x3, %eax
               	leaq	-0x4b0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x2, %eax
               	leaq	-0x4b0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x1, %eax
               	leaq	-0x4b0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
