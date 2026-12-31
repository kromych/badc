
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
               	subq	$0x560, %rsp            # imm = 0x560
               	subq	$0x380, %rsp            # imm = 0x380
               	andq	$-0x20, %rsp
               	xorl	%ecx, %ecx
               	imull	$0x25, %ecx, %eax
               	subl	$0x64, %eax
               	movb	%al, (%rsp,%rcx)
               	movl	$0x7f, %esi
               	imull	$0x13, %ecx, %eax
               	movl	%esi, %edx
               	subl	%eax, %edx
               	movb	%dl, 0x20(%rsp,%rcx)
               	leal	0x1(%rcx), %edx
               	imull	$0x25, %edx, %eax
               	subl	$0x64, %eax
               	movb	%al, 0x1(%rsp,%rcx)
               	imull	$0x13, %edx, %eax
               	movl	%esi, %edx
               	subl	%eax, %edx
               	movb	%dl, 0x21(%rsp,%rcx)
               	leal	0x2(%rcx), %edx
               	imull	$0x25, %edx, %eax
               	subl	$0x64, %eax
               	movb	%al, 0x2(%rsp,%rcx)
               	imull	$0x13, %edx, %eax
               	movl	%esi, %edx
               	subl	%eax, %edx
               	movb	%dl, 0x22(%rsp,%rcx)
               	leal	0x3(%rcx), %edx
               	imull	$0x25, %edx, %eax
               	subl	$0x64, %eax
               	movb	%al, 0x3(%rsp,%rcx)
               	imull	$0x13, %edx, %eax
               	subl	%eax, %esi
               	movb	%sil, 0x23(%rsp,%rcx)
               	addq	$0x4, %rcx
               	cmpl	$0x20, %ecx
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
               	movl	$0x3fc00000, 0x100(%rsp) # imm = 0x3FC00000
               	movl	$0x3f000000, 0x120(%rsp) # imm = 0x3F000000
               	movl	$0x88d9ae43, 0x84(%rsp) # imm = 0x88D9AE43
               	movl	$0x9c41, 0xa4(%rsp)     # imm = 0x9C41
               	movl	$0xf0000001, 0xc4(%rsp) # imm = 0xF0000001
               	movl	$0x2468acf0, 0xe4(%rsp) # imm = 0x2468ACF0
               	movl	$0x40200000, 0x104(%rsp) # imm = 0x40200000
               	movl	$0x3f400000, 0x124(%rsp) # imm = 0x3F400000
               	movl	$0x88e8f086, 0x88(%rsp) # imm = 0x88E8F086
               	movl	$0x9c42, 0xa8(%rsp)     # imm = 0x9C42
               	movl	$0xf0000002, 0xc8(%rsp) # imm = 0xF0000002
               	movl	$0x369d0368, 0xe8(%rsp) # imm = 0x369D0368
               	movl	$0x40600000, 0x108(%rsp) # imm = 0x40600000
               	movl	$0x3f800000, 0x128(%rsp) # imm = 0x3F800000
               	movl	$0x88f832c9, 0x8c(%rsp) # imm = 0x88F832C9
               	movl	$0x9c43, 0xac(%rsp)     # imm = 0x9C43
               	movl	$0xf0000003, 0xcc(%rsp) # imm = 0xF0000003
               	movl	$0x48d159e0, 0xec(%rsp) # imm = 0x48D159E0
               	movl	$0x40900000, 0x10c(%rsp) # imm = 0x40900000
               	movl	$0x3fa00000, 0x12c(%rsp) # imm = 0x3FA00000
               	movl	$0x8907750c, 0x90(%rsp) # imm = 0x8907750C
               	movl	$0x9c44, 0xb0(%rsp)     # imm = 0x9C44
               	movl	$0xf0000004, 0xd0(%rsp) # imm = 0xF0000004
               	movl	$0x5b05b058, 0xf0(%rsp) # imm = 0x5B05B058
               	movl	$0x40b00000, 0x110(%rsp) # imm = 0x40B00000
               	movl	$0x3fc00000, 0x130(%rsp) # imm = 0x3FC00000
               	movl	$0x8916b74f, 0x94(%rsp) # imm = 0x8916B74F
               	movl	$0x9c45, 0xb4(%rsp)     # imm = 0x9C45
               	movl	$0xf0000005, 0xd4(%rsp) # imm = 0xF0000005
               	movl	$0x6d3a06d0, 0xf4(%rsp) # imm = 0x6D3A06D0
               	movl	$0x40d00000, 0x114(%rsp) # imm = 0x40D00000
               	movl	$0x3fe00000, 0x134(%rsp) # imm = 0x3FE00000
               	movl	$0x8925f992, 0x98(%rsp) # imm = 0x8925F992
               	movl	$0x9c46, 0xb8(%rsp)     # imm = 0x9C46
               	movl	$0xf0000006, 0xd8(%rsp) # imm = 0xF0000006
               	movl	$0x7f6e5d48, 0xf8(%rsp) # imm = 0x7F6E5D48
               	movl	$0x40f00000, 0x118(%rsp) # imm = 0x40F00000
               	movl	$0x40000000, 0x138(%rsp) # imm = 0x40000000
               	movl	$0x89353bd5, 0x9c(%rsp) # imm = 0x89353BD5
               	movl	$0x9c47, 0xbc(%rsp)     # imm = 0x9C47
               	movl	$0xf0000007, 0xdc(%rsp) # imm = 0xF0000007
               	movl	$0x91a2b3c0, 0xfc(%rsp) # imm = 0x91A2B3C0
               	movl	$0x41080000, 0x11c(%rsp) # imm = 0x41080000
               	movl	$0x40100000, 0x13c(%rsp) # imm = 0x40100000
               	vmovq	<rip>, %xmm0
               	vmovq	<rip>, %xmm1
               	vmovq	<rip>, %xmm2
               	vmovq	<rip>, %xmm3
               	movabsq	$0x7ffffffffffffff1, %rax # imm = 0x7FFFFFFFFFFFFFF1
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm4
               	movl	$0x11, %eax
               	vmovaps	%xmm1, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm5
               	movabsq	$0x4010000000000000, %rax # imm = 0x4010000000000000
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm6
               	movabsq	$0x3ff8000000000000, %rax # imm = 0x3FF8000000000000
               	vmovaps	%xmm3, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm7
               	vmovq	<rip>, %xmm0
               	vmovq	<rip>, %xmm1
               	vmovq	<rip>, %xmm2
               	vmovq	<rip>, %xmm3
               	movabsq	$0x7ffffffffffffff3, %rax # imm = 0x7FFFFFFFFFFFFFF3
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm4, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	movl	$0x13, %eax
               	vmovaps	%xmm1, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm5, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	movabsq	$0x4018000000000000, %rax # imm = 0x4018000000000000
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm6, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	movabsq	$0x400c000000000000, %rax # imm = 0x400C000000000000
               	vmovaps	%xmm3, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm7, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	(%rsp), %ymm0
               	vmovups	0x20(%rsp), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x140(%rsp)
               	xorl	%esi, %esi
               	movsbq	(%rsp,%rsi), %rcx
               	movsbq	0x20(%rsp,%rsi), %rdx
               	leal	(%rcx,%rdx), %eax
               	movsbq	%al, %rdi
               	movl	%ecx, %eax
               	subl	%edx, %eax
               	movsbq	%al, %rax
               	xorl	%eax, %edi
               	andl	%edx, %ecx
               	orl	%ecx, %edi
               	movsbq	%dil, %rcx
               	movsbq	0x140(%rsp,%rsi), %rax
               	cmpl	%ecx, %eax
               	jne	<addr>
               	incq	%rsi
               	cmpl	$0x20, %esi
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	0x60(%rsp), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x140(%rsp)
               	xorl	%ecx, %ecx
               	movswq	0x140(%rsp,%rcx,2), %r8
               	movswq	0x40(%rsp,%rcx,2), %rdx
               	movswq	0x60(%rsp,%rcx,2), %rsi
               	movl	%edx, %eax
               	imull	%esi, %eax
               	movswq	%ax, %rdi
               	subl	%esi, %edx
               	movswq	%dx, %rax
               	addl	%edi, %eax
               	movswq	%ax, %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	vmovups	0x80(%rsp), %ymm0
               	vmovups	0xa0(%rsp), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x140(%rsp)
               	xorl	%ecx, %ecx
               	movl	%cs:0x140(%rsp,%rcx,4), %edi
               	movl	0x80(%rsp,%rcx,4), %edx
               	movl	0xa0(%rsp,%rcx,4), %esi
               	leal	(%rdx,%rsi), %eax
               	subl	%esi, %edx
               	xorl	%edx, %eax
               	cmpl	%eax, %edi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	vmovups	0xc0(%rsp), %ymm0
               	vmovups	0xe0(%rsp), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x140(%rsp)
               	xorl	%ecx, %ecx
               	movl	0x140(%rsp,%rcx,4), %edi
               	movl	0xc0(%rsp,%rcx,4), %eax
               	movl	0xe0(%rsp,%rcx,4), %esi
               	movl	%eax, %edx
               	subl	%esi, %edx
               	orl	%esi, %eax
               	xorl	%eax, %edx
               	cmpl	%edx, %edi
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	vmovups	-0x260(%rbp), %ymm0
               	vmovups	-0x280(%rbp), %ymm1
               	callq	<addr>
               	vmovq	%xmm0, %rax
               	movabsq	$0x7ffffffffffffff0, %r11 # imm = 0x7FFFFFFFFFFFFFF0
               	cmpq	%r11, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x5, %eax
               	leave
               	retq
               	vpextrq	$0x1, %xmm0, %rax
               	movabsq	$0x7ffffffffffffff1, %r11 # imm = 0x7FFFFFFFFFFFFFF1
               	cmpq	%r11, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rax
               	movabsq	$0x7ffffffffffffff2, %r11 # imm = 0x7FFFFFFFFFFFFFF2
               	cmpq	%r11, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	movabsq	$0x7ffffffffffffff3, %r11 # imm = 0x7FFFFFFFFFFFFFF3
               	cmpq	%r11, %rax
               	jne	<addr>
               	vmovups	0x100(%rsp), %ymm0
               	vmovups	0x120(%rsp), %ymm1
               	callq	<addr>
               	leaq	0x140(%rsp), %rdx
               	vmovups	%ymm0, 0x140(%rsp)
               	xorl	%ecx, %ecx
               	leaq	0x100(%rsp), %rax
               	vmovss	0x100(%rsp,%rcx,4), %xmm1
               	leaq	0x120(%rsp), %rax
               	vmovss	0x120(%rsp,%rcx,4), %xmm2
               	vmulss	%xmm2, %xmm1, %xmm0
               	vaddss	%xmm1, %xmm0, %xmm4
               	vmovss	0x140(%rsp,%rcx,4), %xmm3
               	vsubss	%xmm1, %xmm2, %xmm0
               	vdivss	%xmm0, %xmm4, %xmm1
               	vucomiss	%xmm1, %xmm3
               	jp	<addr>
               	jne	<addr>
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	vmovups	-0x2a0(%rbp), %ymm0
               	vmovups	-0x2c0(%rbp), %ymm1
               	callq	<addr>
               	vmovsd	<rip>, %xmm2
               	vmovaps	%xmm2, %xmm4
               	vmovsd	<rip>, %xmm3
               	vmovaps	%xmm3, %xmm1
               	vsubsd	%xmm1, %xmm4, %xmm4
               	vmovaps	%xmm3, %xmm1
               	vaddsd	%xmm1, %xmm2, %xmm1
               	vmulsd	%xmm1, %xmm4, %xmm2
               	vmovapd	%xmm0, %xmm4
               	vmovaps	%xmm3, %xmm1
               	vdivsd	%xmm1, %xmm2, %xmm2
               	vucomisd	%xmm2, %xmm4
               	jp	<addr>
               	je	<addr>
               	vzeroupper
               	movl	$0x7, %eax
               	leave
               	retq
               	vmovsd	<rip>, %xmm2
               	vmovaps	%xmm2, %xmm4
               	vmovsd	<rip>, %xmm3
               	vmovaps	%xmm3, %xmm1
               	vsubsd	%xmm1, %xmm4, %xmm4
               	vmovaps	%xmm3, %xmm1
               	vaddsd	%xmm1, %xmm2, %xmm1
               	vmulsd	%xmm1, %xmm4, %xmm2
               	vpermilpd	$0x1, %xmm0, %xmm4 # xmm4 = xmm0[1,0]
               	vmovaps	%xmm3, %xmm1
               	vdivsd	%xmm1, %xmm2, %xmm2
               	vucomisd	%xmm2, %xmm4
               	jp	<addr>
               	jne	<addr>
               	vmovsd	<rip>, %xmm2
               	vmovaps	%xmm2, %xmm4
               	vmovsd	<rip>, %xmm3
               	vmovaps	%xmm3, %xmm1
               	vsubsd	%xmm1, %xmm4, %xmm4
               	vmovaps	%xmm3, %xmm1
               	vaddsd	%xmm1, %xmm2, %xmm1
               	vmulsd	%xmm1, %xmm4, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovapd	%xmm1, %xmm4
               	vmovaps	%xmm3, %xmm1
               	vdivsd	%xmm1, %xmm2, %xmm2
               	vucomisd	%xmm2, %xmm4
               	jp	<addr>
               	jne	<addr>
               	vmovsd	<rip>, %xmm2
               	vmovaps	%xmm2, %xmm4
               	vmovsd	<rip>, %xmm3
               	vmovaps	%xmm3, %xmm1
               	vsubsd	%xmm1, %xmm4, %xmm4
               	vmovaps	%xmm3, %xmm1
               	vaddsd	%xmm1, %xmm2, %xmm1
               	vmulsd	%xmm1, %xmm4, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpermilpd	$0x1, %xmm0, %xmm2 # xmm2 = xmm0[1,0]
               	vmovaps	%xmm3, %xmm0
               	vdivsd	%xmm0, %xmm1, %xmm1
               	vucomisd	%xmm1, %xmm2
               	jp	<addr>
               	jne	<addr>
               	xorl	%esi, %esi
               	leaq	0x140(%rsp), %rcx
               	movq	%rsi, %rax
               	shlq	$0x5, %rax
               	leaq	(%rcx,%rax), %rdx
               	movl	%esi, %ecx
               	shll	$0x3, %ecx
               	movl	%ecx, (%rdx)
               	leal	0x1(%rcx), %eax
               	movl	%eax, 0x4(%rdx)
               	leal	0x2(%rcx), %eax
               	movl	%eax, 0x8(%rdx)
               	leal	0x3(%rcx), %eax
               	movl	%eax, 0xc(%rdx)
               	leal	0x4(%rcx), %eax
               	movl	%eax, 0x10(%rdx)
               	leal	0x5(%rcx), %eax
               	movl	%eax, 0x14(%rdx)
               	leal	0x6(%rcx), %eax
               	movl	%eax, 0x18(%rdx)
               	leal	0x7(%rcx), %eax
               	movl	%eax, 0x1c(%rdx)
               	incq	%rsi
               	cmpl	$0x12, %esi
               	jl	<addr>
               	vmovups	0x140(%rsp), %ymm1
               	vmovups	0x160(%rsp), %ymm2
               	vmovups	0x180(%rsp), %ymm3
               	vmovups	0x1a0(%rsp), %ymm4
               	vmovups	0x1c0(%rsp), %ymm5
               	vmovups	0x1e0(%rsp), %ymm6
               	vmovups	0x200(%rsp), %ymm14
               	vmovups	%ymm14, -0x360(%rbp)
               	vmovups	0x220(%rsp), %ymm14
               	vmovups	%ymm14, -0x380(%rbp)
               	vmovups	0x240(%rsp), %ymm14
               	vmovups	%ymm14, -0x3a0(%rbp)
               	vmovups	0x260(%rsp), %ymm14
               	vmovups	%ymm14, -0x3c0(%rbp)
               	vmovups	0x280(%rsp), %ymm14
               	vmovups	%ymm14, -0x320(%rbp)
               	vmovups	0x2a0(%rsp), %ymm14
               	vmovups	%ymm14, -0x340(%rbp)
               	vmovups	0x2c0(%rsp), %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	0x2e0(%rsp), %ymm14
               	vmovups	%ymm14, -0x300(%rbp)
               	vmovups	0x300(%rsp), %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	0x320(%rsp), %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	0x340(%rsp), %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	0x360(%rsp), %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm1
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpaddd	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm4, %ymm4
               	vpaddd	%ymm4, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm6, %ymm6
               	vmovups	%ymm1, -0x3e0(%rbp)
               	vmovups	%ymm2, -0x400(%rbp)
               	vmovups	%ymm3, -0x420(%rbp)
               	vmovups	%ymm4, -0x440(%rbp)
               	vmovups	%ymm5, -0x460(%rbp)
               	vmovups	%ymm6, -0x480(%rbp)
               	xorl	%edi, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm1
               	vmovups	-0x400(%rbp), %ymm2
               	vmovups	-0x420(%rbp), %ymm3
               	vmovups	-0x440(%rbp), %ymm4
               	vmovups	-0x460(%rbp), %ymm5
               	vmovups	-0x480(%rbp), %ymm6
               	vmovups	-0x360(%rbp), %ymm14
               	vpaddd	%ymm6, %ymm14, %ymm7
               	vmovups	-0x380(%rbp), %ymm14
               	vpsubd	%ymm7, %ymm14, %ymm8
               	vmovups	-0x3a0(%rbp), %ymm14
               	vpaddd	%ymm8, %ymm14, %ymm9
               	vmovups	-0x3c0(%rbp), %ymm14
               	vpxor	%ymm9, %ymm14, %ymm10
               	vmovups	-0x320(%rbp), %ymm14
               	vpaddd	%ymm10, %ymm14, %ymm11
               	vmovups	-0x340(%rbp), %ymm14
               	vpsubd	%ymm11, %ymm14, %ymm12
               	vmovups	-0x260(%rbp), %ymm14
               	vpaddd	%ymm12, %ymm14, %ymm13
               	vmovups	-0x300(%rbp), %ymm14
               	vpxor	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2c0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm1
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpaddd	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm4, %ymm4
               	vpaddd	%ymm4, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm6, %ymm6
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm1, -0x4c0(%rbp)
               	vmovups	%ymm2, -0x4e0(%rbp)
               	vmovups	%ymm3, -0x500(%rbp)
               	vmovups	%ymm4, -0x520(%rbp)
               	vmovups	%ymm5, -0x540(%rbp)
               	vmovups	%ymm6, -0x560(%rbp)
               	movl	$0x1, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x460(%rbp), %ymm11
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x4c0(%rbp), %ymm1
               	vmovups	-0x4e0(%rbp), %ymm2
               	vmovups	-0x500(%rbp), %ymm3
               	vmovups	-0x520(%rbp), %ymm4
               	vmovups	-0x540(%rbp), %ymm5
               	vmovups	-0x560(%rbp), %ymm6
               	vpaddd	%ymm6, %ymm7, %ymm7
               	vpsubd	%ymm7, %ymm8, %ymm8
               	vpaddd	%ymm8, %ymm9, %ymm9
               	vpxor	%ymm9, %ymm10, %ymm10
               	vpaddd	%ymm10, %ymm11, %ymm11
               	vpsubd	%ymm11, %ymm12, %ymm12
               	vpaddd	%ymm12, %ymm13, %ymm13
               	vmovups	-0x260(%rbp), %ymm14
               	vpxor	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2c0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm1
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpaddd	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm4, %ymm4
               	vpaddd	%ymm4, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm6, %ymm6
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm1, -0x4c0(%rbp)
               	vmovups	%ymm2, -0x4e0(%rbp)
               	vmovups	%ymm3, -0x500(%rbp)
               	vmovups	%ymm4, -0x520(%rbp)
               	vmovups	%ymm5, -0x540(%rbp)
               	vmovups	%ymm6, -0x560(%rbp)
               	movl	$0x2, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x460(%rbp), %ymm11
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x4c0(%rbp), %ymm1
               	vmovups	-0x4e0(%rbp), %ymm2
               	vmovups	-0x500(%rbp), %ymm3
               	vmovups	-0x520(%rbp), %ymm4
               	vmovups	-0x540(%rbp), %ymm5
               	vmovups	-0x560(%rbp), %ymm6
               	vpaddd	%ymm6, %ymm7, %ymm7
               	vpsubd	%ymm7, %ymm8, %ymm8
               	vpaddd	%ymm8, %ymm9, %ymm9
               	vpxor	%ymm9, %ymm10, %ymm10
               	vpaddd	%ymm10, %ymm11, %ymm11
               	vpsubd	%ymm11, %ymm12, %ymm12
               	vpaddd	%ymm12, %ymm13, %ymm13
               	vmovups	-0x260(%rbp), %ymm14
               	vpxor	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2c0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm1
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpaddd	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm4, %ymm4
               	vpaddd	%ymm4, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm6, %ymm6
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm1, -0x4c0(%rbp)
               	vmovups	%ymm2, -0x4e0(%rbp)
               	vmovups	%ymm3, -0x500(%rbp)
               	vmovups	%ymm4, -0x520(%rbp)
               	vmovups	%ymm5, -0x540(%rbp)
               	vmovups	%ymm6, -0x560(%rbp)
               	movl	$0x3, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x460(%rbp), %ymm11
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x4c0(%rbp), %ymm1
               	vmovups	-0x4e0(%rbp), %ymm2
               	vmovups	-0x500(%rbp), %ymm3
               	vmovups	-0x520(%rbp), %ymm4
               	vmovups	-0x540(%rbp), %ymm5
               	vmovups	-0x560(%rbp), %ymm6
               	vpaddd	%ymm6, %ymm7, %ymm7
               	vpsubd	%ymm7, %ymm8, %ymm8
               	vpaddd	%ymm8, %ymm9, %ymm9
               	vpxor	%ymm9, %ymm10, %ymm10
               	vpaddd	%ymm10, %ymm11, %ymm11
               	vpsubd	%ymm11, %ymm12, %ymm12
               	vpaddd	%ymm12, %ymm13, %ymm13
               	vmovups	-0x260(%rbp), %ymm14
               	vpxor	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2c0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm1
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpaddd	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm4, %ymm4
               	vpaddd	%ymm4, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm6, %ymm6
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm1, -0x4c0(%rbp)
               	vmovups	%ymm2, -0x4e0(%rbp)
               	vmovups	%ymm3, -0x500(%rbp)
               	vmovups	%ymm4, -0x520(%rbp)
               	vmovups	%ymm5, -0x540(%rbp)
               	vmovups	%ymm6, -0x560(%rbp)
               	movl	$0x4, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x460(%rbp), %ymm11
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x4c0(%rbp), %ymm1
               	vmovups	-0x4e0(%rbp), %ymm2
               	vmovups	-0x500(%rbp), %ymm3
               	vmovups	-0x520(%rbp), %ymm4
               	vmovups	-0x540(%rbp), %ymm5
               	vmovups	-0x560(%rbp), %ymm6
               	vpaddd	%ymm6, %ymm7, %ymm7
               	vpsubd	%ymm7, %ymm8, %ymm8
               	vpaddd	%ymm8, %ymm9, %ymm9
               	vpxor	%ymm9, %ymm10, %ymm10
               	vpaddd	%ymm10, %ymm11, %ymm11
               	vpsubd	%ymm11, %ymm12, %ymm12
               	vpaddd	%ymm12, %ymm13, %ymm13
               	vmovups	-0x260(%rbp), %ymm14
               	vpxor	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2c0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm1
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpaddd	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm4, %ymm4
               	vpaddd	%ymm4, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm6, %ymm6
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm1, -0x4c0(%rbp)
               	vmovups	%ymm2, -0x4e0(%rbp)
               	vmovups	%ymm3, -0x500(%rbp)
               	vmovups	%ymm4, -0x520(%rbp)
               	vmovups	%ymm5, -0x540(%rbp)
               	vmovups	%ymm6, -0x560(%rbp)
               	movl	$0x5, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x460(%rbp), %ymm11
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x4c0(%rbp), %ymm1
               	vmovups	-0x4e0(%rbp), %ymm2
               	vmovups	-0x500(%rbp), %ymm3
               	vmovups	-0x520(%rbp), %ymm4
               	vmovups	-0x540(%rbp), %ymm5
               	vmovups	-0x560(%rbp), %ymm6
               	vpaddd	%ymm6, %ymm7, %ymm7
               	vpsubd	%ymm7, %ymm8, %ymm8
               	vpaddd	%ymm8, %ymm9, %ymm9
               	vpxor	%ymm9, %ymm10, %ymm10
               	vpaddd	%ymm10, %ymm11, %ymm11
               	vpsubd	%ymm11, %ymm12, %ymm12
               	vpaddd	%ymm12, %ymm13, %ymm13
               	vmovups	-0x260(%rbp), %ymm14
               	vpxor	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2c0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm1
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpaddd	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm4, %ymm4
               	vpaddd	%ymm4, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm6, %ymm6
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm1, -0x4c0(%rbp)
               	vmovups	%ymm2, -0x4e0(%rbp)
               	vmovups	%ymm3, -0x500(%rbp)
               	vmovups	%ymm4, -0x520(%rbp)
               	vmovups	%ymm5, -0x540(%rbp)
               	vmovups	%ymm6, -0x560(%rbp)
               	movl	$0x6, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x460(%rbp), %ymm11
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x4c0(%rbp), %ymm1
               	vmovups	-0x4e0(%rbp), %ymm2
               	vmovups	-0x500(%rbp), %ymm3
               	vmovups	-0x520(%rbp), %ymm4
               	vmovups	-0x540(%rbp), %ymm5
               	vmovups	-0x560(%rbp), %ymm6
               	vpaddd	%ymm6, %ymm7, %ymm7
               	vpsubd	%ymm7, %ymm8, %ymm8
               	vpaddd	%ymm8, %ymm9, %ymm9
               	vpxor	%ymm9, %ymm10, %ymm10
               	vpaddd	%ymm10, %ymm11, %ymm11
               	vpsubd	%ymm11, %ymm12, %ymm12
               	vpaddd	%ymm12, %ymm13, %ymm13
               	vmovups	-0x260(%rbp), %ymm14
               	vpxor	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2c0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm1
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpaddd	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm4, %ymm4
               	vpaddd	%ymm4, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm6, %ymm6
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm1, -0x4c0(%rbp)
               	vmovups	%ymm2, -0x4e0(%rbp)
               	vmovups	%ymm3, -0x500(%rbp)
               	vmovups	%ymm4, -0x520(%rbp)
               	vmovups	%ymm5, -0x540(%rbp)
               	vmovups	%ymm6, -0x560(%rbp)
               	movl	$0x7, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x460(%rbp), %ymm11
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x4c0(%rbp), %ymm1
               	vmovups	-0x4e0(%rbp), %ymm2
               	vmovups	-0x500(%rbp), %ymm3
               	vmovups	-0x520(%rbp), %ymm4
               	vmovups	-0x540(%rbp), %ymm5
               	vmovups	-0x560(%rbp), %ymm6
               	vpaddd	%ymm6, %ymm7, %ymm7
               	vpsubd	%ymm7, %ymm8, %ymm8
               	vpaddd	%ymm8, %ymm9, %ymm9
               	vpxor	%ymm9, %ymm10, %ymm10
               	vpaddd	%ymm10, %ymm11, %ymm11
               	vpsubd	%ymm11, %ymm12, %ymm12
               	vpaddd	%ymm12, %ymm13, %ymm13
               	vmovups	-0x260(%rbp), %ymm14
               	vpxor	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2c0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm1
               	vpxor	%ymm1, %ymm2, %ymm2
               	vpaddd	%ymm2, %ymm3, %ymm3
               	vpsubd	%ymm3, %ymm4, %ymm4
               	vpaddd	%ymm4, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm6, %ymm6
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm1, -0x4c0(%rbp)
               	vmovups	%ymm2, -0x4e0(%rbp)
               	vmovups	%ymm3, -0x500(%rbp)
               	vmovups	%ymm4, -0x520(%rbp)
               	vmovups	%ymm5, -0x540(%rbp)
               	vmovups	%ymm6, -0x560(%rbp)
               	movl	$0x8, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x460(%rbp), %ymm11
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x4c0(%rbp), %ymm1
               	vmovups	-0x4e0(%rbp), %ymm2
               	vmovups	-0x500(%rbp), %ymm3
               	vmovups	-0x520(%rbp), %ymm4
               	vmovups	-0x540(%rbp), %ymm5
               	vmovups	-0x560(%rbp), %ymm6
               	vpaddd	%ymm6, %ymm7, %ymm7
               	vpsubd	%ymm7, %ymm8, %ymm8
               	vpaddd	%ymm8, %ymm9, %ymm9
               	vpxor	%ymm9, %ymm10, %ymm10
               	vpaddd	%ymm10, %ymm11, %ymm11
               	vpsubd	%ymm11, %ymm12, %ymm12
               	vpaddd	%ymm12, %ymm13, %ymm13
               	vmovups	-0x260(%rbp), %ymm14
               	vpxor	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2c0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2e0(%rbp)
               	vmovups	0xa0(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm1, %ymm0
               	vpxor	%ymm0, %ymm2, %ymm1
               	vpaddd	%ymm1, %ymm3, %ymm2
               	vpsubd	%ymm2, %ymm4, %ymm3
               	vpaddd	%ymm3, %ymm5, %ymm4
               	vpxor	%ymm4, %ymm6, %ymm5
               	vmovups	%ymm7, -0x3e0(%rbp)
               	vmovups	%ymm8, -0x400(%rbp)
               	vmovups	%ymm9, -0x420(%rbp)
               	vmovups	%ymm10, -0x440(%rbp)
               	vmovups	%ymm11, -0x460(%rbp)
               	vmovups	%ymm12, -0x480(%rbp)
               	vmovups	%ymm13, -0x4a0(%rbp)
               	vmovups	%ymm0, -0x4c0(%rbp)
               	vmovups	%ymm1, -0x4e0(%rbp)
               	vmovups	%ymm2, -0x500(%rbp)
               	vmovups	%ymm3, -0x520(%rbp)
               	vmovups	%ymm4, -0x540(%rbp)
               	vmovups	%ymm5, -0x560(%rbp)
               	movl	$0x9, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x3e0(%rbp), %ymm7
               	vmovups	-0x400(%rbp), %ymm8
               	vmovups	-0x420(%rbp), %ymm9
               	vmovups	-0x440(%rbp), %ymm10
               	vmovups	-0x460(%rbp), %ymm11
               	vmovups	-0x480(%rbp), %ymm12
               	vmovups	-0x4a0(%rbp), %ymm13
               	vmovups	-0x4c0(%rbp), %ymm0
               	vmovups	-0x4e0(%rbp), %ymm1
               	vmovups	-0x500(%rbp), %ymm2
               	vmovups	-0x520(%rbp), %ymm3
               	vmovups	-0x540(%rbp), %ymm4
               	vmovups	-0x560(%rbp), %ymm5
               	vpaddd	%ymm5, %ymm7, %ymm6
               	vpsubd	%ymm6, %ymm8, %ymm7
               	vpaddd	%ymm7, %ymm9, %ymm8
               	vpxor	%ymm8, %ymm10, %ymm9
               	vpaddd	%ymm9, %ymm11, %ymm10
               	vpsubd	%ymm10, %ymm12, %ymm11
               	vpaddd	%ymm11, %ymm13, %ymm12
               	vmovups	-0x260(%rbp), %ymm14
               	vpxor	%ymm12, %ymm14, %ymm13
               	vmovups	-0x280(%rbp), %ymm14
               	vpaddd	%ymm13, %ymm14, %ymm14
               	vmovups	%ymm14, -0x260(%rbp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	-0x260(%rbp), %ymm15
               	vpsubd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x280(%rbp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	-0x280(%rbp), %ymm15
               	vpaddd	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2a0(%rbp)
               	vmovups	-0x2e0(%rbp), %ymm14
               	vmovups	-0x2a0(%rbp), %ymm15
               	vpxor	%ymm15, %ymm14, %ymm14
               	vmovups	%ymm14, -0x2c0(%rbp)
               	xorl	%esi, %esi
               	leaq	-0x240(%rbp), %rcx
               	movq	%rsi, %rax
               	shlq	$0x5, %rax
               	leaq	(%rcx,%rax), %rdx
               	movl	%esi, %ecx
               	shll	$0x3, %ecx
               	movl	%ecx, (%rdx)
               	leal	0x1(%rcx), %eax
               	movl	%eax, 0x4(%rdx)
               	leal	0x2(%rcx), %eax
               	movl	%eax, 0x8(%rdx)
               	leal	0x3(%rcx), %eax
               	movl	%eax, 0xc(%rdx)
               	leal	0x4(%rcx), %eax
               	movl	%eax, 0x10(%rdx)
               	leal	0x5(%rcx), %eax
               	movl	%eax, 0x14(%rdx)
               	leal	0x6(%rcx), %eax
               	movl	%eax, 0x18(%rdx)
               	leal	0x7(%rcx), %eax
               	movl	%eax, 0x1c(%rdx)
               	incq	%rsi
               	cmpl	$0x12, %esi
               	jl	<addr>
               	xorl	%r11d, %r11d
               	xorl	%r8d, %r8d
               	leaq	-0x240(%rbp), %r10
               	movl	-0x240(%rbp,%r8,4), %ecx
               	movl	%ecx, %eax
               	addl	0xa0(%rsp,%r8,4), %eax
               	movl	%eax, -0x240(%rbp,%r8,4)
               	movl	$0x1, %esi
               	jmp	<addr>
               	movl	%ecx, (%r9,%r8,4)
               	incq	%rsi
               	cmpl	$0x12, %esi
               	jge	<addr>
               	movq	%rsi, %rax
               	shlq	$0x5, %rax
               	leaq	(%r10,%rax), %r9
               	movl	(%r9,%r8,4), %ecx
               	leaq	-0x1(%rsi), %rax
               	shlq	$0x5, %rax
               	addq	%r10, %rax
               	movl	(%rax,%r8,4), %edi
               	movl	%esi, %edx
               	andl	$0x3, %edx
               	cmpl	$0x3, %edx
               	jl	<addr>
               	subl	%edi, %ecx
               	jmp	<addr>
               	cmpl	$0x1, %edx
               	je	<addr>
               	addl	%edi, %ecx
               	jmp	<addr>
               	xorl	%edi, %ecx
               	jmp	<addr>
               	incq	%r8
               	cmpl	$0x8, %r8d
               	jl	<addr>
               	incl	%r11d
               	cmpl	$0xa, %r11d
               	jl	<addr>
               	leaq	%cs:0x140(%rsp), %r8
               	vmovups	%ymm0, 0x140(%rsp)
               	vmovups	%ymm1, 0x160(%rsp)
               	vmovups	%ymm2, 0x180(%rsp)
               	vmovups	%ymm3, 0x1a0(%rsp)
               	vmovups	%ymm4, 0x1c0(%rsp)
               	vmovups	%ymm5, 0x1e0(%rsp)
               	vmovups	%ymm6, 0x200(%rsp)
               	vmovups	%ymm7, 0x220(%rsp)
               	vmovups	%ymm8, 0x240(%rsp)
               	vmovups	%ymm9, 0x260(%rsp)
               	vmovups	%ymm10, 0x280(%rsp)
               	vmovups	%ymm11, 0x2a0(%rsp)
               	vmovups	%ymm12, 0x2c0(%rsp)
               	vmovups	%ymm13, 0x2e0(%rsp)
               	vmovups	-0x260(%rbp), %ymm14
               	vmovups	%ymm14, 0x300(%rsp)
               	vmovups	-0x280(%rbp), %ymm14
               	vmovups	%ymm14, 0x320(%rsp)
               	vmovups	-0x2a0(%rbp), %ymm14
               	vmovups	%ymm14, 0x340(%rsp)
               	vmovups	-0x2c0(%rbp), %ymm14
               	vmovups	%ymm14, 0x360(%rsp)
               	xorl	%edi, %edi
               	vzeroupper
               	movq	%rdi, %rcx
               	shlq	$0x5, %rcx
               	leaq	(%r8,%rcx), %rdx
               	movl	(%rdx), %esi
               	leaq	-0x240(%rbp), %rax
               	addq	%rax, %rcx
               	cmpl	(%rcx), %esi
               	jne	<addr>
               	movl	0x4(%rdx), %esi
               	cmpl	0x4(%rcx), %esi
               	jne	<addr>
               	movl	0x8(%rdx), %esi
               	nopw	(%rax,%rax)
               	cmpl	0x8(%rcx), %esi
               	jne	<addr>
               	movl	0xc(%rdx), %esi
               	cmpl	0xc(%rcx), %esi
               	jne	<addr>
               	movl	0x10(%rdx), %esi
               	cmpl	0x10(%rcx), %esi
               	jne	<addr>
               	movl	%cs:0x14(%rdx), %esi
               	cmpl	0x14(%rcx), %esi
               	jne	<addr>
               	movl	0x18(%rdx), %esi
               	cmpl	0x18(%rcx), %esi
               	jne	<addr>
               	movl	0x1c(%rdx), %edx
               	cmpl	0x1c(%rcx), %edx
               	jne	<addr>
               	incq	%rdi
               	nopl	(%rax,%rax)
               	cmpl	$0x12, %edi
               	jl	<addr>
               	movl	<rip>, %eax # <addr>
               	xorl	%edx, %edx
               	movl	$0x1e, %ecx
               	cmpl	$0x2d, %eax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	leave
               	retq
               	leal	0xa(%rdi), %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x6, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x4, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x3, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x2, %eax
               	leave
               	retq
               	vzeroupper
               	movl	$0x1, %eax
               	leave
               	retq
