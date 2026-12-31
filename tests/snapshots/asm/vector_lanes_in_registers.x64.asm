
vector_lanes_in_registers.x64:	file format elf64-x86-64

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

<put_c>:
               	movsbq	%dil, %rdi
               	vpinsrb	$0x3, %edi, %xmm0, %xmm0
               	leal	-0x1(%rdi), %eax
               	vpinsrb	$0xf, %eax, %xmm0, %xmm0
               	vpaddb	%xmm0, %xmm0, %xmm0
               	retq

<get_c>:
               	vpaddb	%xmm0, %xmm0, %xmm1
               	vpextrb	$0x5, %xmm1, %eax
               	movsbq	%al, %rax
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	vpextrb	$0xf, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	addq	%rcx, %rax
               	retq

<get_uc>:
               	vpaddb	%xmm0, %xmm0, %xmm0
               	vpextrb	$0x9, %xmm0, %eax
               	retq

<put_s>:
               	movswq	%di, %rdi
               	vpinsrw	$0x0, %edi, %xmm0, %xmm0
               	vpinsrw	$0x7, %edi, %xmm0, %xmm0
               	vpsubw	%xmm0, %xmm0, %xmm1
               	vpaddw	%xmm0, %xmm1, %xmm0
               	retq

<get_s>:
               	vpor	%xmm0, %xmm0, %xmm0
               	vpextrw	$0x6, %xmm0, %eax
               	movswq	%ax, %rax
               	retq

<get_us>:
               	vpor	%xmm0, %xmm0, %xmm0
               	vpextrw	$0x1, %xmm0, %eax
               	retq

<put_i>:
               	vpinsrd	$0x2, %edi, %xmm0, %xmm0
               	vpxor	<rip>, %xmm0, %xmm0
               	retq

<get_i>:
               	vpaddd	%xmm0, %xmm0, %xmm0
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	retq

<get_u>:
               	vpaddd	%xmm0, %xmm0, %xmm0
               	vpextrd	$0x3, %xmm0, %eax
               	retq

<mk_l>:
               	vmovq	%rdi, %xmm0
               	vpinsrq	$0x1, %rsi, %xmm0, %xmm0
               	vpaddq	%xmm0, %xmm0, %xmm0
               	retq

<get_l>:
               	movl	$0x3, %ecx
               	vpextrq	$0x1, %xmm0, %rax
               	imulq	%rcx, %rax
               	retq

<put_f>:
               	vmovaps	%xmm0, %xmm2
               	vmulss	<rip>, %xmm2, %xmm2
               	vmulss	<rip>, %xmm1, %xmm1
               	vinsertps	$0x10, %xmm1, %xmm2, %xmm1 # xmm1 = xmm2[0],xmm1[0],xmm2[2,3]
               	vpermilps	$0x2, %xmm0, %xmm2 # xmm2 = xmm0[2,0,0,0]
               	vmulss	<rip>, %xmm2, %xmm2
               	vinsertps	$0x20, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0,1],xmm2[0],xmm1[3]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vmulss	<rip>, %xmm0, %xmm0
               	vinsertps	$0x30, %xmm0, %xmm1, %xmm0 # xmm0 = xmm1[0,1,2],xmm0[0]
               	retq

<get_f>:
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vaddss	<rip>, %xmm0, %xmm0
               	retq

<put_d>:
               	vsubsd	<rip>, %xmm0, %xmm0
               	vsubsd	<rip>, %xmm1, %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	retq

<get_d>:
               	vmulpd	%xmm0, %xmm0, %xmm1
               	vmulpd	%xmm0, %xmm0, %xmm0
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vaddsd	%xmm0, %xmm1, %xmm0
               	retq

<put_i8>:
               	vmovdqa	%xmm0, %xmm1
               	vpinsrd	$0x1, %edi, %xmm1, %xmm1
               	vinserti128	$0x0, %xmm1, %ymm0, %ymm1
               	movl	%edi, %eax
               	negl	%eax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vpaddd	%ymm0, %ymm0, %ymm0
               	retq

<get_i8>:
               	vpaddd	%ymm0, %ymm0, %ymm1
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrd	$0x3, %xmm1, %eax
               	movslq	%eax, %rax
               	vpaddd	%ymm0, %ymm0, %ymm0
               	vpextrd	$0x2, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	subq	%rcx, %rax
               	vzeroupper
               	retq

<put_d4>:
               	vextracti128	$0x1, %ymm0, %xmm2
               	vunpcklpd	%xmm1, %xmm2, %xmm1 # xmm1 = xmm2[0],xmm1[0]
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmulpd	%ymm0, %ymm0, %ymm0
               	retq

<get_d4>:
               	vaddpd	%ymm0, %ymm0, %ymm0
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	retq

<get_s16>:
               	vpaddw	%ymm0, %ymm0, %ymm0
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrw	$0x5, %xmm0, %eax
               	movswq	%ax, %rax
               	vzeroupper
               	retq

<put_i16>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movq	0x10(%rbp), %r10
               	movq	%r10, (%rsp)
               	movq	0x18(%rbp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x20(%rbp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x28(%rbp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x30(%rbp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x38(%rbp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x40(%rbp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x48(%rbp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rdi, %rax
               	movl	%esi, 0x34(%rsp)
               	vmovups	(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm0, %ymm1
               	vmovups	0x20(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm0, %ymm0
               	vmovups	%ymm1, (%rax)
               	vmovups	%ymm0, 0x20(%rax)
               	vzeroupper
               	leave
               	retq

<get_i16>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movq	0x10(%rbp), %r10
               	movq	%r10, (%rsp)
               	movq	0x18(%rbp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x20(%rbp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x28(%rbp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x30(%rbp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x38(%rbp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x40(%rbp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x48(%rbp), %r10
               	movq	%r10, 0x38(%rsp)
               	vmovups	0x20(%rsp), %ymm0
               	vpaddd	%ymm0, %ymm0, %ymm0
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpextrd	$0x2, %xmm15, %eax
               	movslq	%eax, %rax
               	vzeroupper
               	leave
               	retq

<get_l8>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movq	0x10(%rbp), %r10
               	movq	%r10, (%rsp)
               	movq	0x18(%rbp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	0x20(%rbp), %r10
               	movq	%r10, 0x10(%rsp)
               	movq	0x28(%rbp), %r10
               	movq	%r10, 0x18(%rsp)
               	movq	0x30(%rbp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x38(%rbp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	0x40(%rbp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	0x48(%rbp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	0x28(%rsp), %rax
               	decq	%rax
               	leave
               	retq

<three>:
               	movq	%rdi, %rax
               	xorl	%ecx, %ecx
               	vmovd	%xmm0, %r11d
               	vmovd	%r11d, %xmm0
               	movsd	%xmm0, (%rax)
               	vmovd	%xmm1, %r11d
               	movq	%rcx, %xmm0
               	vpinsrd	$0x1, %r11d, %xmm0, %xmm0
               	movsd	%xmm0, 0x8(%rax)
               	vmovd	%xmm2, %r11d
               	vmovd	%r11d, %xmm0
               	movsd	%xmm0, 0x10(%rax)
               	retq

<first_v2f_0>:
               	vmovd	%xmm0, %r11d
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x0, %r11d, %xmm0, %xmm0
               	retq

<first_v2f_1>:
               	vmovd	%xmm0, %r11d
               	movapd	%xmm1, %xmm0
               	vpinsrd	$0x1, %r11d, %xmm0, %xmm0
               	retq

<first_v4f_0>:
               	vinsertps	$0x0, %xmm0, %xmm1, %xmm0 # xmm0 = xmm0[0],xmm1[1,2,3]
               	retq

<first_v4f_1>:
               	vinsertps	$0x10, %xmm0, %xmm1, %xmm0 # xmm0 = xmm1[0],xmm0[0],xmm1[2,3]
               	retq

<first_v2d_0>:
               	vmovq	%xmm0, %r11
               	movapd	%xmm1, %xmm0
               	vpinsrq	$0x0, %r11, %xmm0, %xmm0
               	retq

<first_v2d_1>:
               	vunpcklpd	%xmm0, %xmm1, %xmm0 # xmm0 = xmm1[0],xmm0[0]
               	retq

<first_v4i_0>:
               	vpinsrd	$0x0, %edi, %xmm0, %xmm0
               	retq

<first_v8f_0>:
               	vmovdqa	%xmm1, %xmm2
               	vinsertps	$0x0, %xmm0, %xmm2, %xmm0 # xmm0 = xmm0[0],xmm2[1,2,3]
               	vinserti128	$0x0, %xmm0, %ymm1, %ymm0
               	retq

<first_v8f_4>:
               	vextracti128	$0x1, %ymm1, %xmm2
               	vinsertps	$0x0, %xmm0, %xmm2, %xmm0 # xmm0 = xmm0[0],xmm2[1,2,3]
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	retq

<first_v8f_5>:
               	vextracti128	$0x1, %ymm1, %xmm2
               	vinsertps	$0x10, %xmm0, %xmm2, %xmm0 # xmm0 = xmm2[0],xmm0[0],xmm2[2,3]
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	retq

<first_v4d_0>:
               	vmovdqa	%xmm1, %xmm2
               	vmovq	%xmm0, %r11
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x0, %r11, %xmm0, %xmm0
               	vinserti128	$0x0, %xmm0, %ymm1, %ymm0
               	retq

<first_v4d_2>:
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm0, %r11
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x0, %r11, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	retq

<first_v8i_0>:
               	vmovdqa	%xmm0, %xmm1
               	vpinsrd	$0x0, %edi, %xmm1, %xmm1
               	vinserti128	$0x0, %xmm1, %ymm0, %ymm0
               	retq

<first_v8i_4>:
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpinsrd	$0x0, %edi, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	retq

<turned>:
               	vpextrq	$0x1, %xmm0, %rax
               	vmovq	%rax, %xmm2
               	vmovq	%xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	movups	%xmm0, (%rdi)
               	vpextrq	$0x1, %xmm1, %rax
               	retq

<see>:
               	movss	(%rdi), %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	movss	%xmm0, (%rdi)
               	retq

<upper_lane>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x20, %rsp
               	andq	$-0x20, %rsp
               	vaddps	%ymm0, %ymm0, %ymm0
               	vextracti128	$0x1, %ymm0, %xmm3
               	vinsertps	$0x0, %xmm1, %xmm3, %xmm1 # xmm1 = xmm1[0],xmm3[1,2,3]
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm1
               	vinsertps	$0x30, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm2[0]
               	vinserti128	$0x0, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vpermilps	$0x3, %xmm3, %xmm0 # xmm0 = xmm3[3,0,0,0]
               	vmovss	%xmm0, 0x10(%rsp)
               	leaq	(%rsp), %rdi
               	vzeroupper
               	callq	<addr>
               	vmovss	0x10(%rsp), %xmm0
               	leave
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x40, %rsp
               	subq	$0xc0, %rsp
               	andq	$-0x40, %rsp
               	vmovdqu	<rip>, %xmm1
               	vmovups	%xmm1, -0x30(%rbp)
               	vmovaps	%xmm1, %xmm0
               	movq	$-0x3c, %rdi
               	callq	<addr>
               	vmovups	-0x30(%rbp), %xmm1
               	vmovups	%xmm0, 0x80(%rsp)
               	vmovups	%xmm1, -0x10(%rbp)
               	movb	$-0x3c, -0xd(%rbp)
               	movb	$-0x3d, -0x1(%rbp)
               	xorl	%eax, %eax
               	movsbq	0x80(%rsp,%rax), %rdi
               	movsbq	-0x10(%rbp,%rax), %rcx
               	shll	%ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %edi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovaps	%xmm1, %xmm0
               	callq	<addr>
               	cmpq	$0x74f9, %rax           # imm = 0x74F9
               	je	<addr>
               	movl	$0x2, %eax
               	leave
               	retq
               	vmovdqu	<rip>, %xmm0
               	callq	<addr>
               	cmpq	$0xa2, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	leave
               	retq
               	movl	$0xa6288ad0, 0x40(%rsp) # imm = 0xA6288AD0
               	movl	$0xdcd8c180, 0x44(%rsp) # imm = 0xDCD8C180
               	movl	$0x1388f830, 0x48(%rsp) # imm = 0x1388F830
               	movl	$0x4a382ee0, 0x4c(%rsp) # imm = 0x4A382EE0
               	movq	$-0x3039, %rdx          # imm = 0xCFC7
               	vmovups	0x40(%rsp), %xmm0
               	movq	%rdx, -0x28(%rbp)
               	movq	%rdx, %rdi
               	callq	<addr>
               	movq	-0x28(%rbp), %rdx
               	vmovups	%xmm0, 0x80(%rsp)
               	xorl	%eax, %eax
               	movswq	0x80(%rsp,%rax,2), %rdi
               	testl	%eax, %eax
               	je	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x7, %eax
               	jne	<addr>
               	movq	%rdx, %rcx
               	cmpl	%ecx, %edi
               	je	<addr>
               	jmp	<addr>
               	movswq	0x40(%rsp,%rax,2), %rcx
               	cmpl	%ecx, %edi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	vmovups	0x40(%rsp), %xmm0
               	callq	<addr>
               	movswq	0x4c(%rsp), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	leave
               	retq
               	vmovdqu	<rip>, %xmm0
               	callq	<addr>
               	cmpq	$0xfffe, %rax           # imm = 0xFFFE
               	je	<addr>
               	movl	$0x6, %eax
               	leave
               	retq
               	vmovdqu	<rip>, %xmm1
               	vmovups	%xmm1, -0x30(%rbp)
               	vmovaps	%xmm1, %xmm0
               	movl	$0x75bcd15, %edi        # imm = 0x75BCD15
               	callq	<addr>
               	vmovups	-0x30(%rbp), %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x7, %rax
               	jne	<addr>
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x8, %rax
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x75bcd15, %rax        # imm = 0x75BCD15
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x3b9aca08, %rax      # imm = 0xC46535F8
               	je	<addr>
               	movl	$0x7, %eax
               	leave
               	retq
               	vmovaps	%xmm1, %xmm0
               	callq	<addr>
               	cmpq	$-0x7735940e, %rax      # imm = 0x88CA6BF2
               	je	<addr>
               	movl	$0x8, %eax
               	leave
               	retq
               	vmovdqu	<rip>, %xmm0
               	callq	<addr>
               	movl	$0x80000002, %r11d      # imm = 0x80000002
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	leave
               	retq
               	movq	$-0x5, %rdi
               	movabsq	$0x123456789a, %rsi     # imm = 0x123456789A
               	callq	<addr>
               	vmovq	%xmm0, %rax
               	cmpq	$-0xa, %rax
               	jne	<addr>
               	vpextrq	$0x1, %xmm0, %rax
               	movabsq	$0x2468acf134, %r11     # imm = 0x2468ACF134
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	leave
               	retq
               	callq	<addr>
               	movabsq	$0x6d3a06d39c, %r11     # imm = 0x6D3A06D39C
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	leave
               	retq
               	vmovdqu	<rip>, %xmm2
               	vmovss	<rip>, %xmm1
               	vmovups	%xmm2, -0x30(%rbp)
               	vmovaps	%xmm2, %xmm0
               	callq	<addr>
               	vmovups	-0x30(%rbp), %xmm2
               	vmovaps	%xmm0, %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x2, %xmm0, %xmm1 # xmm1 = xmm0[2,0,0,0]
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xc, %eax
               	leave
               	retq
               	vmovaps	%xmm2, %xmm0
               	callq	<addr>
               	vucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xd, %eax
               	leave
               	retq
               	vmovdqu	<rip>, %xmm2
               	vmovsd	<rip>, %xmm1
               	vmovups	%xmm2, -0x30(%rbp)
               	vmovaps	%xmm2, %xmm0
               	callq	<addr>
               	vmovups	-0x30(%rbp), %xmm2
               	vmovapd	%xmm0, %xmm1
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xe, %eax
               	leave
               	retq
               	vmovaps	%xmm2, %xmm0
               	callq	<addr>
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xf, %eax
               	leave
               	retq
               	movabsq	$-0x2dc6bc003d0900, %rax # imm = 0xFFD23943FFC2F700
               	movq	%rax, 0x40(%rsp)
               	movabsq	$-0xf4236001e847a, %rax # imm = 0xFFF0BDC9FFE17B86
               	movq	%rax, 0x48(%rsp)
               	movabsq	$0xf424f0000000c, %rax  # imm = 0xF424F0000000C
               	movq	%rax, 0x50(%rsp)
               	movabsq	$0x2dc6d5001e8492, %rax # imm = 0x2DC6D5001E8492
               	movq	%rax, 0x58(%rsp)
               	vmovups	0x40(%rsp), %ymm0
               	movq	%rdx, -0x28(%rbp)
               	movl	$0x4d, %edi
               	callq	<addr>
               	movq	-0x28(%rbp), %rdx
               	vmovups	%ymm0, 0x80(%rsp)
               	xorl	%eax, %eax
               	vzeroupper
               	movl	0x80(%rsp,%rax,4), %edi
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	$0x4d, %ecx
               	shll	%ecx
               	cmpl	%ecx, %edi
               	je	<addr>
               	jmp	<addr>
               	cmpl	$0x6, %eax
               	jne	<addr>
               	movq	$-0x4d, %rcx
               	jmp	<addr>
               	movl	%cs:0x40(%rsp,%rax,4), %ecx
               	shll	%ecx
               	cmpl	%ecx, %edi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm0
               	callq	<addr>
               	vzeroupper
               	movl	0x5c(%rsp), %ecx
               	shll	%ecx
               	movslq	%ecx, %rdx
               	movl	0x48(%rsp), %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	subq	%rcx, %rdx
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x11, %eax
               	leave
               	retq
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm2
               	vmovsd	<rip>, %xmm1
               	vmovups	%ymm2, -0x40(%rbp)
               	vmovaps	%ymm2, %ymm0
               	callq	<addr>
               	vmovups	-0x40(%rbp), %ymm2
               	vmovapd	%xmm0, %xmm1
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vpermilpd	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0]
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vucomisd	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	vzeroupper
               	movl	$0x12, %eax
               	leave
               	retq
               	vmovaps	%ymm2, %ymm0
               	callq	<addr>
               	vzeroupper
               	vucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x13, %eax
               	leave
               	retq
               	vmovq	<rip>, %xmm0
               	movq	$-0x7d0, %rcx           # imm = 0xF830
               	vpinsrw	$0x2, %ecx, %xmm0, %xmm0
               	movq	$-0xbb8, %rcx           # imm = 0xF448
               	vpinsrw	$0x3, %ecx, %xmm0, %xmm0
               	movq	$-0xfa0, %rcx           # imm = 0xF060
               	vpinsrw	$0x4, %ecx, %xmm0, %xmm0
               	movq	$-0x1388, %rcx          # imm = 0xEC78
               	vpinsrw	$0x5, %ecx, %xmm0, %xmm0
               	movq	$-0x1770, %rcx          # imm = 0xE890
               	vpinsrw	$0x6, %ecx, %xmm0, %xmm0
               	movq	$-0x1b58, %rcx          # imm = 0xE4A8
               	vpinsrw	$0x7, %ecx, %xmm0, %xmm0
               	vmovq	<rip>, %xmm1
               	movq	$-0x2328, %rax          # imm = 0xDCD8
               	vpinsrw	$0x1, %eax, %xmm1, %xmm1
               	movq	$-0x2710, %rax          # imm = 0xD8F0
               	vpinsrw	$0x2, %eax, %xmm1, %xmm1
               	movq	$-0x2af8, %rax          # imm = 0xD508
               	vpinsrw	$0x3, %eax, %xmm1, %xmm1
               	movq	$-0x2ee0, %rax          # imm = 0xD120
               	vpinsrw	$0x4, %eax, %xmm1, %xmm1
               	movq	$-0x32c8, %rax          # imm = 0xCD38
               	vpinsrw	$0x5, %eax, %xmm1, %xmm1
               	movq	$-0x36b0, %rax          # imm = 0xC950
               	vpinsrw	$0x6, %eax, %xmm1, %xmm1
               	movq	$-0x3a98, %rax          # imm = 0xC568
               	vpinsrw	$0x7, %eax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	callq	<addr>
               	vzeroupper
               	cmpq	$-0x6590, %rax          # imm = 0x9A70
               	je	<addr>
               	movl	$0x14, %eax
               	leave
               	retq
               	leaq	(%rsp), %rdx
               	movabsq	$-0x3000000032, %rax    # imm = 0xFFFFFFCFFFFFFFCE
               	movq	%rax, (%rsp)
               	movabsq	$-0x280000002e, %rax    # imm = 0xFFFFFFD7FFFFFFD2
               	movq	%rax, 0x8(%rsp)
               	movabsq	$-0x1800000022, %rax    # imm = 0xFFFFFFE7FFFFFFDE
               	movq	%rax, 0x10(%rsp)
               	movq	$-0xe, 0x18(%rsp)
               	movabsq	$0x1f0000000e, %rax     # imm = 0x1F0000000E
               	movq	%rax, 0x20(%rsp)
               	movabsq	$0x4700000032, %rax     # imm = 0x4700000032
               	movq	%rax, 0x28(%rsp)
               	movabsq	$0x770000005e, %rax     # imm = 0x770000005E
               	movq	%rax, 0x30(%rsp)
               	movabsq	$0xaf00000092, %rax     # imm = 0xAF00000092
               	movq	%rax, 0x38(%rsp)
               	movq	%rdx, -0x28(%rbp)
               	subq	$0x40, %rsp
               	movq	%rdx, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	leaq	0xc0(%rsp), %rdi
               	movq	$-0x1f, %rsi
               	callq	<addr>
               	addq	$0x40, %rsp
               	movq	-0x28(%rbp), %rdx
               	leaq	0x80(%rsp), %rax
               	leaq	0x40(%rsp), %rsi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rsi)
               	vmovups	0x20(%rax), %ymm14
               	vmovups	%ymm14, 0x20(%rsi)
               	xorl	%eax, %eax
               	vzeroupper
               	movl	0x40(%rsp,%rax,4), %edi
               	cmpl	$0xd, %eax
               	jne	<addr>
               	movq	$-0x1f, %rcx
               	shll	%ecx
               	cmpl	%ecx, %edi
               	je	<addr>
               	nop
               	jmp	<addr>
               	movl	(%rsp,%rax,4), %ecx
               	shll	%ecx
               	cmpl	%ecx, %edi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	(%rsp), %r9
               	subq	$0x40, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	callq	<addr>
               	addq	$0x40, %rsp
               	cmpq	$0x124, %rax            # imm = 0x124
               	je	<addr>
               	movl	$0x16, %eax
               	leave
               	retq
               	leaq	0x80(%rsp), %r9
               	movq	$0x0, 0x80(%rsp)
               	movabsq	$-0x100000000, %rax     # imm = 0xFFFFFFFF00000000
               	movq	%rax, 0x88(%rsp)
               	movabsq	$-0x200000000, %rax     # imm = 0xFFFFFFFE00000000
               	movq	%rax, 0x90(%rsp)
               	movabsq	$-0x300000000, %rax     # imm = 0xFFFFFFFD00000000
               	movq	%rax, 0x98(%rsp)
               	movabsq	$-0x400000000, %rax     # imm = 0xFFFFFFFC00000000
               	movq	%rax, 0xa0(%rsp)
               	movabsq	$-0x500000000, %rax     # imm = 0xFFFFFFFB00000000
               	movq	%rax, 0xa8(%rsp)
               	movabsq	$-0x600000000, %rax     # imm = 0xFFFFFFFA00000000
               	movq	%rax, 0xb0(%rsp)
               	movabsq	$-0x700000000, %rax     # imm = 0xFFFFFFF900000000
               	movq	%rax, 0xb8(%rsp)
               	subq	$0x40, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x18(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	movq	0x20(%r10), %r11
               	movq	%r11, 0x20(%rsp)
               	movq	0x28(%r10), %r11
               	movq	%r11, 0x28(%rsp)
               	movq	0x30(%r10), %r11
               	movq	%r11, 0x30(%rsp)
               	movq	0x38(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	callq	<addr>
               	addq	$0x40, %rsp
               	movabsq	$-0x500000001, %r11     # imm = 0xFFFFFFFAFFFFFFFF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x17, %eax
               	leave
               	retq
               	vmovss	<rip>, %xmm0
               	vmovss	<rip>, %xmm1
               	vmovss	<rip>, %xmm2
               	leaq	-0x18(%rbp), %rdi
               	callq	<addr>
               	vmovss	-0x18(%rbp), %xmm0
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	vmovq	%rax, %xmm15
               	vucomiss	%xmm15, %xmm0
               	jp	<addr>
               	jne	<addr>
               	vmovss	-0x14(%rbp), %xmm1
               	vxorps	%xmm0, %xmm0, %xmm0
               	vucomiss	%xmm0, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovss	-0x10(%rbp), %xmm1
               	vucomiss	%xmm0, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovss	-0xc(%rbp), %xmm1
               	movl	$0x40000000, %ecx       # imm = 0x40000000
               	vmovq	%rcx, %xmm15
               	vucomiss	%xmm15, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovss	-0x8(%rbp), %xmm1
               	vucomiss	<rip>, %xmm1
               	jp	<addr>
               	jne	<addr>
               	vmovss	-0x4(%rbp), %xmm1
               	vucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x18, %eax
               	leave
               	retq
               	vmovd	%eax, %xmm0
               	vmovaps	%xmm0, %xmm1
               	vpinsrd	$0x1, %ecx, %xmm1, %xmm1
               	vmovss	<rip>, %xmm0
               	callq	<addr>
               	vmovaps	%xmm0, %xmm1
               	vmovss	<rip>, %xmm2
               	vucomiss	%xmm2, %xmm1
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	vpermilps	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0,0,0]
               	movl	$0x40000000, %eax       # imm = 0x40000000
               	vmovq	%rax, %xmm15
               	vucomiss	%xmm15, %xmm0
               	setne	%dl
               	movzbq	%dl, %rdx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rdx
               	orl	%edx, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x3f800000, %ecx       # imm = 0x3F800000
               	vmovd	%ecx, %xmm0
               	vmovaps	%xmm0, %xmm1
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovaps	%xmm2, %xmm0
               	callq	<addr>
               	vmovaps	%xmm0, %xmm1
               	vucomiss	<rip>, %xmm1
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	vmovss	<rip>, %xmm0
               	vucomiss	%xmm0, %xmm1
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	vmovdqu	<rip>, %xmm1
               	callq	<addr>
               	vmovaps	%xmm0, %xmm1
               	vmovss	<rip>, %xmm2
               	vucomiss	%xmm2, %xmm1
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	vucomiss	<rip>, %xmm1
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	vpermilps	$0x2, %xmm0, %xmm1 # xmm1 = xmm0[2,0,0,0]
               	vucomiss	<rip>, %xmm1
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vucomiss	<rip>, %xmm0
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	vmovdqu	<rip>, %xmm1
               	vmovaps	%xmm2, %xmm0
               	callq	<addr>
               	vmovaps	%xmm0, %xmm1
               	vucomiss	<rip>, %xmm1
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	vucomiss	<rip>, %xmm1
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	vpermilps	$0x2, %xmm0, %xmm1 # xmm1 = xmm0[2,0,0,0]
               	vucomiss	<rip>, %xmm1
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vucomiss	<rip>, %xmm0
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x19, %eax
               	leave
               	retq
               	vmovdqu	<rip>, %xmm1
               	vmovsd	<rip>, %xmm0
               	callq	<addr>
               	vmovapd	%xmm0, %xmm1
               	vmovsd	<rip>, %xmm2
               	vucomisd	%xmm2, %xmm1
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vucomisd	<rip>, %xmm0
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	vmovdqu	<rip>, %xmm1
               	vmovaps	%xmm2, %xmm0
               	callq	<addr>
               	vmovapd	%xmm0, %xmm1
               	vucomisd	<rip>, %xmm1
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vucomisd	<rip>, %xmm0
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	vmovdqu	<rip>, %xmm0
               	movl	$0x64, %edi
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x64, %rax
               	setne	%al
               	movzbq	%al, %rax
               	vpextrd	$0x1, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpq	$0x2, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rax
               	vpextrd	$0x2, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpq	$0x3, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rax
               	vpextrd	$0x3, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpq	$0x4, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1a, %eax
               	leave
               	retq
               	movl	$0x3f800000, 0x80(%rsp) # imm = 0x3F800000
               	movl	$0x40000000, 0x84(%rsp) # imm = 0x40000000
               	movl	$0x40400000, 0x88(%rsp) # imm = 0x40400000
               	movl	$0x40800000, 0x8c(%rsp) # imm = 0x40800000
               	movl	$0x40a00000, 0x90(%rsp) # imm = 0x40A00000
               	movl	$0x40c00000, 0x94(%rsp) # imm = 0x40C00000
               	movl	$0x40e00000, 0x98(%rsp) # imm = 0x40E00000
               	movl	$0x41000000, 0x9c(%rsp) # imm = 0x41000000
               	vmovss	<rip>, %xmm0
               	vmovups	0x80(%rsp), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x80(%rsp)
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	vzeroupper
               	leaq	0x80(%rsp), %rdx
               	vmovss	0x80(%rsp,%rax,4), %xmm0
               	movl	$0x64, %edx
               	leaq	0x1(%rax), %rsi
               	testl	%eax, %eax
               	cmovneq	%rsi, %rdx
               	vxorps	%xmm1, %xmm1, %xmm1
               	vcvtsi2ss	%rdx, %xmm1, %xmm1
               	vucomiss	%xmm1, %xmm0
               	setne	%dl
               	movzbq	%dl, %rdx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rdx
               	orl	%edx, %ecx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x3f800000, 0x80(%rsp) # imm = 0x3F800000
               	movl	$0x40000000, 0x84(%rsp) # imm = 0x40000000
               	movl	$0x40400000, 0x88(%rsp) # imm = 0x40400000
               	movl	$0x40800000, 0x8c(%rsp) # imm = 0x40800000
               	movl	$0x40a00000, 0x90(%rsp) # imm = 0x40A00000
               	movl	$0x40c00000, 0x94(%rsp) # imm = 0x40C00000
               	movl	$0x40e00000, 0x98(%rsp) # imm = 0x40E00000
               	movl	$0x41000000, 0x9c(%rsp) # imm = 0x41000000
               	vmovss	<rip>, %xmm0
               	vmovups	0x80(%rsp), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x80(%rsp)
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	vzeroupper
               	leaq	0x80(%rsp), %rdx
               	vmovss	0x80(%rsp,%rax,4), %xmm0
               	movl	$0x64, %edx
               	leaq	0x1(%rax), %rsi
               	cmpl	$0x4, %eax
               	cmovneq	%rsi, %rdx
               	vxorps	%xmm1, %xmm1, %xmm1
               	vcvtsi2ss	%rdx, %xmm1, %xmm1
               	vucomiss	%xmm1, %xmm0
               	setne	%dl
               	movzbq	%dl, %rdx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rdx
               	orl	%edx, %ecx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x3f800000, 0x80(%rsp) # imm = 0x3F800000
               	movl	$0x40000000, 0x84(%rsp) # imm = 0x40000000
               	movl	$0x40400000, 0x88(%rsp) # imm = 0x40400000
               	movl	$0x40800000, 0x8c(%rsp) # imm = 0x40800000
               	movl	$0x40a00000, 0x90(%rsp) # imm = 0x40A00000
               	movl	$0x40c00000, 0x94(%rsp) # imm = 0x40C00000
               	movl	$0x40e00000, 0x98(%rsp) # imm = 0x40E00000
               	movl	$0x41000000, 0x9c(%rsp) # imm = 0x41000000
               	vmovss	<rip>, %xmm0
               	vmovups	0x80(%rsp), %ymm1
               	callq	<addr>
               	vmovups	%ymm0, 0x80(%rsp)
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	vzeroupper
               	leaq	0x80(%rsp), %rdx
               	vmovss	0x80(%rsp,%rax,4), %xmm0
               	movl	$0x64, %edx
               	leaq	0x1(%rax), %rsi
               	cmpl	$0x5, %eax
               	cmovneq	%rsi, %rdx
               	vxorps	%xmm1, %xmm1, %xmm1
               	vcvtsi2ss	%rdx, %xmm1, %xmm1
               	vucomiss	%xmm1, %xmm0
               	setne	%dl
               	movzbq	%dl, %rdx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rdx
               	orl	%edx, %ecx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x1b, %eax
               	leave
               	retq
               	vmovq	<rip>, %xmm0
               	movabsq	$0x4000000000000000, %rcx # imm = 0x4000000000000000
               	vpinsrq	$0x1, %rcx, %xmm0, %xmm0
               	vmovq	<rip>, %xmm1
               	movabsq	$0x4010000000000000, %rax # imm = 0x4010000000000000
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm1
               	vmovsd	<rip>, %xmm0
               	callq	<addr>
               	vmovapd	%xmm0, %xmm1
               	vmovsd	<rip>, %xmm2
               	vucomisd	%xmm2, %xmm1
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	vpermilpd	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0]
               	movabsq	$0x4000000000000000, %rcx # imm = 0x4000000000000000
               	vmovq	%rcx, %xmm15
               	vucomisd	%xmm15, %xmm1
               	setne	%dl
               	movzbq	%dl, %rdx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rdx
               	orl	%edx, %eax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vucomisd	<rip>, %xmm1
               	setne	%dl
               	movzbq	%dl, %rdx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rdx
               	orl	%edx, %eax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	movabsq	$0x4010000000000000, %rdx # imm = 0x4010000000000000
               	vmovq	%rdx, %xmm15
               	vucomisd	%xmm15, %xmm0
               	setne	%sil
               	movzbq	%sil, %rsi
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rsi
               	orl	%esi, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	vmovq	<rip>, %xmm0
               	vpinsrq	$0x1, %rcx, %xmm0, %xmm0
               	vmovq	<rip>, %xmm1
               	vpinsrq	$0x1, %rdx, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm1
               	vmovaps	%xmm2, %xmm0
               	callq	<addr>
               	vmovapd	%xmm0, %xmm1
               	vucomisd	<rip>, %xmm1
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	vpermilpd	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0]
               	vucomisd	<rip>, %xmm1
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vucomisd	<rip>, %xmm1
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vucomisd	<rip>, %xmm0
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movabsq	$0x200000001, %rax      # imm = 0x200000001
               	movq	%rax, 0x80(%rsp)
               	movabsq	$0x400000003, %rax      # imm = 0x400000003
               	movq	%rax, 0x88(%rsp)
               	movabsq	$0x600000005, %rax      # imm = 0x600000005
               	movq	%rax, 0x90(%rsp)
               	movabsq	$0x800000007, %rax      # imm = 0x800000007
               	movq	%rax, 0x98(%rsp)
               	vmovups	0x80(%rsp), %ymm0
               	movl	$0x64, %edi
               	callq	<addr>
               	vmovups	%ymm0, 0x80(%rsp)
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	vzeroupper
               	movl	0x80(%rsp,%rax,4), %edx
               	movl	$0x64, %esi
               	leaq	0x1(%rax), %rdi
               	testl	%eax, %eax
               	cmovneq	%rdi, %rsi
               	cmpl	%esi, %edx
               	setne	%dl
               	movzbq	%dl, %rdx
               	orl	%edx, %ecx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movabsq	$0x200000001, %rax      # imm = 0x200000001
               	movq	%rax, 0x80(%rsp)
               	movabsq	$0x400000003, %rax      # imm = 0x400000003
               	movq	%rax, 0x88(%rsp)
               	movabsq	$0x600000005, %rax      # imm = 0x600000005
               	movq	%rax, 0x90(%rsp)
               	movabsq	$0x800000007, %rax      # imm = 0x800000007
               	movq	%rax, 0x98(%rsp)
               	vmovups	0x80(%rsp), %ymm0
               	movl	$0x64, %edi
               	callq	<addr>
               	vmovups	%ymm0, 0x80(%rsp)
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	vzeroupper
               	movl	0x80(%rsp,%rax,4), %edx
               	movl	$0x64, %esi
               	leaq	0x1(%rax), %rdi
               	cmpl	$0x4, %eax
               	cmovneq	%rdi, %rsi
               	cmpl	%esi, %edx
               	setne	%dl
               	movzbq	%dl, %rdx
               	orq	%rdx, %rcx
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x1c, %eax
               	leave
               	retq
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm0
               	vmovss	<rip>, %xmm1
               	vmovss	<rip>, %xmm2
               	callq	<addr>
               	vzeroupper
               	vucomiss	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1e, %eax
               	leave
               	retq
               	vmovdqu	<rip>, %xmm0
               	vmovdqu	<rip>, %xmm1
               	leaq	0x80(%rsp), %rdi
               	callq	<addr>
               	cmpq	$0x8, %rax
               	jne	<addr>
               	cmpq	$0x6, 0x80(%rsp)
               	jne	<addr>
               	cmpq	$0x5, 0x88(%rsp)
               	je	<addr>
               	movl	$0x1d, %eax
               	leave
               	retq
               	xorl	%eax, %eax
               	leave
               	retq
               	movl	$0x15, %eax
               	leave
               	retq
               	movl	$0x10, %eax
               	leave
               	retq
               	movl	$0x4, %eax
               	leave
               	retq
               	movl	$0x1, %eax
               	leave
               	retq
