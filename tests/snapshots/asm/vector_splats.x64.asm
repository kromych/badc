
vector_splats.x64:	file format elf64-x86-64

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

<s8c>:
               	vmovd	%edi, %xmm0
               	vpbroadcastb	%xmm0, %xmm0
               	vmovq	%xmm0, %xmm0            # xmm0 = xmm0[0],zero
               	retq

<s4s>:
               	vmovd	%edi, %xmm0
               	vpbroadcastw	%xmm0, %xmm0
               	vmovq	%xmm0, %xmm0            # xmm0 = xmm0[0],zero
               	retq

<s2i>:
               	vmovd	%edi, %xmm0
               	vpbroadcastd	%xmm0, %xmm0
               	vmovq	%xmm0, %xmm0            # xmm0 = xmm0[0],zero
               	retq

<s2f>:
               	vbroadcastss	%xmm0, %xmm0
               	vmovq	%xmm0, %xmm0            # xmm0 = xmm0[0],zero
               	retq

<s16c>:
               	vmovd	%edi, %xmm0
               	vpbroadcastb	%xmm0, %xmm0
               	retq

<s8us>:
               	vmovd	%edi, %xmm0
               	vpbroadcastw	%xmm0, %xmm0
               	retq

<s4i>:
               	vmovd	%edi, %xmm0
               	vpbroadcastd	%xmm0, %xmm0
               	retq

<s2l>:
               	vmovq	%rdi, %xmm0
               	vpbroadcastq	%xmm0, %xmm0
               	retq

<s4f>:
               	vbroadcastss	%xmm0, %xmm0
               	retq

<s2d>:
               	vmovddup	%xmm0, %xmm0            # xmm0 = xmm0[0,0]
               	retq

<s32uc>:
               	vmovd	%edi, %xmm0
               	vpbroadcastb	%xmm0, %ymm0
               	retq

<s8i>:
               	vmovd	%edi, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	retq

<s8f>:
               	vbroadcastss	%xmm0, %ymm0
               	retq

<s4d>:
               	vbroadcastsd	%xmm0, %ymm0
               	retq

<s16i>:
               	movq	%rdi, %rax
               	vmovd	%esi, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	vmovups	%ymm0, (%rax)
               	vmovups	%ymm0, 0x20(%rax)
               	vzeroupper
               	retq

<s8l>:
               	movq	%rdi, %rax
               	vmovq	%rsi, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	vmovups	%ymm0, (%rax)
               	vmovups	%ymm0, 0x20(%rax)
               	vzeroupper
               	retq

<k_byte>:
               	vpbroadcastd	<rip>, %xmm0
               	retq

<k_half>:
               	vpbroadcastd	<rip>, %xmm0
               	retq

<k_word>:
               	vpbroadcastd	<rip>, %xmm0
               	retq

<k_inv>:
               	vpbroadcastd	<rip>, %xmm0
               	retq

<k_bytes>:
               	vpbroadcastq	<rip>, %xmm0
               	retq

<k_other>:
               	vpbroadcastd	<rip>, %xmm0
               	retq

<k_zero>:
               	vpxor	%xmm0, %xmm0, %xmm0
               	retq

<k_ones>:
               	vpcmpeqd	%xmm0, %xmm0, %xmm0
               	retq

<k_d8>:
               	vmovq	<rip>, %xmm0
               	retq

<k_y32>:
               	vpbroadcastd	<rip>, %ymm0
               	retq

<k_y32_ones>:
               	vpcmpeqd	%ymm0, %ymm0, %ymm0
               	retq

<k_lanes>:
               	vmovq	<rip>, %xmm0
               	retq

<k_lane_read>:
               	movl	$0x155df3, %eax         # imm = 0x155DF3
               	retq

<add_k>:
               	vmovd	%edi, %xmm1
               	vpbroadcastd	%xmm1, %xmm1
               	vpaddd	%xmm1, %xmm0, %xmm0
               	retq

<lane_of>:
               	subq	$0x18, %rsp
               	vmovd	%edi, %xmm0
               	vpbroadcastd	%xmm0, %xmm0
               	movups	%xmm0, (%rsp)
               	andq	$0x3, %rsi
               	movl	%edi, %eax
               	addl	(%rsp,%rsi,4), %eax
               	addq	$0x18, %rsp
               	retq

<dlane_of>:
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xa8, %rsp
               	pushq	%rbx
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movl	$0x12345681, -0x20(%rbp) # imm = 0x12345681
               	movabsq	$0x7fedcba987654321, %rax # imm = 0x7FEDCBA987654321
               	movq	%rax, -0x18(%rbp)
               	movl	$0xc0300000, -0x10(%rbp) # imm = 0xC0300000
               	vmovsd	<rip>, %xmm0
               	movsd	%xmm0, -0x8(%rbp)
               	movslq	-0x20(%rbp), %rbx
               	movq	-0x18(%rbp), %r10
               	movq	%r10, -0x48(%rbp)
               	movq	%rbx, %rdi
               	callq	<addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	movsbq	%bl, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x1, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrb	$0x1, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	vpextrw	$0x0, %xmm0, %ecx
               	movswq	%cx, %rcx
               	movswq	%bx, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x2, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrw	$0x1, %xmm0, %ecx
               	movswq	%cx, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrw	$0x2, %xmm0, %ecx
               	movswq	%cx, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrw	$0x3, %xmm0, %ecx
               	movswq	%cx, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	movq	-0x48(%rbp), %rdi
               	callq	<addr>
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	movq	-0x48(%rbp), %rax
               	movslq	%eax, %rax
               	movsd	%xmm0, -0x50(%rbp)
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x3, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movsd	-0x50(%rbp), %xmm14
               	vpextrd	$0x1, %xmm14, %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	movss	-0x10(%rbp), %xmm0
               	callq	<addr>
               	leaq	-0x28(%rbp), %rcx
               	movsd	%xmm0, -0x28(%rbp)
               	xorl	%eax, %eax
               	vmovss	-0x28(%rbp,%rax,4), %xmm0
               	movss	-0x10(%rbp), %xmm1
               	nopw	%cs:(%rax,%rax)
               	nop
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x2, %eax
               	jb	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	movsbq	%bl, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x5, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrb	$0x1, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x8, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0x9, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0xa, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0xb, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0xc, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0xd, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0xe, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %ecx
               	movsbq	%cl, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	vpextrw	$0x0, %xmm0, %ecx
               	movq	%rbx, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x6, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrw	$0x1, %xmm0, %ecx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrw	$0x2, %xmm0, %ecx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrw	$0x3, %xmm0, %ecx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrw	$0x4, %xmm0, %ecx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrw	$0x5, %xmm0, %ecx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrw	$0x6, %xmm0, %ecx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrw	$0x7, %xmm0, %ecx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	movq	-0x48(%rbp), %rdi
               	callq	<addr>
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	movq	-0x48(%rbp), %rax
               	movslq	%eax, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x7, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	movq	-0x48(%rbp), %rdi
               	callq	<addr>
               	vmovq	%xmm0, %rax
               	cmpq	-0x48(%rbp), %rax
               	je	<addr>
               	movl	$0x8, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrq	$0x1, %xmm0, %rax
               	cmpq	-0x48(%rbp), %rax
               	jne	<addr>
               	movss	-0x10(%rbp), %xmm0
               	callq	<addr>
               	leaq	-0x30(%rbp), %rcx
               	movups	%xmm0, -0x30(%rbp)
               	xorl	%eax, %eax
               	vmovss	-0x30(%rbp,%rax,4), %xmm0
               	movss	-0x10(%rbp), %xmm1
               	nopw	%cs:(%rax,%rax)
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x4, %eax
               	jb	<addr>
               	movsd	-0x8(%rbp), %xmm0
               	callq	<addr>
               	movups	%xmm0, -0x30(%rbp)
               	xorl	%eax, %eax
               	vmovq	-0x30(%rbp,%rax,8), %xmm0
               	movsd	-0x8(%rbp), %xmm1
               	nopw	%cs:(%rax,%rax)
               	nopl	(%rax)
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x2, %eax
               	jb	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	vmovups	%ymm0, -0x40(%rbp)
               	xorl	%eax, %eax
               	movl	%ebx, %edx
               	andl	$0xff, %edx
               	vzeroupper
               	movzbq	-0x40(%rbp,%rax), %rsi
               	cmpl	%edx, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jb	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	%rbx, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0xc, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	%rbx, %rax
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	%rbx, %rax
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	%rbx, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	%rbx, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	%rbx, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x2, %xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	%rbx, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	%rbx, %rax
               	jne	<addr>
               	movss	-0x10(%rbp), %xmm0
               	callq	<addr>
               	leaq	%cs:-0x40(%rbp), %rcx
               	vmovups	%ymm0, -0x40(%rbp)
               	xorl	%eax, %eax
               	vzeroupper
               	vmovss	-0x40(%rbp,%rax,4), %xmm0
               	movss	-0x10(%rbp), %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jb	<addr>
               	movsd	-0x8(%rbp), %xmm0
               	callq	<addr>
               	vmovups	%ymm0, -0x40(%rbp)
               	xorl	%eax, %eax
               	vzeroupper
               	vmovq	-0x40(%rbp,%rax,8), %xmm0
               	movsd	-0x8(%rbp), %xmm1
               	nopw	%cs:(%rax,%rax)
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x4, %eax
               	jb	<addr>
               	movq	%rbx, %rsi
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	movl	(%rsp), %eax
               	movl	0x4(%rsp), %ecx
               	movl	0x8(%rsp), %edx
               	movl	0xc(%rsp), %esi
               	movl	0x10(%rsp), %edi
               	movl	0x14(%rsp), %r8d
               	movl	0x18(%rsp), %r9d
               	movl	0x1c(%rsp), %r10d
               	movl	0x20(%rsp), %r11d
               	movq	%r10, -0x90(%rbp)
               	movl	0x24(%rsp), %r10d
               	movq	%r10, -0x58(%rbp)
               	movl	0x28(%rsp), %r10d
               	movq	%r10, -0x60(%rbp)
               	movl	0x2c(%rsp), %r10d
               	movq	%r10, -0x68(%rbp)
               	movl	0x30(%rsp), %r10d
               	movq	%r10, -0x70(%rbp)
               	movl	0x34(%rsp), %r10d
               	movq	%r10, -0x78(%rbp)
               	movl	0x38(%rsp), %r10d
               	movq	%r10, -0x80(%rbp)
               	movl	0x3c(%rsp), %r10d
               	movq	%r10, -0x88(%rbp)
               	cmpl	%ebx, %eax
               	movq	-0x90(%rbp), %r10
               	je	<addr>
               	movl	$0xf, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	cmpl	%ebx, %ecx
               	jne	<addr>
               	cmpl	%ebx, %edx
               	jne	<addr>
               	cmpl	%ebx, %esi
               	jne	<addr>
               	cmpl	%ebx, %edi
               	jne	<addr>
               	cmpl	%ebx, %r8d
               	jne	<addr>
               	cmpl	%ebx, %r9d
               	jne	<addr>
               	cmpl	%ebx, %r10d
               	jne	<addr>
               	cmpl	%ebx, %r11d
               	jne	<addr>
               	movq	-0x58(%rbp), %rax
               	cmpl	%ebx, %eax
               	jne	<addr>
               	movq	-0x60(%rbp), %rax
               	cmpl	%ebx, %eax
               	jne	<addr>
               	movq	-0x68(%rbp), %rax
               	cmpl	%ebx, %eax
               	jne	<addr>
               	movq	-0x70(%rbp), %rax
               	cmpl	%ebx, %eax
               	jne	<addr>
               	movq	-0x78(%rbp), %rax
               	cmpl	%ebx, %eax
               	jne	<addr>
               	movq	-0x80(%rbp), %rax
               	cmpl	%ebx, %eax
               	jne	<addr>
               	movq	-0x88(%rbp), %rax
               	cmpl	%ebx, %eax
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	movq	-0x48(%rbp), %rsi
               	callq	<addr>
               	movq	(%rsp), %rax
               	movq	0x8(%rsp), %rcx
               	movq	0x10(%rsp), %rdx
               	movq	0x18(%rsp), %rsi
               	movq	0x20(%rsp), %rdi
               	movq	0x28(%rsp), %r8
               	movq	0x30(%rsp), %r9
               	movq	0x38(%rsp), %r10
               	cmpq	-0x48(%rbp), %rax
               	je	<addr>
               	movl	$0x10, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movq	-0x48(%rbp), %rax
               	cmpq	%rax, %rcx
               	jne	<addr>
               	cmpq	%rax, %rdx
               	jne	<addr>
               	cmpq	%rax, %rsi
               	jne	<addr>
               	cmpq	%rax, %rdi
               	jne	<addr>
               	cmpq	%rax, %r8
               	jne	<addr>
               	cmpq	%rax, %r9
               	jne	<addr>
               	cmpq	%rax, %r10
               	jne	<addr>
               	movsd	-0x50(%rbp), %xmm14
               	movq	%xmm14, %rcx
               	movl	%eax, %edx
               	shlq	$0x20, %rax
               	orq	%rdx, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x11, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vmovdqu	<rip>, %xmm0
               	movq	%rbx, %rdi
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	leal	0x1(%rbx), %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x12, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	leal	-0x2(%rbx), %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	leal	0x3(%rbx), %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	leal	-0x4(%rbx), %ecx
               	movslq	%ecx, %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	movl	$0x5, %esi
               	callq	<addr>
               	shll	%ebx
               	cmpl	%ebx, %eax
               	je	<addr>
               	movl	$0x13, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movsd	-0x8(%rbp), %xmm0
               	callq	<addr>
               	movsd	-0x8(%rbp), %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x14, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	callq	<addr>
               	vpextrb	$0x0, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	je	<addr>
               	movl	$0x15, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0x8, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0x9, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0xa, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0xb, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0xc, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0xd, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0xe, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0xf, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	callq	<addr>
               	vpextrw	$0x0, %xmm0, %eax
               	cmpq	$0x1200, %rax           # imm = 0x1200
               	je	<addr>
               	movl	$0x16, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrw	$0x1, %xmm0, %eax
               	cmpq	$0x1200, %rax           # imm = 0x1200
               	jne	<addr>
               	vpextrw	$0x2, %xmm0, %eax
               	cmpq	$0x1200, %rax           # imm = 0x1200
               	jne	<addr>
               	vpextrw	$0x3, %xmm0, %eax
               	cmpq	$0x1200, %rax           # imm = 0x1200
               	jne	<addr>
               	vpextrw	$0x4, %xmm0, %eax
               	cmpq	$0x1200, %rax           # imm = 0x1200
               	jne	<addr>
               	vpextrw	$0x5, %xmm0, %eax
               	cmpq	$0x1200, %rax           # imm = 0x1200
               	jne	<addr>
               	vpextrw	$0x6, %xmm0, %eax
               	cmpq	$0x1200, %rax           # imm = 0x1200
               	jne	<addr>
               	vpextrw	$0x7, %xmm0, %eax
               	cmpq	$0x1200, %rax           # imm = 0x1200
               	jne	<addr>
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x120000, %rax         # imm = 0x120000
               	je	<addr>
               	movl	$0x17, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x120000, %rax         # imm = 0x120000
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x120000, %rax         # imm = 0x120000
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x120000, %rax         # imm = 0x120000
               	jne	<addr>
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1201, %rax          # imm = 0xEDFF
               	je	<addr>
               	movl	$0x18, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1201, %rax          # imm = 0xEDFF
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1201, %rax          # imm = 0xEDFF
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1201, %rax          # imm = 0xEDFF
               	jne	<addr>
               	callq	<addr>
               	vmovq	%xmm0, %rax
               	movabsq	$-0xff00ffff00ff01, %r11 # imm = 0xFF00FF0000FF00FF
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x19, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrq	$0x1, %xmm0, %rax
               	movabsq	$-0xff00ffff00ff01, %r11 # imm = 0xFF00FF0000FF00FF
               	cmpq	%r11, %rax
               	jne	<addr>
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	je	<addr>
               	movl	$0x1a, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1b, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0x1c, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	je	<addr>
               	movl	$0x1d, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	je	<addr>
               	vzeroupper
               	movl	$0x1e, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x2, %xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$0x12345, %rax          # imm = 0x12345
               	jne	<addr>
               	callq	<addr>
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x1f, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm1
               	vpextrd	$0x2, %xmm1, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	callq	<addr>
               	vpextrb	$0x0, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x1, %rax
               	je	<addr>
               	movl	$0x20, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	vpextrb	$0x1, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x2, %rax
               	jne	<addr>
               	vpextrb	$0x2, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	vpextrb	$0x3, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x4, %rax
               	jne	<addr>
               	vpextrb	$0x4, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x5, %rax
               	jne	<addr>
               	vpextrb	$0x5, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x6, %rax
               	jne	<addr>
               	vpextrb	$0x6, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$0x7, %rax
               	jne	<addr>
               	vpextrb	$0x7, %xmm0, %eax
               	movsbq	%al, %rax
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0x21, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	callq	<addr>
               	xorl	%eax, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0xe, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0xd, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0xb, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0xa, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x9, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
               	movl	$0x4, %eax
               	leaq	-0xb0(%rbp), %rsp
               	popq	%rbx
               	leave
               	retq
