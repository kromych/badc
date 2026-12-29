
vector_arithmetic_in_whole_registers.x64:	file format elf64-x86-64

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
               	vpaddb	%xmm1, %xmm0, %xmm2
               	vpsubb	%xmm1, %xmm0, %xmm3
               	vpxor	%xmm3, %xmm2, %xmm2
               	vpand	%xmm1, %xmm0, %xmm0
               	vpor	%xmm0, %xmm2, %xmm0
               	retq

<s_ops>:
               	vpmullw	%xmm1, %xmm0, %xmm2
               	vpsubw	%xmm1, %xmm0, %xmm0
               	vpaddw	%xmm0, %xmm2, %xmm0
               	retq

<i_ops>:
               	vpaddd	%xmm1, %xmm0, %xmm2
               	vpsubd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm2, %eax
               	movslq	%eax, %rax
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	imull	%ecx, %eax
               	vmovd	%eax, %xmm1
               	vpextrd	$0x1, %xmm2, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x1, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	imull	%ecx, %eax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vpextrd	$0x2, %xmm2, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x2, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	imull	%ecx, %eax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x3, %xmm2, %eax
               	movslq	%eax, %rax
               	vpextrd	$0x3, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	imull	%ecx, %eax
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	retq

<u_ops>:
               	vpsubd	%xmm1, %xmm0, %xmm2
               	vpor	%xmm1, %xmm0, %xmm0
               	vpxor	%xmm0, %xmm2, %xmm0
               	retq

<l_ops>:
               	vpaddq	%xmm1, %xmm0, %xmm2
               	vpand	%xmm1, %xmm0, %xmm0
               	vpsubq	%xmm0, %xmm2, %xmm0
               	retq

<f_ops>:
               	vmulps	%xmm1, %xmm0, %xmm2
               	vaddps	%xmm0, %xmm2, %xmm2
               	vsubps	%xmm0, %xmm1, %xmm0
               	vdivps	%xmm0, %xmm2, %xmm0
               	retq

<d_ops>:
               	vsubpd	%xmm1, %xmm0, %xmm2
               	vaddpd	%xmm1, %xmm0, %xmm0
               	vmulpd	%xmm0, %xmm2, %xmm0
               	vdivpd	%xmm1, %xmm0, %xmm0
               	retq

<b8_ops>:
               	vpaddb	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm0, %rax
               	vmovq	%xmm1, %rcx
               	orq	%rcx, %rax
               	vmovq	%xmm2, %rcx
               	xorq	%rax, %rcx
               	movq	%rcx, %xmm0
               	retq

<h8_ops>:
               	vpmullw	%xmm1, %xmm0, %xmm1
               	vpsubw	%xmm0, %xmm1, %xmm0
               	retq

<i8_ops>:
               	vpsubd	%xmm1, %xmm0, %xmm2
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm2, %rax
               	vmovq	%xmm0, %rcx
               	andq	%rcx, %rax
               	movq	%rax, %xmm0
               	retq

<f8_ops>:
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	subss	%xmm3, %xmm2
               	vpermilps	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0,0,0]
               	vpermilps	$0x1, %xmm1, %xmm3 # xmm3 = xmm1[1,0,0,0]
               	subss	%xmm3, %xmm0
               	vmovaps	%xmm1, %xmm3
               	divss	%xmm3, %xmm2
               	vmovd	%xmm2, %r11d
               	vmovd	%r11d, %xmm2
               	vpermilps	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0,0,0]
               	divss	%xmm1, %xmm0
               	vmovd	%xmm0, %r11d
               	movapd	%xmm2, %xmm0
               	vpinsrd	$0x1, %r11d, %xmm0, %xmm0
               	retq

<main>:
               	subq	$0xf8, %rsp
               	movw	$0xc19c, (%rsp)         # imm = 0xC19C
               	movw	$0x6c7f, 0x10(%rsp)     # imm = 0x6C7F
               	movw	$0xbe6, 0x2(%rsp)       # imm = 0xBE6
               	movw	$0x4659, 0x12(%rsp)     # imm = 0x4659
               	movw	$0x5530, 0x4(%rsp)      # imm = 0x5530
               	movw	$0x2033, 0x14(%rsp)     # imm = 0x2033
               	movw	$0x9f7a, 0x6(%rsp)      # imm = 0x9F7A
               	movw	$0xfa0d, 0x16(%rsp)     # imm = 0xFA0D
               	movw	$0xe9c4, 0x8(%rsp)      # imm = 0xE9C4
               	movw	$0xd4e7, 0x18(%rsp)     # imm = 0xD4E7
               	movw	$0x330e, 0xa(%rsp)      # imm = 0x330E
               	movw	$0xaec1, 0x1a(%rsp)     # imm = 0xAEC1
               	movw	$0x7d58, 0xc(%rsp)      # imm = 0x7D58
               	movw	$0x889b, 0x1c(%rsp)     # imm = 0x889B
               	movw	$0xc7a2, 0xe(%rsp)      # imm = 0xC7A2
               	movw	$0x6275, 0x1e(%rsp)     # imm = 0x6275
               	movl	$0xadf98ad0, 0x20(%rsp) # imm = 0xADF98AD0
               	movl	$0xa0003, 0x30(%rsp)    # imm = 0xA0003
               	movl	$0xf44bd122, 0x24(%rsp) # imm = 0xF44BD122
               	movl	$0x180011, 0x34(%rsp)   # imm = 0x180011
               	movl	$0x3a9d1774, 0x28(%rsp) # imm = 0x3A9D1774
               	movl	$0x26001f, 0x38(%rsp)   # imm = 0x26001F
               	movl	$0x80ef5dc6, 0x2c(%rsp) # imm = 0x80EF5DC6
               	movl	$0x34002d, 0x3c(%rsp)   # imm = 0x34002D
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0xe0(%rsp)
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0xd0(%rsp)
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0xc0(%rsp)
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0xb0(%rsp)
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0xa0(%rsp)
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0x90(%rsp)
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0x80(%rsp)
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0x70(%rsp)
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0x60(%rsp)
               	vmovdqu	<rip>, %xmm14
               	movups	%xmm14, 0x50(%rsp)
               	movups	(%rsp), %xmm0
               	movups	0x10(%rsp), %xmm1
               	callq	<addr>
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movsbq	(%rsp,%rax), %rcx
               	movsbq	0x10(%rsp,%rax), %rdx
               	addl	%edx, %ecx
               	movsbq	%cl, %rcx
               	movsbq	(%rsp,%rax), %rdx
               	movsbq	0x10(%rsp,%rax), %rsi
               	subl	%esi, %edx
               	movsbq	%dl, %rdx
               	xorl	%edx, %ecx
               	movsbq	(%rsp,%rax), %rdx
               	movsbq	0x10(%rsp,%rax), %rsi
               	andl	%esi, %edx
               	orl	%edx, %ecx
               	movsbq	0x40(%rsp,%rax), %rdx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	0x20(%rsp), %xmm0
               	movups	0x30(%rsp), %xmm1
               	callq	<addr>
               	movups	%xmm0, 0x40(%rsp)
               	xorl	%eax, %eax
               	movswq	0x20(%rsp,%rax,2), %rcx
               	movswq	0x30(%rsp,%rax,2), %rdx
               	subl	%edx, %ecx
               	movswq	0x20(%rsp,%rax,2), %rdx
               	movswq	0x30(%rsp,%rax,2), %rsi
               	imull	%esi, %edx
               	movswq	%dx, %rdx
               	movswq	%cx, %rcx
               	addl	%edx, %ecx
               	movswq	0x40(%rsp,%rax,2), %rdx
               	movswq	%cx, %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	movups	0xe0(%rsp), %xmm0
               	movups	0xd0(%rsp), %xmm1
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x3e31f000, %rax       # imm = 0x3E31F000
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0xf8, %rsp
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x4b2a22f8, %rax      # imm = 0xB4D5DD08
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x2a84fae0, %rax      # imm = 0xD57B0520
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x5fde97b8, %rax      # imm = 0xA0216848
               	jne	<addr>
               	movups	0xc0(%rsp), %xmm0
               	movups	0xb0(%rsp), %xmm1
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	cmpq	$0x2ffffff0, %rax       # imm = 0x2FFFFFF0
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0xf8, %rsp
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	cmpq	$0x3fffffe0, %rax       # imm = 0x3FFFFFE0
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	cmpq	$0x4ffffff0, %rax       # imm = 0x4FFFFFF0
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	cmpq	$0x5fffffc0, %rax       # imm = 0x5FFFFFC0
               	jne	<addr>
               	movups	0x80(%rsp), %xmm0
               	movups	0x70(%rsp), %xmm1
               	callq	<addr>
               	vmovq	%xmm0, %rax
               	movabsq	$0x7ffffffffffffff0, %r11 # imm = 0x7FFFFFFFFFFFFFF0
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0xf8, %rsp
               	retq
               	vpextrq	$0x1, %xmm0, %rax
               	movabsq	$0x7ffffffffffffff1, %r11 # imm = 0x7FFFFFFFFFFFFFF1
               	cmpq	%r11, %rax
               	jne	<addr>
               	movups	0xa0(%rsp), %xmm0
               	movups	0x90(%rsp), %xmm1
               	callq	<addr>
               	movss	<rip>, %xmm1
               	movapd	%xmm1, %xmm3
               	movss	<rip>, %xmm2
               	movapd	%xmm2, %xmm4
               	mulss	%xmm4, %xmm3
               	movapd	%xmm1, %xmm4
               	addss	%xmm4, %xmm3
               	vmovaps	%xmm0, %xmm4
               	subss	%xmm1, %xmm2
               	vdivss	%xmm2, %xmm3, %xmm1
               	ucomiss	%xmm1, %xmm4
               	jp	<addr>
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0xf8, %rsp
               	retq
               	movss	<rip>, %xmm1
               	movapd	%xmm1, %xmm3
               	movss	<rip>, %xmm2
               	movapd	%xmm2, %xmm4
               	mulss	%xmm4, %xmm3
               	movapd	%xmm1, %xmm4
               	addss	%xmm4, %xmm3
               	vpermilps	$0x1, %xmm0, %xmm4 # xmm4 = xmm0[1,0,0,0]
               	subss	%xmm1, %xmm2
               	vdivss	%xmm2, %xmm3, %xmm1
               	ucomiss	%xmm1, %xmm4
               	jp	<addr>
               	jne	<addr>
               	movss	<rip>, %xmm1
               	movapd	%xmm1, %xmm3
               	movss	<rip>, %xmm2
               	movapd	%xmm2, %xmm4
               	mulss	%xmm4, %xmm3
               	movapd	%xmm1, %xmm4
               	addss	%xmm4, %xmm3
               	vpermilps	$0x2, %xmm0, %xmm4 # xmm4 = xmm0[2,0,0,0]
               	subss	%xmm1, %xmm2
               	vdivss	%xmm2, %xmm3, %xmm1
               	ucomiss	%xmm1, %xmm4
               	jp	<addr>
               	jne	<addr>
               	movss	<rip>, %xmm1
               	movapd	%xmm1, %xmm3
               	movss	<rip>, %xmm2
               	movapd	%xmm2, %xmm4
               	mulss	%xmm4, %xmm3
               	movapd	%xmm1, %xmm4
               	addss	%xmm4, %xmm3
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	subss	%xmm1, %xmm2
               	vdivss	%xmm2, %xmm3, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movups	0x60(%rsp), %xmm0
               	movups	0x50(%rsp), %xmm1
               	callq	<addr>
               	movsd	<rip>, %xmm2
               	movapd	%xmm2, %xmm3
               	movsd	<rip>, %xmm1
               	movapd	%xmm1, %xmm4
               	subsd	%xmm4, %xmm3
               	movapd	%xmm1, %xmm4
               	addsd	%xmm4, %xmm2
               	vmulsd	%xmm2, %xmm3, %xmm2
               	vmovapd	%xmm0, %xmm3
               	divsd	%xmm1, %xmm2
               	ucomisd	%xmm2, %xmm3
               	jp	<addr>
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0xf8, %rsp
               	retq
               	movsd	<rip>, %xmm2
               	movapd	%xmm2, %xmm3
               	movsd	<rip>, %xmm1
               	movapd	%xmm1, %xmm4
               	subsd	%xmm4, %xmm3
               	movapd	%xmm1, %xmm4
               	addsd	%xmm4, %xmm2
               	vmulsd	%xmm2, %xmm3, %xmm2
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	divsd	%xmm1, %xmm2
               	ucomisd	%xmm2, %xmm0
               	jp	<addr>
               	jne	<addr>
               	vmovq	<rip>, %xmm0
               	vmovq	<rip>, %xmm1
               	vmovq	<rip>, %xmm14
               	movsd	%xmm14, 0xe8(%rsp)
               	vmovq	<rip>, %xmm14
               	movsd	%xmm14, 0xe0(%rsp)
               	movl	$0x40200000, %eax       # imm = 0x40200000
               	vmovd	%eax, %xmm2
               	movl	$0x3f000000, %eax       # imm = 0x3F000000
               	vmovd	%eax, %xmm3
               	vmovq	<rip>, %xmm14
               	movsd	%xmm14, 0xd8(%rsp)
               	vmovq	<rip>, %xmm14
               	movsd	%xmm14, 0xd0(%rsp)
               	movl	$0x40600000, %eax       # imm = 0x40600000
               	movapd	%xmm2, %xmm14
               	vpinsrd	$0x1, %eax, %xmm14, %xmm14
               	movsd	%xmm14, 0xc8(%rsp)
               	movl	$0x3fc00000, %eax       # imm = 0x3FC00000
               	movapd	%xmm3, %xmm14
               	vpinsrd	$0x1, %eax, %xmm14, %xmm14
               	movsd	%xmm14, 0xc0(%rsp)
               	callq	<addr>
               	vpextrb	$0x0, %xmm0, %eax
               	cmpq	$0xc0, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0xf8, %rsp
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	cmpq	$0x90, %rax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	cmpq	$0xe8, %rax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	cmpq	$0x6, %rax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	cmpq	$0xfc, %rax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	cmpq	$0x8c, %rax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	cmpq	$0xd0, %rax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	cmpq	$0x5a, %rax
               	jne	<addr>
               	movsd	0xe8(%rsp), %xmm0
               	movsd	0xe0(%rsp), %xmm1
               	callq	<addr>
               	vpextrw	$0x0, %xmm0, %eax
               	movswq	%ax, %rax
               	cmpq	$0x2b40, %rax           # imm = 0x2B40
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0xf8, %rsp
               	retq
               	vpextrw	$0x1, %xmm0, %eax
               	movswq	%ax, %rax
               	cmpq	$0x2eaf, %rax           # imm = 0x2EAF
               	jne	<addr>
               	vpextrw	$0x2, %xmm0, %eax
               	movswq	%ax, %rax
               	cmpq	$-0x6d70, %rax          # imm = 0x9290
               	jne	<addr>
               	vpextrw	$0x3, %xmm0, %eax
               	movswq	%ax, %rax
               	cmpq	$0x56e3, %rax           # imm = 0x56E3
               	jne	<addr>
               	movsd	0xd8(%rsp), %xmm0
               	movsd	0xd0(%rsp), %xmm1
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0xf8, %rsp
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movsd	0xc8(%rsp), %xmm0
               	movsd	0xc0(%rsp), %xmm1
               	callq	<addr>
               	movss	<rip>, %xmm1
               	movapd	%xmm1, %xmm2
               	movss	<rip>, %xmm1
               	movapd	%xmm1, %xmm3
               	subss	%xmm3, %xmm2
               	vmovaps	%xmm0, %xmm3
               	divss	%xmm1, %xmm2
               	ucomiss	%xmm2, %xmm3
               	jp	<addr>
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0xf8, %rsp
               	retq
               	movss	<rip>, %xmm1
               	movapd	%xmm1, %xmm2
               	movss	<rip>, %xmm1
               	movapd	%xmm1, %xmm3
               	subss	%xmm3, %xmm2
               	vpermilps	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0,0,0]
               	divss	%xmm1, %xmm2
               	ucomiss	%xmm2, %xmm0
               	jp	<addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0xf8, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0xf8, %rsp
               	retq
