
vectorize_loop_reduce_select.x64:	file format elf64-x86-64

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

<sum_i32>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	cmpq	$0x10, %rsi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	addq	%rdx, %rcx
               	movq	%rcx, %rdx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movl	(%rdi,%rax,4), %ecx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	vzeroupper
               	retq

<xor_u32>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	cmpq	$0x10, %rsi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdi,%rcx), %r9
               	vmovups	(%r9), %ymm1
               	vpxor	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpxor	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpxor	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpxor	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	xorq	%rdx, %rcx
               	movq	%rcx, %rdx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movl	(%rdi,%rax,4), %ecx
               	xorq	%rcx, %rdx
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	vzeroupper
               	retq

<ordered_row_f64>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpq	$0x8, %rdx
               	jl	<addr>
               	movq	%rdx, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %xmm0
               	movabsq	$0x300000002, %r9       # imm = 0x300000002
               	vmovdqa	%xmm0, %xmm1
               	vpinsrq	$0x1, %r9, %xmm1, %xmm1
               	movl	$0x4, %r11d
               	vmovd	%r11d, %xmm6
               	vpbroadcastd	%xmm6, %xmm6
               	vmovd	%esi, %xmm3
               	vpbroadcastd	%xmm3, %xmm3
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm4
               	vpbroadcastd	%xmm4, %xmm4
               	vxorps	%ymm0, %ymm0, %ymm0
               	leaq	(%rdi,%rcx), %r9
               	vmovups	(%r9), %ymm5
               	vpaddd	%xmm1, %xmm3, %xmm2
               	vpaddd	%xmm4, %xmm2, %xmm7
               	vpmulld	%xmm7, %xmm2, %xmm2
               	vpsrld	$0x1f, %xmm2, %xmm7
               	vpaddd	%xmm7, %xmm2, %xmm2
               	vpsrad	$0x1, %xmm2, %xmm2
               	vpaddd	%xmm3, %xmm2, %xmm2
               	vpaddd	%xmm4, %xmm2, %xmm2
               	vcvtdq2pd	%xmm2, %xmm7
               	vpshufd	$0x4e, %xmm2, %xmm2     # xmm2 = xmm2[2,3,0,1]
               	vcvtdq2pd	%xmm2, %xmm2
               	vmovdqa	%xmm7, %xmm7
               	vinserti128	$0x1, %xmm2, %ymm7, %ymm2
               	vdivpd	%ymm2, %ymm5, %ymm2
               	vextracti128	$0x1, %ymm2, %xmm5
               	vpermilpd	$0x1, %xmm5, %xmm7 # xmm7 = xmm5[1,0]
               	vpermilpd	$0x1, %xmm2, %xmm8 # xmm8 = xmm2[1,0]
               	addsd	%xmm2, %xmm0
               	addsd	%xmm8, %xmm0
               	addsd	%xmm5, %xmm0
               	addsd	%xmm7, %xmm0
               	vpaddd	%xmm6, %xmm1, %xmm1
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	cmpl	%edx, %eax
               	jge	<addr>
               	vmovq	(%rdi,%rax,8), %xmm1
               	leaq	(%rsi,%rax), %rcx
               	leaq	0x1(%rcx), %r8
               	imulq	%r8, %rcx
               	movslq	%ecx, %rcx
               	movq	%rcx, %r8
               	shrq	$0x3f, %r8
               	addq	%r8, %rcx
               	sarq	%rcx
               	addq	%rsi, %rcx
               	incq	%rcx
               	movslq	%ecx, %rcx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rcx, %xmm2
               	divsd	%xmm2, %xmm1
               	addsd	%xmm1, %xmm0
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	vzeroupper
               	retq
               	vxorps	%ymm0, %ymm0, %ymm0
               	jmp	<addr>

<blend_gt_s32>:
               	subq	$0x18, %rsp
               	pushq	%r12
               	pushq	%rbx
               	movslq	%r9d, %r9
               	xorl	%eax, %eax
               	cmpq	$0x10, %r9
               	jl	<addr>
               	movq	%r9, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r11
               	shlq	$0x2, %r11
               	xorl	%r10d, %r10d
               	leaq	(%rcx,%r10), %rbx
               	vmovups	(%rbx), %ymm0
               	leaq	(%r8,%r10), %rbx
               	vmovups	(%rbx), %ymm1
               	leaq	(%rdx,%r10), %rbx
               	vmovups	(%rbx), %ymm2
               	leaq	(%rsi,%r10), %rbx
               	vmovups	(%rbx), %ymm3
               	movq	%r11, 0x10(%rsp)
               	vpcmpgtd	%ymm2, %ymm3, %ymm2
               	vpblendvb	%ymm2, %ymm0, %ymm1, %ymm0
               	leaq	(%rdi,%r10), %rbx
               	vmovups	%ymm0, (%rbx)
               	addq	$0x20, %r10
               	movq	0x10(%rsp), %r11
               	cmpq	%r11, %r10
               	jne	<addr>
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movslq	(%rcx,%rax,4), %r10
               	movslq	(%r8,%rax,4), %r11
               	movl	(%rdx,%rax,4), %ebx
               	movl	(%rsi,%rax,4), %r12d
               	cmpl	%ebx, %r12d
               	cmovleq	%r11, %r10
               	movl	%r10d, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x18, %rsp
               	retq

<blend_hi_u32>:
               	subq	$0x18, %rsp
               	pushq	%r12
               	pushq	%rbx
               	movslq	%r9d, %r9
               	xorl	%eax, %eax
               	cmpq	$0x10, %r9
               	jl	<addr>
               	movq	%r9, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r11
               	shlq	$0x2, %r11
               	xorl	%r10d, %r10d
               	movq	%r11, 0x10(%rsp)
               	movl	$0x80000000, %r11d      # imm = 0x80000000
               	vmovd	%r11d, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	movq	0x10(%rsp), %r11
               	leaq	(%rcx,%r10), %rbx
               	vmovups	(%rbx), %ymm1
               	leaq	(%r8,%r10), %rbx
               	vmovups	(%rbx), %ymm2
               	leaq	(%rdx,%r10), %rbx
               	vmovups	(%rbx), %ymm3
               	leaq	(%rsi,%r10), %rbx
               	vmovups	(%rbx), %ymm4
               	vpxor	%ymm0, %ymm4, %ymm4
               	vpxor	%ymm0, %ymm3, %ymm3
               	movq	%r11, 0x10(%rsp)
               	vpcmpgtd	%ymm3, %ymm4, %ymm3
               	vpblendvb	%ymm3, %ymm1, %ymm2, %ymm1
               	leaq	(%rdi,%r10), %rbx
               	vmovups	%ymm1, (%rbx)
               	addq	$0x20, %r10
               	movq	0x10(%rsp), %r11
               	cmpq	%r11, %r10
               	jne	<addr>
               	cmpl	%r9d, %eax
               	jge	<addr>
               	movl	(%rcx,%rax,4), %r10d
               	movl	(%r8,%rax,4), %r11d
               	movl	(%rdx,%rax,4), %ebx
               	movl	(%rsi,%rax,4), %r12d
               	cmpl	%ebx, %r12d
               	cmovbeq	%r11, %r10
               	movl	%r10d, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x18, %rsp
               	retq

<iv_affine_i32>:
               	movslq	%esi, %rcx
               	movslq	%edx, %rdx
               	cmpq	%rdx, %rcx
               	setl	%sil
               	movzbq	%sil, %rsi
               	movq	%rdx, %rax
               	subq	%rcx, %rax
               	cmpq	$0x10, %rax
               	setae	%r8b
               	movzbq	%r8b, %r8
               	andq	%r8, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	leaq	(%rcx,%rax), %rsi
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %r9       # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %r9       # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %r9       # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vmovd	%ecx, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	vpaddd	%ymm0, %ymm1, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movl	$0x5, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	movl	$0xb, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastd	%xmm3, %ymm3
               	vpmulld	%ymm2, %ymm0, %ymm4
               	vpaddd	%ymm3, %ymm4, %ymm4
               	leaq	(%rdi,%rax), %r9
               	vmovups	%ymm4, (%r9)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rax
               	nop
               	cmpq	%r8, %rax
               	jne	<addr>
               	cmpl	%edx, %esi
               	jge	<addr>
               	movq	%rsi, %rax
               	subq	%rcx, %rax
               	movslq	%eax, %rax
               	leaq	(%rsi,%rsi,4), %r8
               	addq	$0xb, %r8
               	movl	%r8d, (%rdi,%rax,4)
               	incq	%rsi
               	cmpl	%edx, %esi
               	jl	<addr>
               	vzeroupper
               	retq
               	movq	%rcx, %rsi
               	jmp	<addr>

<count_zero_u8>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	cmpq	$0x40, %rsi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm2, %xmm2, %xmm2
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastb	%xmm3, %ymm3
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rdi,%rcx), %rdx
               	vmovups	(%rdx), %ymm4
               	vpcmpeqb	%ymm2, %ymm4, %ymm4
               	vpand	%ymm3, %ymm4, %ymm4
               	vpsadbw	%ymm1, %ymm4, %ymm4
               	vpaddq	%ymm4, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	0x1(%rcx), %rdx
               	cmpb	$0x0, (%rdi,%rax)
               	cmoveq	%rdx, %rcx
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	vzeroupper
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>

<sum_u8_to_i64>:
               	movslq	%esi, %rsi
               	xorl	%eax, %eax
               	cmpq	$0x40, %rsi
               	jl	<addr>
               	movq	%rsi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	vpxor	%xmm1, %xmm1, %xmm1
               	vmovaps	%ymm1, %ymm0
               	leaq	(%rdi,%rcx), %r8
               	vmovups	(%r8), %ymm2
               	vpsadbw	%ymm1, %ymm2, %ymm2
               	vpaddq	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	addq	%rcx, %rdx
               	cmpl	%esi, %eax
               	jge	<addr>
               	movzbq	(%rdi,%rax), %rcx
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rdx, %rax
               	vzeroupper
               	retq

<horner_deg4_f64>:
               	movl	$0x100, %ecx            # imm = 0x100
               	xorl	%eax, %eax
               	movsd	0x18(%rsi), %xmm0
               	vbroadcastsd	%xmm0, %ymm3
               	movsd	0x20(%rsi), %xmm0
               	vbroadcastsd	%xmm0, %ymm4
               	movsd	0x10(%rsi), %xmm0
               	vbroadcastsd	%xmm0, %ymm5
               	movsd	0x8(%rsi), %xmm0
               	vbroadcastsd	%xmm0, %ymm6
               	movsd	(%rsi), %xmm0
               	vbroadcastsd	%xmm0, %ymm7
               	vxorps	%ymm0, %ymm0, %ymm0
               	leaq	(%rdi,%rax), %rdx
               	vmovups	(%rdx), %ymm1
               	vmovaps	%ymm3, %ymm2
               	vfmadd231pd	%ymm1, %ymm4, %ymm2 # ymm2 = (ymm4 * ymm1) + ymm2
               	vmovaps	%ymm5, %ymm8
               	vfmadd231pd	%ymm1, %ymm2, %ymm8 # ymm8 = (ymm2 * ymm1) + ymm8
               	vmovaps	%ymm6, %ymm9
               	vfmadd231pd	%ymm1, %ymm8, %ymm9 # ymm9 = (ymm8 * ymm1) + ymm9
               	vmovaps	%ymm7, %ymm2
               	vfmadd231pd	%ymm1, %ymm9, %ymm2 # ymm2 = (ymm9 * ymm1) + ymm2
               	vextracti128	$0x1, %ymm2, %xmm1
               	vpermilpd	$0x1, %xmm1, %xmm8 # xmm8 = xmm1[1,0]
               	vpermilpd	$0x1, %xmm2, %xmm9 # xmm9 = xmm2[1,0]
               	addsd	%xmm2, %xmm0
               	addsd	%xmm9, %xmm0
               	addsd	%xmm1, %xmm0
               	addsd	%xmm8, %xmm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	retq

<main>:
               	subq	$0xb08, %rsp            # imm = 0xB08
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	xorl	%eax, %eax
               	movl	$0x44, %ecx
               	movl	$0x9e3779b9, %edi       # imm = 0x9E3779B9
               	cmpq	$0x10, %rcx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	leaq	0x7a8(%rsp), %rsi
               	leaq	0x8b8(%rsp), %r8
               	xorl	%ecx, %ecx
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %r9       # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %r9       # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %r9       # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r9, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movl	$0x13, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	movl	$0x190, %r11d           # imm = 0x190
               	vmovd	%r11d, %xmm3
               	vpbroadcastd	%xmm3, %ymm3
               	movl	$0x1, %r11d
               	vmovd	%r11d, %xmm4
               	vpbroadcastd	%xmm4, %ymm4
               	movl	$0x9e3779b9, %r11d      # imm = 0x9E3779B9
               	vmovd	%r11d, %xmm5
               	vpbroadcastd	%xmm5, %ymm5
               	vpmulld	%ymm2, %ymm0, %ymm6
               	vpsubd	%ymm3, %ymm6, %ymm6
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm6, (%r9)
               	vpaddd	%ymm4, %ymm0, %ymm6
               	vpmulld	%ymm5, %ymm6, %ymm6
               	leaq	(%r8,%rcx), %r9
               	vmovups	%ymm6, (%r9)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	cmpl	$0x44, %eax
               	jge	<addr>
               	imulq	$0x13, %rax, %rdx
               	subq	$0x190, %rdx            # imm = 0x190
               	movl	%edx, 0x7a8(%rsp,%rax,4)
               	leaq	0x1(%rax), %rcx
               	movq	%rcx, %rsi
               	imulq	%rdi, %rsi
               	movl	%esi, 0x8b8(%rsp,%rax,4)
               	movq	%rcx, %rax
               	nopl	(%rax)
               	cmpl	$0x44, %eax
               	jl	<addr>
               	leaq	0xad0(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	xorl	%r14d, %r14d
               	movl	0xad0(%rsp,%r14,4), %r13d
               	movl	$0x11, %r12d
               	movl	$0xcafebabe, %ebx       # imm = 0xCAFEBABE
               	movl	$0x0, 0xaf0(%rsp)
               	nopl	(%rax)
               	jmp	<addr>
               	movslq	0xaf0(%rsp), %rcx
               	movl	0x7a8(%rsp,%rcx,4), %eax
               	addq	%rax, %r12
               	movslq	0xaf0(%rsp), %rcx
               	movl	0x8b8(%rsp,%rcx,4), %eax
               	xorq	%rax, %rbx
               	movl	0xaf0(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0xaf0(%rsp)
               	movl	0xaf0(%rsp), %eax
               	nop
               	cmpl	%r13d, %eax
               	jl	<addr>
               	movq	%r13, %rsi
               	leaq	0x7a8(%rsp), %rdi
               	movl	$0x11, %edx
               	vzeroupper
               	callq	<addr>
               	nopl	(%rax)
               	cmpl	%r12d, %eax
               	jne	<addr>
               	movq	%r13, %rsi
               	leaq	0x8b8(%rsp), %rdi
               	movl	$0xcafebabe, %edx       # imm = 0xCAFEBABE
               	vzeroupper
               	nopl	(%rax)
               	callq	<addr>
               	cmpl	%ebx, %eax
               	jne	<addr>
               	incq	%r14
               	cmpl	$0x8, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0x9c8(%rsp), %rdx
               	vmovsd	<rip>, %xmm0
               	imulq	$0x33333334, %rax, %rcx # imm = 0x33333334
               	shrq	$0x20, %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	movq	%rax, %rsi
               	subq	%rcx, %rsi
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rsi, %xmm1
               	vmovsd	<rip>, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	%xmm0, 0x9c8(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x25, %eax
               	jl	<addr>
               	xorl	%ebx, %ebx
               	movl	$0x0, 0xaf8(%rsp)
               	vxorps	%ymm1, %ymm1, %ymm1
               	jmp	<addr>
               	movslq	0xaf8(%rsp), %rax
               	vmovq	0x9c8(%rsp,%rax,8), %xmm0
               	addq	%rbx, %rax
               	leaq	0x1(%rax), %rcx
               	imulq	%rcx, %rax
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rcx, %rax
               	sarq	%rax
               	addq	%rbx, %rax
               	incq	%rax
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rax, %xmm2
               	divsd	%xmm2, %xmm0
               	addsd	%xmm0, %xmm1
               	movl	0xaf8(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0xaf8(%rsp)
               	movl	0xaf8(%rsp), %eax
               	cmpl	$0x25, %eax
               	jl	<addr>
               	movsd	%xmm1, 0x28(%rsp)
               	movq	%rbx, %rsi
               	leaq	0x9c8(%rsp), %rdi
               	movl	$0x25, %edx
               	vzeroupper
               	callq	<addr>
               	movsd	0x28(%rsp), %xmm1
               	nopl	(%rax)
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0x4, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x80000000, %edx       # imm = 0x80000000
               	leaq	0x3e8(%rax), %rsi
               	movl	%esi, 0x280(%rsp,%rax,4)
               	movq	$-0x3e8, %rcx           # imm = 0xFC18
               	subq	%rax, %rcx
               	movl	%ecx, 0x318(%rsp,%rax,4)
               	leaq	(%rax,%rdx), %rsi
               	testb	$0x1, %al
               	cmoveq	%rax, %rsi
               	movl	%esi, 0x448(%rsp,%rax,4)
               	movl	$0x32, 0x4e0(%rsp,%rax,4)
               	leaq	0x11110000(%rax), %rsi
               	movl	%esi, 0x578(%rsp,%rax,4)
               	leaq	0x22220000(%rax), %rsi
               	movl	%esi, 0x610(%rsp,%rax,4)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x25, %eax
               	jl	<addr>
               	leaq	0x1e8(%rsp), %rbx
               	leaq	0x7a8(%rsp), %rsi
               	leaq	0xc(%rsi), %rdx
               	movq	%rbx, %rdi
               	leaq	0x280(%rsp), %rcx
               	leaq	0x318(%rsp), %r8
               	movl	$0x25, %r9d
               	vzeroupper
               	callq	<addr>
               	leaq	0x3b0(%rsp), %rdi
               	leaq	0x448(%rsp), %rsi
               	leaq	0x4e0(%rsp), %rdx
               	leaq	0x578(%rsp), %rcx
               	leaq	0x610(%rsp), %r8
               	movl	$0x25, %r9d
               	vzeroupper
               	callq	<addr>
               	movl	$0x0, 0xb00(%rsp)
               	jmp	<addr>
               	movslq	0xb00(%rsp), %rax
               	movl	0x1e8(%rsp,%rax,4), %ecx
               	movslq	0xb00(%rsp), %rdx
               	movl	0x7a8(%rsp,%rdx,4), %edx
               	movl	0xb00(%rsp), %esi
               	addq	$0x3, %rsi
               	movslq	%esi, %rsi
               	movl	0x7a8(%rsp,%rsi,4), %eax
               	cmpl	%eax, %edx
               	jle	<addr>
               	movslq	0xb00(%rsp), %rdx
               	movl	0x280(%rsp,%rdx,4), %eax
               	cmpl	%eax, %ecx
               	jne	<addr>
               	movslq	0xb00(%rsp), %rcx
               	movl	0x3b0(%rsp,%rcx,4), %ecx
               	movslq	0xb00(%rsp), %rdx
               	movl	0x448(%rsp,%rdx,4), %eax
               	movslq	0xb00(%rsp), %rsi
               	movl	0x4e0(%rsp,%rsi,4), %edx
               	nop
               	cmpl	%edx, %eax
               	jbe	<addr>
               	movslq	0xb00(%rsp), %rdx
               	movl	0x578(%rsp,%rdx,4), %eax
               	cmpl	%eax, %ecx
               	je	<addr>
               	jmp	<addr>
               	movslq	0xb00(%rsp), %rdx
               	movl	0x610(%rsp,%rdx,4), %eax
               	jmp	<addr>
               	movslq	0xb00(%rsp), %rdx
               	movl	0x318(%rsp,%rdx,4), %eax
               	nopl	(%rax)
               	jmp	<addr>
               	movl	0xb00(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0xb00(%rsp)
               	movl	0xb00(%rsp), %eax
               	nopl	(%rax)
               	cmpl	$0x25, %eax
               	jl	<addr>
               	leaq	0xc8(%rsp), %rbx
               	movq	%rbx, %rdi
               	xorl	%esi, %esi
               	movl	$0x23, %edx
               	vzeroupper
               	callq	<addr>
               	leaq	0x158(%rsp), %rdi
               	movq	$-0x9, %rsi
               	movl	$0x1a, %edx
               	vzeroupper
               	callq	<addr>
               	movl	$0x0, 0xb08(%rsp)
               	jmp	<addr>
               	movslq	0xb08(%rsp), %rax
               	movl	0xc8(%rsp,%rax,4), %eax
               	movl	0xb08(%rsp), %ecx
               	leaq	(%rcx,%rcx,4), %rcx
               	addq	$0xb, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movslq	0xb08(%rsp), %rcx
               	movl	0x158(%rsp,%rcx,4), %eax
               	movl	0xb08(%rsp), %ecx
               	subq	$0x9, %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	addq	$0xb, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	0xb08(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0xb08(%rsp)
               	movl	0xb08(%rsp), %eax
               	cmpl	$0x23, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x60(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x64, %eax
               	jge	<addr>
               	imulq	$0x55555556, %rax, %rdx # imm = 0x55555556
               	shrq	$0x20, %rdx
               	leaq	(%rdx,%rdx,2), %rdx
               	movq	%rax, %rdi
               	subq	%rdx, %rdi
               	testl	%edi, %edi
               	je	<addr>
               	imulq	$0x24924925, %rax, %rdx # imm = 0x24924925
               	shrq	$0x20, %rdx
               	imulq	$0x7, %rdx, %rdx
               	movq	%rax, %rdi
               	subq	%rdx, %rdi
               	testl	%edi, %edi
               	jne	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movq	%rax, %rdx
               	andq	$0x37, %rdx
               	addq	$0xc8, %rdx
               	jmp	<addr>
               	leaq	0x790(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	xorl	%r14d, %r14d
               	movl	0x790(%rsp,%r14,4), %r13d
               	xorl	%ebx, %ebx
               	movl	$0x3e8, %r12d           # imm = 0x3E8
               	movl	%ebx, 0xb10(%rsp)
               	jmp	<addr>
               	movslq	0xb10(%rsp), %rcx
               	leaq	0x1(%rbx), %rdx
               	cmpb	$0x0, 0x60(%rsp,%rcx)
               	cmoveq	%rdx, %rbx
               	movslq	0xb10(%rsp), %rcx
               	movzbq	0x60(%rsp,%rcx), %rax
               	addq	%rax, %r12
               	movl	0xb10(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0xb10(%rsp)
               	movl	0xb10(%rsp), %eax
               	cmpl	%r13d, %eax
               	jl	<addr>
               	movq	%r13, %rsi
               	leaq	0x60(%rsp), %rdi
               	vzeroupper
               	callq	<addr>
               	cmpl	%ebx, %eax
               	jne	<addr>
               	movq	%r13, %rsi
               	leaq	0x60(%rsp), %rdi
               	movl	$0x3e8, %edx            # imm = 0x3E8
               	vzeroupper
               	callq	<addr>
               	cmpq	%r12, %rax
               	jne	<addr>
               	incq	%r14
               	cmpl	$0x6, %r14d
               	jl	<addr>
               	leaq	0x38(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	movq	0x20(%rcx), %r10
               	movq	%r10, 0x20(%rax)
               	movl	$0x100, %ecx            # imm = 0x100
               	leaq	0x6a8(%rsp), %rdx
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %xmm0
               	movabsq	$0x300000002, %rsi      # imm = 0x300000002
               	vpinsrq	$0x1, %rsi, %xmm0, %xmm0
               	movl	$0x4, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %xmm1
               	vmovsd	<rip>, %xmm2
               	vbroadcastsd	%xmm2, %ymm2
               	vmovsd	<rip>, %xmm3
               	vbroadcastsd	%xmm3, %ymm3
               	vcvtdq2pd	%xmm0, %xmm4
               	vpshufd	$0x4e, %xmm0, %xmm5     # xmm5 = xmm0[2,3,0,1]
               	vcvtdq2pd	%xmm5, %xmm5
               	vmovdqa	%xmm4, %xmm4
               	vinserti128	$0x1, %xmm5, %ymm4, %ymm4
               	vmovaps	%ymm2, %ymm5
               	vfmadd231pd	%ymm3, %ymm4, %ymm5 # ymm5 = (ymm4 * ymm3) + ymm5
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm5, (%rsi)
               	vpaddd	%xmm1, %xmm0, %xmm0
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movl	$0x0, 0xb18(%rsp)
               	vxorps	%ymm1, %ymm1, %ymm1
               	jmp	<addr>
               	movslq	0xb18(%rsp), %rcx
               	vmovq	0x6a8(%rsp,%rcx,8), %xmm0
               	movsd	0x58(%rsp), %xmm2
               	movsd	0x50(%rsp), %xmm3
               	vfmadd213sd	%xmm3, %xmm0, %xmm2 # xmm2 = (xmm0 * xmm2) + xmm3
               	movsd	0x48(%rsp), %xmm3
               	vfmadd213sd	%xmm3, %xmm0, %xmm2 # xmm2 = (xmm0 * xmm2) + xmm3
               	movsd	0x40(%rsp), %xmm3
               	vfmadd213sd	%xmm3, %xmm0, %xmm2 # xmm2 = (xmm0 * xmm2) + xmm3
               	movsd	0x38(%rsp), %xmm3
               	vfmadd213sd	%xmm3, %xmm2, %xmm0 # xmm0 = (xmm2 * xmm0) + xmm3
               	addsd	%xmm0, %xmm1
               	movl	0xb18(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0xb18(%rsp)
               	movl	0xb18(%rsp), %eax
               	nopl	(%rax)
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movsd	%xmm1, 0x28(%rsp)
               	leaq	0x6a8(%rsp), %rdi
               	leaq	0x38(%rsp), %rsi
               	vzeroupper
               	callq	<addr>
               	movsd	0x28(%rsp), %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3c, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	movl	$0x33, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	movl	$0x32, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	movl	$0x29, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	movl	$0x28, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	movl	$0x1f, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	movl	$0x1e, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	movl	$0x14, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	movl	$0xb, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	vzeroupper
               	addq	$0xb08, %rsp            # imm = 0xB08
               	retq
