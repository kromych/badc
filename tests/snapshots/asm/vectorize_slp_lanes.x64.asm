
vectorize_slp_lanes.x64:	file format elf64-x86-64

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

<pair_fma_f64>:
               	vmovddup	%xmm0, %xmm6            # xmm6 = xmm0[0,0]
               	vmovddup	%xmm1, %xmm4            # xmm4 = xmm1[0,0]
               	movups	(%rdi), %xmm2
               	movups	(%rsi), %xmm3
               	vsubpd	%xmm3, %xmm2, %xmm3
               	vfnmadd231pd	%xmm4, %xmm3, %xmm2 # xmm2 = -(xmm3 * xmm4) + xmm2
               	movsd	0x10(%rdi), %xmm4
               	vsubsd	0x10(%rsi), %xmm4, %xmm5
               	movups	%xmm2, (%rdi)
               	vfnmadd213sd	%xmm4, %xmm5, %xmm1 # xmm1 = -(xmm5 * xmm1) + xmm4
               	movsd	%xmm1, 0x10(%rdi)
               	movups	(%rsi), %xmm1
               	vfmadd231pd	%xmm6, %xmm3, %xmm1 # xmm1 = (xmm3 * xmm6) + xmm1
               	movups	%xmm1, (%rsi)
               	vfmadd213sd	0x10(%rsi), %xmm5, %xmm0 # xmm0 = (xmm5 * xmm0) + mem
               	movsd	%xmm0, 0x10(%rsi)
               	retq

<quad_add_f64>:
               	vmovups	(%rsi), %ymm0
               	vmovups	(%rdx), %ymm1
               	vaddpd	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%rdi)
               	vzeroupper
               	retq

<quad_shift_i32>:
               	movups	(%rsi), %xmm0
               	movups	(%rdx), %xmm1
               	vpsubd	%xmm1, %xmm0, %xmm0
               	pslld	$0x2, %xmm0
               	movups	%xmm0, (%rdi)
               	retq

<oct_shl_promo_i16>:
               	movups	(%rsi), %xmm0
               	movups	(%rdx), %xmm1
               	vpaddw	%xmm1, %xmm0, %xmm0
               	psllw	$0x3, %xmm0
               	movups	%xmm0, (%rdi)
               	retq

<oct_shr_promo_i16>:
               	movswq	(%rsi), %rax
               	movswq	(%rdx), %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movw	%ax, (%rdi)
               	movswq	0x2(%rsi), %rax
               	movswq	0x2(%rdx), %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movw	%ax, 0x2(%rdi)
               	movswq	0x4(%rsi), %rax
               	movswq	0x4(%rdx), %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movw	%ax, 0x4(%rdi)
               	movswq	0x6(%rsi), %rax
               	movswq	0x6(%rdx), %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movw	%ax, 0x6(%rdi)
               	movswq	0x8(%rsi), %rax
               	movswq	0x8(%rdx), %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movw	%ax, 0x8(%rdi)
               	movswq	0xa(%rsi), %rax
               	movswq	0xa(%rdx), %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movw	%ax, 0xa(%rdi)
               	movswq	0xc(%rsi), %rax
               	movswq	0xc(%rdx), %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movw	%ax, 0xc(%rdi)
               	movswq	0xe(%rsi), %rax
               	movswq	0xe(%rdx), %rcx
               	addq	%rcx, %rax
               	sarq	$0x3, %rax
               	movw	%ax, 0xe(%rdi)
               	retq

<copy_ptrs_and_store>:
               	movups	(%rdi), %xmm0
               	vmovq	%xmm0, %rax
               	movups	%xmm0, (%rsi)
               	movq	(%rdx), %rcx
               	addq	$0x5, %rcx
               	movq	%rcx, (%rax)
               	movq	0x8(%rdx), %rcx
               	addq	$0x7, %rcx
               	movq	%rcx, 0x8(%rax)
               	retq

<cross_seed_interleave>:
               	leal	0x1(%rdx), %eax
               	movl	%eax, %eax
               	incq	%rcx
               	movq	%rcx, (%rdi,%rax,8)
               	movq	(%rdi), %rax
               	leal	0x2(%rdx), %ecx
               	movl	%ecx, %ecx
               	leaq	0x1(%r8), %rdx
               	movq	%rdx, (%rdi,%rcx,8)
               	movq	0x8(%rdi), %rcx
               	addq	%r9, %rax
               	movq	%rax, (%rsi)
               	movq	0x8(%rsp), %rax
               	addq	%rcx, %rax
               	movq	%rax, 0x8(%rsi)
               	retq

<main>:
               	subq	$0x188, %rsp            # imm = 0x188
               	subq	$0x10, %rsp
               	leaq	0xe0(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movq	0x10(%rax), %r10
               	movq	%r10, 0x10(%rdi)
               	leaq	0xf8(%rsp), %rsi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	0x10(%rax), %r10
               	movq	%r10, 0x10(%rsi)
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	callq	<addr>
               	movsd	0xe0(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0xe8(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0xf0(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	movsd	0xf8(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x100(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x108(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	leaq	0x110(%rsp), %rsi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rsi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rsi)
               	leaq	0x130(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdx)
               	leaq	0x150(%rsp), %rdi
               	callq	<addr>
               	movsd	0x150(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x158(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x160(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x168(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	leaq	0x10(%rsp), %rsi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rsi)
               	leaq	0x20(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x30(%rsp), %rdi
               	callq	<addr>
               	movl	0x30(%rsp), %eax
               	cmpl	$0x30, %eax
               	jne	<addr>
               	movl	0x34(%rsp), %eax
               	cmpl	$-0x28, %eax
               	jne	<addr>
               	movl	0x38(%rsp), %eax
               	cmpl	$0x12c, %eax            # imm = 0x12C
               	jne	<addr>
               	movl	0x3c(%rsp), %eax
               	cmpl	$0x1c, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	leaq	0x40(%rsp), %rsi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rsi)
               	leaq	0x50(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0x60(%rsp), %rdi
               	callq	<addr>
               	movswq	0x60(%rsp), %rax
               	cmpl	$0x1388, %eax           # imm = 0x1388
               	jne	<addr>
               	movswq	0x62(%rsp), %rax
               	cmpl	$0xffffec78, %eax       # imm = 0xFFFFEC78
               	jne	<addr>
               	movswq	0x64(%rsp), %rax
               	cmpl	$0x10, %eax
               	jne	<addr>
               	movswq	0x66(%rsp), %rax
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	movswq	0x68(%rsp), %rax
               	cmpl	$0x1d4c, %eax           # imm = 0x1D4C
               	jne	<addr>
               	movswq	0x6a(%rsp), %rax
               	cmpl	$0xffffe2b4, %eax       # imm = 0xFFFFE2B4
               	jne	<addr>
               	movswq	0x6c(%rsp), %rax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movswq	0x6e(%rsp), %rax
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	leaq	0x70(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	leaq	0x50(%rsp), %rdx
               	callq	<addr>
               	movswq	0x74(%rsp), %rax
               	cmpl	$0x400, %eax            # imm = 0x400
               	jne	<addr>
               	movswq	0x76(%rsp), %rax
               	cmpl	$0x80, %eax
               	jne	<addr>
               	movswq	0x7c(%rsp), %rax
               	cmpl	$0x40, %eax
               	jne	<addr>
               	movswq	0x7e(%rsp), %rax
               	cmpl	$0x80, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	leaq	0x80(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	leaq	0x90(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movq	%rax, 0xa0(%rsp)
               	movq	%rcx, 0xa8(%rsp)
               	leaq	0xb0(%rsp), %rsi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rsi)
               	leaq	0xc0(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	leaq	0xa0(%rsp), %rdi
               	callq	<addr>
               	movq	0xb0(%rsp), %rax
               	leaq	0x80(%rsp), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	0xb8(%rsp), %rax
               	leaq	0x90(%rsp), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	movq	0x80(%rsp), %rax
               	cmpq	$0xf, %rax
               	jne	<addr>
               	movq	0x88(%rsp), %rax
               	cmpq	$0x1b, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	leaq	0x170(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	leaq	0xd0(%rsp), %rsi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rsi)
               	movq	$0x7d0, (%rsp)          # imm = 0x7D0
               	xorl	%edx, %edx
               	movl	$0x29, %ecx
               	movl	$0x3b, %r8d
               	movl	$0x3e8, %r9d            # imm = 0x3E8
               	callq	<addr>
               	movq	0xd0(%rsp), %rax
               	cmpq	$0x44c, %rax            # imm = 0x44C
               	jne	<addr>
               	movq	0xd8(%rsp), %rax
               	cmpq	$0x7fa, %rax            # imm = 0x7FA
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
               	xorl	%eax, %eax
               	addq	$0x10, %rsp
               	addq	$0x188, %rsp            # imm = 0x188
               	retq
