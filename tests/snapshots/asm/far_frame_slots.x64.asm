
far_frame_slots.x64:	file format elf64-x86-64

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

<fill>:
               	xorl	%eax, %eax
               	cmpq	$0x40, %rsi
               	jb	<addr>
               	movq	%rsi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x1, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x2, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x3, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x4, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x5, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x6, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x7, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x8, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0x9, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xa, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xb, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xc, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xd, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xe, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %r8d
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrb	$0xf, %r8d, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x0, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x11, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x1, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x12, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x2, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x13, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x3, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x14, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x4, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x15, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x5, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x16, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x6, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x17, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x7, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x18, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x8, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x19, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0x9, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1a, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xa, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1b, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xb, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1c, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xc, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1d, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xd, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1e, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xe, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x1f, %r8d
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrb	$0xf, %r8d, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x20, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastb	%xmm1, %ymm1
               	vmovd	%edx, %xmm2
               	vpbroadcastb	%xmm2, %ymm2
               	vpcmpeqd	%ymm3, %ymm3, %ymm3
               	vpaddb	%ymm0, %ymm2, %ymm4
               	vpand	%ymm3, %ymm4, %ymm4
               	leaq	(%rdi,%rcx), %r8
               	vmovups	%ymm4, (%r8)
               	vpaddb	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vzeroupper
               	nop
               	cmpq	%rsi, %rax
               	jae	<addr>
               	leal	(%rdx,%rax), %ecx
               	andl	$0xff, %ecx
               	movb	%cl, (%rdi,%rax)
               	incq	%rax
               	cmpq	%rsi, %rax
               	jb	<addr>
               	retq

<bump>:
               	addq	$0xb, (%rdi)
               	retq

<make>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	addq	%rsi, %rdx
               	addq	%r8, %rcx
               	movq	%r9, %rsi
               	addq	0x20(%rsp), %rsi
               	movq	0x28(%rsp), %rax
               	movq	%rax, %rdi
               	addq	0x30(%rsp), %rdi
               	movq	0x38(%rsp), %rax
               	movq	%rax, %r8
               	addq	0x40(%rsp), %r8
               	movq	(%rsp), %rax
               	movq	%rdx, (%rax)
               	movq	%rcx, 0x8(%rax)
               	movq	%rsi, 0x10(%rax)
               	movq	%rdi, 0x18(%rax)
               	movq	%r8, 0x20(%rax)
               	addq	$0x18, %rsp
               	retq

<pair>:
               	movq	%rdi, %rax
               	leaq	(%rax,%rax,2), %rdx
               	retq

<fixed>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x88, %rsp
               	pushq	%rbx
               	movslq	%edi, %rbx
               	leal	-0x64(%rbx), %eax
               	movsbq	%al, %rax
               	movb	%al, -0x30(%rbp)
               	imull	$0xfffffed4, %ebx, %eax # imm = 0xFFFFFED4
               	movswq	%ax, %rax
               	movw	%ax, -0x28(%rbp)
               	imull	$0x186a0, %ebx, %eax    # imm = 0x186A0
               	movl	%eax, -0x20(%rbp)
               	movabsq	$0x100000001, %rax      # imm = 0x100000001
               	imulq	%rbx, %rax
               	movq	%rax, -0x18(%rbp)
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rbx, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	movss	%xmm0, -0x10(%rbp)
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rbx, %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, -0x8(%rbp)
               	movq	%rbx, %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0x1070(%rbp)
               	movsd	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	-0x1060(%rbp)
               	leaq	-0x1060(%rbp), %r9
               	leaq	-0x1070(%rbp), %rax
               	subq	$0x20, %rsp
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x1050(%rbp)
               	movq	-0x1050(%rbp), %rax
               	movq	%rax, -0x1080(%rbp)
               	movq	-0x1048(%rbp), %rax
               	movq	%rax, -0x1078(%rbp)
               	movq	%rbx, -0x1038(%rbp)
               	movq	%rbx, %rdx
               	leaq	-0x1030(%rbp), %rdi
               	movl	$0x1000, %esi           # imm = 0x1000
               	callq	<addr>
               	leaq	-0x1038(%rbp), %rdi
               	callq	<addr>
               	movsbq	-0x30(%rbp), %rax
               	incl	%eax
               	movb	%al, -0x30(%rbp)
               	movswq	-0x28(%rbp), %rax
               	subl	$0x2, %eax
               	movw	%ax, -0x28(%rbp)
               	movl	-0x20(%rbp), %eax
               	xorl	$0x55, %eax
               	movl	%eax, -0x20(%rbp)
               	movq	-0x18(%rbp), %rax
               	movq	-0x8f0(%rbp), %rcx
               	addq	-0x8e8(%rbp), %rcx
               	addq	-0x8e0(%rbp), %rcx
               	addq	-0x8d8(%rbp), %rcx
               	addq	-0x8d0(%rbp), %rcx
               	addq	-0x8c8(%rbp), %rcx
               	addq	-0x8c0(%rbp), %rcx
               	addq	-0x8b8(%rbp), %rcx
               	addq	%rcx, %rax
               	movq	%rax, -0x18(%rbp)
               	movss	-0x10(%rbp), %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	movss	%xmm0, -0x10(%rbp)
               	movsd	-0x8(%rbp), %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, -0x8(%rbp)
               	movsd	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	-0x1060(%rbp)
               	leaq	-0x1060(%rbp), %r9
               	leaq	-0x1080(%rbp), %rax
               	subq	$0x20, %rsp
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fsub	%st(1), %st
               	fstp	%st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x1050(%rbp)
               	movq	-0x1050(%rbp), %rax
               	movq	%rax, -0x1080(%rbp)
               	movq	-0x1048(%rbp), %rax
               	movq	%rax, -0x1078(%rbp)
               	movsbq	-0x30(%rbp), %rax
               	leal	-0x63(%rbx), %ecx
               	movsbq	%cl, %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	leave
               	retq
               	movswq	-0x28(%rbp), %rax
               	imull	$0xfffffed4, %ebx, %ecx # imm = 0xFFFFFED4
               	subl	$0x2, %ecx
               	movswq	%cx, %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	leave
               	retq
               	movl	-0x20(%rbp), %ecx
               	imull	$0x186a0, %ebx, %eax    # imm = 0x186A0
               	xorl	$0x55, %eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	leave
               	retq
               	xorl	%edx, %edx
               	movq	%rdx, %rdi
               	movq	%rdx, %rsi
               	shlq	$0x3, %rsi
               	movzbq	-0x8e9(%rbp,%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x8ea(%rbp,%rsi), %r8
               	orq	%r8, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x8eb(%rbp,%rsi), %r8
               	orq	%r8, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x8ec(%rbp,%rsi), %r8
               	orq	%r8, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x8ed(%rbp,%rsi), %r8
               	orq	%r8, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x8ee(%rbp,%rsi), %r8
               	orq	%r8, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x8ef(%rbp,%rsi), %rsi
               	orq	%rsi, %rax
               	shlq	$0x8, %rax
               	movq	%rdx, %rsi
               	shlq	$0x3, %rsi
               	movzbq	-0x8f0(%rbp,%rsi), %rsi
               	orq	%rsi, %rax
               	addq	%rax, %rdi
               	incq	%rdx
               	cmpl	$0x8, %edx
               	jl	<addr>
               	movq	-0x18(%rbp), %rax
               	movabsq	$0x100000001, %rcx      # imm = 0x100000001
               	imulq	%rbx, %rcx
               	addq	%rdi, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	leave
               	retq
               	movss	-0x10(%rbp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rbx, %xmm1
               	movss	<rip>, %xmm2
               	movss	<rip>, %xmm3
               	vfmadd213ss	%xmm3, %xmm2, %xmm1 # xmm1 = (xmm2 * xmm1) + xmm3
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	leave
               	retq
               	movsd	-0x8(%rbp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rbx, %xmm1
               	vmulsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	leave
               	retq
               	movq	-0x1038(%rbp), %rax
               	leal	0xb(%rbx), %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	leave
               	retq
               	movq	%rbx, %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0x1060(%rbp)
               	movsd	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	-0x1050(%rbp)
               	leaq	-0x1050(%rbp), %r9
               	leaq	-0x1060(%rbp), %rax
               	subq	$0x20, %rsp
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	fmulp	%st, %st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x1070(%rbp)
               	movsd	<rip>, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	-0x1060(%rbp)
               	leaq	-0x1060(%rbp), %r9
               	leaq	-0x1070(%rbp), %rax
               	subq	$0x20, %rsp
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fsub	%st(1), %st
               	fstp	%st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x1050(%rbp)
               	leaq	-0x1050(%rbp), %r9
               	leaq	-0x1080(%rbp), %rax
               	subq	$0x20, %rsp
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	addq	$0x20, %rsp
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%rbx
               	leave
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	leave
               	retq

<moving>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x30, %rsp
               	pushq	%r14
               	pushq	%rbx
               	movslq	%edi, %rbx
               	leal	(%rbx,%rbx,2), %eax
               	movl	%eax, -0x20(%rbp)
               	movq	%rbx, %rax
               	shlq	$0x28, %rax
               	movq	%rax, -0x18(%rbp)
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rbx, %xmm0
               	vdivsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, -0x10(%rbp)
               	movl	%ebx, %eax
               	shll	%eax
               	movslq	%eax, %rax
               	movq	%rax, -0x1028(%rbp)
               	movq	%rbx, %rax
               	shlq	$0x4, %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r14
               	subq	%r11, %r14
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r14, %rsp
               	movq	%rbx, %rsi
               	shlq	$0x4, %rsi
               	movq	%r14, %rdi
               	movq	%rbx, %rdx
               	callq	<addr>
               	leal	0x1(%rbx), %edx
               	leaq	-0x1020(%rbp), %rdi
               	movl	$0x1000, %esi           # imm = 0x1000
               	callq	<addr>
               	leaq	-0x1028(%rbp), %rdi
               	callq	<addr>
               	movl	-0x20(%rbp), %eax
               	movzbq	0x3(%r14), %rcx
               	addl	%ecx, %eax
               	movl	%eax, -0x20(%rbp)
               	movq	-0x18(%rbp), %rax
               	movq	-0x28(%rbp), %rcx
               	subq	%rcx, %rax
               	movq	%rax, -0x18(%rbp)
               	movsd	-0x10(%rbp), %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, -0x10(%rbp)
               	movl	-0x20(%rbp), %edx
               	leal	(%rbx,%rbx,2), %esi
               	leal	0x3(%rbx), %eax
               	andl	$0xff, %eax
               	addl	%esi, %eax
               	cmpl	%eax, %edx
               	je	<addr>
               	movl	$0xb, %eax
               	leaq	-0x1040(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	movq	-0x18(%rbp), %rdx
               	movq	%rbx, %rax
               	shlq	$0x28, %rax
               	subq	%rcx, %rax
               	cmpq	%rax, %rdx
               	je	<addr>
               	movl	$0xc, %eax
               	leaq	-0x1040(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	movsd	-0x10(%rbp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rbx, %xmm1
               	vdivsd	<rip>, %xmm1, %xmm1
               	vaddsd	<rip>, %xmm1, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0xd, %eax
               	leaq	-0x1040(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	movq	-0x1028(%rbp), %rax
               	shll	%ebx
               	leal	0xb(%rbx), %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	leaq	-0x1040(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq
               	xorl	%eax, %eax
               	leaq	-0x1040(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	leave
               	retq

<wide>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	movl	$0x19, %r11d
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	subq	$0xd88, %rsp            # imm = 0xD88
               	pushq	%rbx
               	movslq	%edi, %rbx
               	movq	%rbx, -0x18(%rbp)
               	movl	%ebx, %eax
               	negl	%eax
               	movl	%eax, -0x10(%rbp)
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rbx, %xmm0
               	movss	%xmm0, -0x8(%rbp)
               	movq	%rbx, %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0x10130(%rbp)
               	leaq	-0x10130(%rbp), %r9
               	leaq	-0x10120(%rbp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, -0x10120(%rbp)
               	movq	$0x4002, -0x10118(%rbp) # imm = 0x4002
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fdiv	%st(1), %st
               	fstp	%st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x19d70(%rbp)
               	movq	-0x19d70(%rbp), %rax
               	movq	%rax, -0x19d80(%rbp)
               	movq	-0x19d68(%rbp), %rax
               	movq	%rax, -0x19d78(%rbp)
               	movq	%rbx, %rdx
               	leaq	-0x8100(%rbp), %rdi
               	movl	$0x80e8, %esi           # imm = 0x80E8
               	callq	<addr>
               	leal	0x1(%rbx), %edx
               	leaq	-0x19d70(%rbp), %rdi
               	movl	$0x9c40, %esi           # imm = 0x9C40
               	callq	<addr>
               	leal	0x2(%rbx), %edx
               	leaq	-0x10100(%rbp), %rdi
               	movl	$0x8000, %esi           # imm = 0x8000
               	callq	<addr>
               	movq	-0x18(%rbp), %rax
               	movzbq	-0x19(%rbp), %rcx
               	imulq	%rcx, %rax
               	movq	%rax, -0x18(%rbp)
               	movl	-0x10(%rbp), %eax
               	movzbq	-0x16d37(%rbp), %rcx
               	subl	%ecx, %eax
               	movl	%eax, -0x10(%rbp)
               	movss	-0x8(%rbp), %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	movss	%xmm0, -0x8(%rbp)
               	leaq	-0x19d80(%rbp), %r9
               	leaq	-0x10130(%rbp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, -0x10130(%rbp)
               	movq	$0x3fff, -0x10128(%rbp) # imm = 0x3FFF
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x10120(%rbp)
               	movq	-0x10120(%rbp), %rax
               	movq	%rax, -0x19d80(%rbp)
               	movq	-0x10118(%rbp), %rax
               	movq	%rax, -0x19d78(%rbp)
               	movq	-0x18(%rbp), %rcx
               	leal	0x80e7(%rbx), %eax
               	andq	$0xff, %rax
               	imulq	%rbx, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x15, %eax
               	popq	%rbx
               	leave
               	retq
               	movl	-0x10(%rbp), %edx
               	movl	%ebx, %ecx
               	negl	%ecx
               	leal	0x1(%rbx), %eax
               	addl	$0x3039, %eax           # imm = 0x3039
               	andl	$0xff, %eax
               	subl	%eax, %ecx
               	cmpl	%ecx, %edx
               	je	<addr>
               	movl	$0x16, %eax
               	popq	%rbx
               	leave
               	retq
               	movss	-0x8(%rbp), %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rbx, %xmm1
               	vmulss	<rip>, %xmm1, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x17, %eax
               	popq	%rbx
               	leave
               	retq
               	movq	%rbx, %rdi
               	pushq	%rdi
               	fildll	(%rsp)
               	popq	%rdi
               	fstpt	-0x10130(%rbp)
               	leaq	-0x10130(%rbp), %r9
               	leaq	-0x10120(%rbp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, -0x10120(%rbp)
               	movq	$0x4002, -0x10118(%rbp) # imm = 0x4002
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fdiv	%st(1), %st
               	fstp	%st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x10110(%rbp)
               	leaq	-0x10110(%rbp), %r9
               	leaq	-0x10130(%rbp), %rax
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rcx, -0x10130(%rbp)
               	movq	$0x3fff, -0x10128(%rbp) # imm = 0x3FFF
               	subq	$0x20, %rsp
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	(%rsp)
               	fldt	0x10(%rsp)
               	faddp	%st, %st(1)
               	addq	$0x20, %rsp
               	fstpt	-0x10120(%rbp)
               	leaq	-0x10120(%rbp), %r9
               	leaq	-0x19d80(%rbp), %rax
               	subq	$0x20, %rsp
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	addq	$0x20, %rsp
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x18, %eax
               	popq	%rbx
               	leave
               	retq
               	leaq	-0x10100(%rbp), %rcx
               	leaq	0x6458(%rcx), %rax
               	movzbq	(%rax), %rdx
               	leal	0x2(%rbx), %esi
               	subl	%ecx, %eax
               	addl	%esi, %eax
               	andl	$0xff, %eax
               	cmpl	%eax, %edx
               	je	<addr>
               	movl	$0x19, %eax
               	popq	%rbx
               	leave
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	leave
               	retq

<results>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x58, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movslq	%edi, %rbx
               	movq	%rbx, %rdx
               	leaq	-0x1000(%rbp), %rdi
               	movl	$0x1000, %esi           # imm = 0x1000
               	callq	<addr>
               	leaq	0x1(%rbx), %rdx
               	leaq	0x2(%rbx), %rcx
               	leaq	0x3(%rbx), %r8
               	leaq	0x4(%rbx), %r9
               	leaq	0x5(%rbx), %rax
               	leaq	0x6(%rbx), %rsi
               	leaq	0x7(%rbx), %rdi
               	leaq	0x8(%rbx), %r14
               	leaq	0x9(%rbx), %r15
               	subq	$0x30, %rsp
               	movq	%rax, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	%rdi, 0x10(%rsp)
               	movq	%r14, 0x18(%rsp)
               	movq	%r15, 0x20(%rsp)
               	movq	%rbx, %rsi
               	leaq	-0x1028(%rbp), %rdi
               	callq	<addr>
               	addq	$0x30, %rsp
               	movq	-0x1028(%rbp), %r14
               	movq	-0x1020(%rbp), %r15
               	movq	-0x1018(%rbp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	-0x1010(%rbp), %r10
               	movq	%r10, 0x30(%rsp)
               	movq	-0x1008(%rbp), %r10
               	movq	%r10, 0x28(%rsp)
               	movq	%rbx, %rdi
               	addq	-0x1000(%rbp), %rdi
               	callq	<addr>
               	movq	%rbx, %rcx
               	shlq	%rcx
               	leaq	0x1(%rcx), %rsi
               	cmpq	%rsi, %r14
               	jne	<addr>
               	leaq	0x5(%rcx), %rsi
               	cmpq	%rsi, %r15
               	jne	<addr>
               	leaq	0x9(%rcx), %rsi
               	movq	%rsi, %r10
               	movq	0x38(%rsp), %rsi
               	cmpq	%r10, %rsi
               	jne	<addr>
               	addq	$0xd, %rcx
               	movq	%rcx, %r10
               	movq	0x30(%rsp), %rcx
               	cmpq	%r10, %rcx
               	jne	<addr>
               	movq	%rbx, %rcx
               	shlq	%rcx
               	addq	$0x11, %rcx
               	movq	%rcx, %r10
               	movq	0x28(%rsp), %rcx
               	cmpq	%r10, %rcx
               	je	<addr>
               	movl	$0x1f, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movq	-0x1000(%rbp), %rcx
               	leaq	(%rbx,%rcx), %rsi
               	cmpq	%rsi, %rax
               	jne	<addr>
               	leaq	(%rbx,%rcx), %rax
               	leaq	(%rax,%rax,2), %rax
               	cmpq	%rax, %rdx
               	je	<addr>
               	movl	$0x20, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rbx
               	movl	<rip>, %ebx # <addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%rbx
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%rbx
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	popq	%rbx
               	retq
               	movq	%rbx, %rdi
               	popq	%rbx
               	jmp	<addr>
