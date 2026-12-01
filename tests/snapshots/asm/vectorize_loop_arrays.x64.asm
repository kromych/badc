
vectorize_loop_arrays.x64:	file format elf64-x86-64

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

<add_f32_restrict>:
               	pushq	%rbx
               	movslq	%ecx, %rcx
               	xorl	%eax, %eax
               	cmpq	$0x10, %rcx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	xorl	%r8d, %r8d
               	leaq	(%rsi,%r8), %r10
               	vmovups	(%r10), %ymm0
               	leaq	(%rdx,%r8), %r10
               	vmovups	(%r10), %ymm1
               	vaddps	%ymm1, %ymm0, %ymm0
               	leaq	(%rdi,%r8), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %r8
               	cmpq	%r9, %r8
               	jne	<addr>
               	cmpl	%ecx, %eax
               	jge	<addr>
               	vmovss	(%rsi,%rax,4), %xmm0
               	vaddss	(%rdx,%rax,4), %xmm0, %xmm0
               	vmovss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	%ecx, %eax
               	jl	<addr>
               	popq	%rbx
               	vzeroupper
               	retq

<scale_bias_f64_may_alias>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpq	$0x8, %rdx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r8
               	shlq	$0x3, %r8
               	leaq	(%rdi,%r8), %r9
               	leaq	(%rsi,%r8), %r10
               	cmpq	%rsi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%rdi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	xorl	%eax, %eax
               	vbroadcastsd	%xmm1, %ymm2
               	vbroadcastsd	%xmm0, %ymm3
               	leaq	(%rsi,%rax), %r9
               	vmovups	(%r9), %ymm4
               	vmovaps	%ymm2, %ymm5
               	vfmadd231pd	%ymm3, %ymm4, %ymm5 # ymm5 = (ymm4 * ymm3) + ymm5
               	leaq	(%rdi,%rax), %r9
               	vmovups	%ymm5, (%r9)
               	addq	$0x20, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	movq	%rcx, %rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movapd	%xmm0, %xmm2
               	vfmadd132sd	(%rsi,%rax,8), %xmm1, %xmm2 # xmm2 = (xmm2 * mem) + xmm1
               	vmovsd	%xmm2, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	vzeroupper
               	retq

<sdiv_pow2_i32>:
               	pushq	%rbx
               	movslq	%ecx, %rcx
               	xorl	%eax, %eax
               	cmpq	$0x10, %rcx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rbx
               	shlq	$0x2, %rbx
               	xorl	%r8d, %r8d
               	movl	$0x7, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	leaq	(%rdx,%r8), %r9
               	vmovups	(%r9), %ymm0
               	vpsrad	$0x1f, %ymm0, %ymm1
               	vpsrld	$0x1e, %ymm1, %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm0
               	vpsrad	$0x2, %ymm0, %ymm0
               	leaq	(%rdi,%r8), %r10
               	vmovups	%ymm0, (%r10)
               	vmovups	(%r9), %ymm0
               	vpsrad	$0x1f, %ymm0, %ymm1
               	vpsrld	$0x1d, %ymm1, %ymm1
               	vpaddd	%ymm1, %ymm0, %ymm0
               	vpand	%ymm2, %ymm0, %ymm0
               	vpsubd	%ymm1, %ymm0, %ymm0
               	leaq	(%rsi,%r8), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %r8
               	nop
               	cmpq	%rbx, %r8
               	jne	<addr>
               	cmpl	%ecx, %eax
               	jge	<addr>
               	movslq	(%rdx,%rax,4), %r8
               	movq	%r8, %r9
               	shrq	$0x3e, %r9
               	addq	%r9, %r8
               	sarq	$0x2, %r8
               	movl	%r8d, (%rdi,%rax,4)
               	movslq	(%rdx,%rax,4), %r8
               	movq	%r8, %r9
               	shrq	$0x3d, %r9
               	addq	%r9, %r8
               	andq	$0x7, %r8
               	subq	%r9, %r8
               	movl	%r8d, (%rsi,%rax,4)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	%ecx, %eax
               	jl	<addr>
               	popq	%rbx
               	vzeroupper
               	retq

<header_iv_extend>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpq	$0x10, %rdx
               	jl	<addr>
               	movq	%rdx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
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
               	leaq	(%rsi,%rcx), %r9
               	vmovups	(%r9), %ymm2
               	vpaddd	%ymm0, %ymm2, %ymm2
               	leaq	(%rdi,%rcx), %r9
               	vmovups	%ymm2, (%r9)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	nopw	(%rax,%rax)
               	cmpl	%edx, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	addq	%rax, %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	vzeroupper
               	retq

<zext_iv_high_bits>:
               	movl	(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, (%rdi)
               	movl	0x4(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x4(%rdi)
               	movl	0x8(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x8(%rdi)
               	movl	0xc(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0xc(%rdi)
               	movl	0x10(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x10(%rdi)
               	movl	0x14(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x14(%rdi)
               	movl	0x18(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x18(%rdi)
               	movl	0x1c(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x1c(%rdi)
               	movl	0x20(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x20(%rdi)
               	movl	0x24(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x24(%rdi)
               	movl	0x28(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x28(%rdi)
               	movl	0x2c(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x2c(%rdi)
               	movl	0x30(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x30(%rdi)
               	movl	0x34(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x34(%rdi)
               	movl	0x38(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x38(%rdi)
               	movl	0x3c(%rsi), %eax
               	addq	$0x3, %rax
               	movl	%eax, 0x3c(%rdi)
               	retq

<i32_cast_cond_wrap>:
               	movl	$0x7ffffff0, %eax       # imm = 0x7FFFFFF0
               	cmpl	%esi, %eax
               	je	<addr>
               	leaq	-0x7ffffff0(%rax), %rcx
               	movl	$0x7, (%rdi,%rcx,4)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	%esi, %eax
               	jne	<addr>
               	retq

<cmp32_long_bound>:
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	movl	$0x63, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	retq

<non_restrict_fn_proto_dim>:
               	movl	$0x1, (%rdi)
               	movl	$0x2, (%rsi)
               	movl	(%rdi), %eax
               	retq

<restrict_canceled_term>:
               	movq	%rsi, %rax
               	orq	%rdx, %rax
               	orq	%rdi, %rdx
               	subq	%rdx, %rax
               	addq	%rdi, %rax
               	movl	$0x1, (%rsi)
               	movl	$0x2, (%rax)
               	movl	(%rsi), %eax
               	retq

<restrict_phi_based_on>:
               	xorl	%eax, %eax
               	leaq	0x8(%rsi), %rcx
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	movl	$0x1, (%rdx)
               	movl	$0x2, %eax
               	movl	$0x1, (%rsi,%rax,4)
               	movl	$0x2, (%rdi)
               	movl	(%rsi,%rax,4), %eax
               	retq

<global_overlap_i32>:
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rcx,%rax,4), %edx
               	incq	%rdx
               	movl	%edx, 0x8(%rcx,%rax,4)
               	movl	0x4(%rcx,%rax,4), %edx
               	incq	%rdx
               	movl	%edx, 0xc(%rcx,%rax,4)
               	leaq	0x4(%rax), %rdx
               	movl	0x8(%rcx,%rax,4), %esi
               	incq	%rsi
               	movl	%esi, 0x10(%rcx,%rax,4)
               	movl	0xc(%rcx,%rax,4), %esi
               	incq	%rsi
               	movl	%esi, 0x14(%rcx,%rax,4)
               	movq	%rdx, %rax
               	nopl	(%rax,%rax)
               	cmpl	$0x20, %eax
               	jl	<addr>
               	retq

<global_step4_i32>:
               	movl	$0x80, %edx
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x10(%rcx), %rsi
               	xorl	%eax, %eax
               	movl	$0x3, %r11d
               	vmovd	%r11d, %xmm0
               	vpbroadcastd	%xmm0, %xmm0
               	leaq	(%rcx,%rax), %rdi
               	movups	(%rdi), %xmm1
               	vpaddd	%xmm0, %xmm1, %xmm1
               	leaq	(%rsi,%rax), %rdi
               	movups	%xmm1, (%rdi)
               	addq	$0x10, %rax
               	nopl	(%rax,%rax)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	retq

<scratch_flip_i32>:
               	subq	$0x88, %rsp
               	xorl	%eax, %eax
               	leaq	-0x1(%rdi), %rcx
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rcx, %rsi
               	subq	%rax, %rsi
               	movl	%esi, 0x40(%rsp,%rax,4)
               	incq	%rax
               	nop
               	cmpl	%edi, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	0x40(%rsp,%rax,4), %edx
               	movl	%edx, (%rsp,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movl	(%rsp), %ecx
               	leaq	-0x1(%rdi), %rdx
               	movslq	%edx, %rdx
               	movl	(%rsp,%rdx,4), %eax
               	movl	%eax, 0x40(%rsp)
               	addq	%rcx, %rax
               	addq	$0x88, %rsp
               	retq

<main>:
               	subq	$0x898, %rsp            # imm = 0x898
               	pushq	%r12
               	pushq	%rbx
               	xorl	%eax, %eax
               	leaq	0x410(%rsp), %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x410(%rsp,%rax,4)
               	leaq	0x4b0(%rsp), %rsi
               	movq	%rax, %rdx
               	andq	$0x3, %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x4b0(%rsp,%rax,4)
               	leaq	0x1(%rax), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x414(%rsp,%rax,4)
               	andq	$0x3, %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x4b4(%rsp,%rax,4)
               	leaq	0x2(%rax), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x418(%rsp,%rax,4)
               	leaq	0x4b0(%rsp), %rsi
               	andq	$0x3, %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x4b8(%rsp,%rax,4)
               	leaq	0x3(%rax), %rcx
               	leaq	0x410(%rsp), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rcx, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x41c(%rsp,%rax,4)
               	andq	$0x3, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rcx, %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x4bc(%rsp,%rax,4)
               	addq	$0x4, %rax
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	0x850(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	movl	0x18(%rcx), %r10d
               	movl	%r10d, 0x18(%rax)
               	xorl	%r12d, %r12d
               	movl	0x850(%rsp,%r12,4), %ebx
               	movl	$0xa0, %ecx
               	leaq	0x370(%rsp), %rdx
               	xorl	%eax, %eax
               	vmovss	<rip>, %xmm0
               	vbroadcastss	%xmm0, %ymm0
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm0, (%rsi)
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	movq	%rbx, %rcx
               	leaq	0x370(%rsp), %rdi
               	leaq	0x410(%rsp), %rsi
               	leaq	0x4b0(%rsp), %rdx
               	vzeroupper
               	callq	<addr>
               	movl	$0x0, 0x870(%rsp)
               	jmp	<addr>
               	movl	0x870(%rsp), %eax
               	cmpl	%ebx, %eax
               	jge	<addr>
               	leaq	0x410(%rsp), %rax
               	movslq	0x870(%rsp), %rcx
               	vmovss	0x410(%rsp,%rcx,4), %xmm0
               	leaq	0x4b0(%rsp), %rax
               	movslq	0x870(%rsp), %rcx
               	vaddss	0x4b0(%rsp,%rcx,4), %xmm0, %xmm0
               	leaq	0x370(%rsp), %rax
               	movslq	0x870(%rsp), %rcx
               	vmovss	0x370(%rsp,%rcx,4), %xmm1
               	nopw	%cs:(%rax,%rax)
               	nopl	(%rax)
               	ucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	jmp	<addr>
               	movl	$0xc2c60000, %r11d      # imm = 0xC2C60000
               	vmovq	%r11, %xmm0
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	movl	0x870(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0x870(%rsp)
               	movl	0x870(%rsp), %eax
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %eax
               	jl	<addr>
               	incq	%r12
               	cmpl	$0x7, %r12d
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0x5f0(%rsp), %rcx
               	leaq	0x1(%rax), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	vmovsd	%xmm0, 0x5f0(%rsp,%rax,8)
               	leaq	0x730(%rsp), %rdx
               	vmovsd	%xmm0, 0x730(%rsp,%rax,8)
               	leaq	0x2(%rax), %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	vmovsd	%xmm0, 0x5f8(%rsp,%rax,8)
               	vmovsd	%xmm0, 0x738(%rsp,%rax,8)
               	leaq	0x3(%rax), %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	vmovsd	%xmm0, 0x600(%rsp,%rax,8)
               	vmovsd	%xmm0, 0x740(%rsp,%rax,8)
               	leaq	0x4(%rax), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	vmovsd	%xmm0, 0x608(%rsp,%rax,8)
               	leaq	0x730(%rsp), %rcx
               	vmovsd	%xmm0, 0x748(%rsp,%rax,8)
               	movq	%rdx, %rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	0x5f0(%rsp), %rsi
               	leaq	0x8(%rsi), %rdi
               	vmovsd	<rip>, %xmm0
               	vmovsd	<rip>, %xmm1
               	movsd	%xmm0, 0x18(%rsp)
               	movl	$0x23, %edx
               	vzeroupper
               	callq	<addr>
               	movsd	0x18(%rsp), %xmm0
               	movl	$0x0, 0x878(%rsp)
               	jmp	<addr>
               	leaq	0x730(%rsp), %rax
               	movl	0x878(%rsp), %ecx
               	incq	%rcx
               	movslq	%ecx, %rcx
               	movslq	0x878(%rsp), %rdx
               	vmovq	0x730(%rsp,%rdx,8), %xmm1
               	vmovsd	<rip>, %xmm2
               	vfmadd213sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm1) + xmm2
               	vmovsd	%xmm1, 0x730(%rsp,%rcx,8)
               	movl	0x878(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0x878(%rsp)
               	movl	0x878(%rsp), %eax
               	cmpl	$0x23, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	vmovq	0x5f0(%rsp,%rax,8), %xmm0
               	vmovq	0x730(%rsp,%rax,8), %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	movabsq	$-0x7fffffff80000001, %rax # imm = 0x800000007FFFFFFF
               	movq	%rax, 0x1c0(%rsp)
               	movl	$0x8, %eax
               	movabsq	$-0x40000002bffffffd, %rcx # imm = 0xBFFFFFFD40000003
               	movq	%rcx, 0x1c8(%rsp)
               	movl	$0xffffffff, %ecx       # imm = 0xFFFFFFFF
               	movq	%rcx, 0x1d0(%rsp)
               	movabsq	$-0x6ffffffff, %rcx     # imm = 0xFFFFFFF900000001
               	movq	%rcx, 0x1d8(%rsp)
               	movl	$0x24, %ecx
               	cmpq	%rcx, %rax
               	setl	%dl
               	movzbq	%dl, %rdx
               	subq	%rax, %rcx
               	cmpq	$0x10, %rcx
               	setae	%sil
               	movzbq	%sil, %rsi
               	andq	%rsi, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	andq	$-0x8, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x2, %rsi
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	leaq	0x1c0(%rsp), %rdi
               	addq	%rdx, %rdi
               	leaq	(%rax,%rcx), %rdx
               	xorl	%ecx, %ecx
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %r8       # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %r8       # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %r8       # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %r8, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vmovd	%eax, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	vpaddd	%ymm0, %ymm1, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	movl	$0x14, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	movl	$0x5f5e103, %r11d       # imm = 0x5F5E103
               	vmovd	%r11d, %xmm3
               	vpbroadcastd	%xmm3, %ymm3
               	vpsubd	%ymm2, %ymm0, %ymm4
               	vpmulld	%ymm3, %ymm4, %ymm4
               	leaq	(%rdi,%rcx), %rax
               	vmovups	%ymm4, (%rax)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	movq	%rdx, %rax
               	cmpl	$0x24, %eax
               	jge	<addr>
               	leaq	-0x14(%rax), %rdx
               	imulq	$0x5f5e103, %rdx, %rdx  # imm = 0x5F5E103
               	movl	%edx, 0x1c0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x24, %eax
               	jl	<addr>
               	leaq	0x1c0(%rsp), %rbx
               	movq	%rbx, %rdx
               	leaq	0x250(%rsp), %rdi
               	leaq	0x2e0(%rsp), %rsi
               	movl	$0x24, %ecx
               	vzeroupper
               	callq	<addr>
               	movl	$0x0, 0x880(%rsp)
               	jmp	<addr>
               	movslq	0x880(%rsp), %rax
               	movslq	0x1c0(%rsp,%rax,4), %rax
               	movslq	0x880(%rsp), %rdx
               	movl	0x250(%rsp,%rdx,4), %edx
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	addq	%rax, %rcx
               	sarq	$0x2, %rcx
               	nopl	(%rax,%rax)
               	cmpl	%ecx, %edx
               	jne	<addr>
               	movslq	0x880(%rsp), %rdx
               	movl	0x2e0(%rsp,%rdx,4), %edx
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	addq	%rcx, %rax
               	andq	$0x7, %rax
               	subq	%rcx, %rax
               	cmpl	%eax, %edx
               	jne	<addr>
               	movl	0x880(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0x880(%rsp)
               	movl	0x880(%rsp), %eax
               	cmpl	$0x24, %eax
               	jl	<addr>
               	xorl	%edx, %edx
               	movl	$0x19, %eax
               	cmpq	$0x10, %rax
               	jl	<addr>
               	andq	$-0x8, %rax
               	movq	%rax, %rsi
               	shlq	$0x2, %rsi
               	leaq	0x158(%rsp), %rdi
               	leaq	0xf0(%rsp), %r8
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
               	movl	$0xa, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	vpxor	%xmm3, %xmm3, %xmm3
               	vpmulld	%ymm2, %ymm0, %ymm4
               	leaq	(%rdi,%rcx), %r9
               	vmovups	%ymm4, (%r9)
               	leaq	(%r8,%rcx), %r9
               	vmovups	%ymm3, (%r9)
               	vpaddd	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	cmpl	$0x19, %eax
               	jge	<addr>
               	imulq	$0xa, %rax, %rsi
               	movl	%esi, 0x158(%rsp,%rax,4)
               	movl	%edx, 0xf0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x19, %eax
               	jl	<addr>
               	leaq	0xf0(%rsp), %rbx
               	movq	%rbx, %rdi
               	leaq	0x158(%rsp), %rsi
               	movl	$0x15, %edx
               	vzeroupper
               	callq	<addr>
               	movl	$0x0, 0x888(%rsp)
               	jmp	<addr>
               	movslq	0x888(%rsp), %rax
               	movl	0xf0(%rsp,%rax,4), %eax
               	movslq	0x888(%rsp), %rdx
               	movl	0x158(%rsp,%rdx,4), %ecx
               	movl	0x888(%rsp), %edx
               	addq	%rdx, %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	0x888(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0x888(%rsp)
               	movl	0x888(%rsp), %eax
               	cmpl	$0x15, %eax
               	jl	<addr>
               	movabsq	$0x200000000, %rax      # imm = 0x200000000
               	movq	%rax, 0xb0(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movabsq	$0x600000004, %rax      # imm = 0x600000004
               	movq	%rax, 0xb8(%rsp)
               	movq	$0x0, 0x78(%rsp)
               	movabsq	$0xa00000008, %rax      # imm = 0xA00000008
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x0, 0x80(%rsp)
               	movabsq	$0xe0000000c, %rax      # imm = 0xE0000000C
               	movq	%rax, 0xc8(%rsp)
               	movq	$0x0, 0x88(%rsp)
               	movabsq	$0x1200000010, %rax     # imm = 0x1200000010
               	movq	%rax, 0xd0(%rsp)
               	movq	$0x0, 0x90(%rsp)
               	movabsq	$0x1600000014, %rax     # imm = 0x1600000014
               	movq	%rax, 0xd8(%rsp)
               	movq	$0x0, 0x98(%rsp)
               	movabsq	$0x1a00000018, %rax     # imm = 0x1A00000018
               	movq	%rax, 0xe0(%rsp)
               	movq	$0x0, 0xa0(%rsp)
               	movabsq	$0x1e0000001c, %rax     # imm = 0x1E0000001C
               	leaq	0x70(%rsp), %rbx
               	movq	%rax, 0xe8(%rsp)
               	movq	$0x0, 0xa8(%rsp)
               	movq	%rbx, %rdi
               	leaq	0xb0(%rsp), %rsi
               	vzeroupper
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	0x70(%rsp,%rax,4), %ecx
               	movl	0xb0(%rsp,%rax,4), %edx
               	addq	$0x3, %rdx
               	nop
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x550(%rsp), %rbx
               	movq	$0x0, 0x550(%rsp)
               	movq	$0x0, 0x558(%rsp)
               	movq	$0x0, 0x560(%rsp)
               	movq	$0x0, 0x568(%rsp)
               	movq	$0x0, 0x570(%rsp)
               	movq	$0x0, 0x578(%rsp)
               	movq	$0x0, 0x580(%rsp)
               	movq	$0x0, 0x588(%rsp)
               	movq	$0x0, 0x590(%rsp)
               	movq	$0x0, 0x598(%rsp)
               	movq	$0x0, 0x5a0(%rsp)
               	movq	$0x0, 0x5a8(%rsp)
               	movq	$0x0, 0x5b0(%rsp)
               	movq	$0x0, 0x5b8(%rsp)
               	movq	$0x0, 0x5c0(%rsp)
               	movq	$0x0, 0x5c8(%rsp)
               	movq	$0x0, 0x5d0(%rsp)
               	movq	$0x0, 0x5d8(%rsp)
               	movq	$0x0, 0x5e0(%rsp)
               	movq	$0x0, 0x5e8(%rsp)
               	movq	%rbx, %rdi
               	movq	$-0x7ffffff0, %rsi      # imm = 0x80000010
               	vzeroupper
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movl	$0x7, %edx
               	cmpl	$0x20, %eax
               	cmovgeq	%rcx, %rdx
               	movl	0x550(%rsp,%rax,4), %esi
               	cmpl	%edx, %esi
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	vzeroupper
               	callq	<addr>
               	movl	0x50(%rsp), %eax
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	0x6c(%rsp), %eax
               	cmpl	$0x8, %eax
               	je	<addr>
               	movl	$0x46, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movl	$0x0, 0x20(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	vzeroupper
               	callq	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x50, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	xorl	%edx, %edx
               	movl	%edx, 0x28(%rsp)
               	movl	%edx, 0x30(%rsp)
               	leaq	0x28(%rsp), %rdi
               	leaq	0x30(%rsp), %rsi
               	vzeroupper
               	callq	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x51, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	leaq	0x40(%rsp), %rsi
               	vxorps	%ymm14, %ymm14, %ymm14
               	vmovups	%xmm14, (%rsi)
               	movl	$0x0, 0x38(%rsp)
               	leaq	0x8(%rsi), %rdi
               	leaq	0x38(%rsp), %rdx
               	vzeroupper
               	callq	<addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	movl	0x38(%rsp), %eax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x52, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movl	$0xc0, %ecx
               	leaq	<rip>, %rdx # <addr>
               	leaq	0x7b0(%rsp), %rsi
               	xorl	%eax, %eax
               	movabsq	$0x100000000, %r11      # imm = 0x100000000
               	vmovq	%r11, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	movabsq	$0x300000002, %rdi      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rdi      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rdi      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %r11d
               	vmovd	%r11d, %xmm2
               	vpbroadcastd	%xmm2, %ymm2
               	movl	$0x5, %r11d
               	vmovd	%r11d, %xmm3
               	vpbroadcastd	%xmm3, %ymm3
               	vpmulld	%ymm3, %ymm0, %ymm1
               	leaq	(%rdx,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	leaq	(%rsi,%rax), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddd	%ymm2, %ymm0, %ymm0
               	addq	$0x20, %rax
               	nopl	(%rax)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	callq	<addr>
               	movl	$0x0, 0x890(%rsp)
               	jmp	<addr>
               	movl	0x890(%rsp), %ecx
               	addq	$0x2, %rcx
               	movslq	%ecx, %rcx
               	movslq	0x890(%rsp), %rdx
               	movl	0x7b0(%rsp,%rdx,4), %edx
               	incq	%rdx
               	movl	%edx, 0x7b0(%rsp,%rcx,4)
               	movl	0x890(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0x890(%rsp)
               	movl	0x890(%rsp), %eax
               	nopl	(%rax)
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rcx,%rax,4), %edx
               	movl	0x7b0(%rsp,%rax,4), %esi
               	nopl	(%rax,%rax)
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x30, %eax
               	jl	<addr>
               	vzeroupper
               	callq	<addr>
               	movl	$0x0, 0x898(%rsp)
               	jmp	<addr>
               	movl	0x898(%rsp), %ecx
               	addq	$0x4, %rcx
               	movslq	%ecx, %rcx
               	movslq	0x898(%rsp), %rdx
               	movl	0x7b0(%rsp,%rdx,4), %edx
               	addq	$0x3, %rdx
               	movl	%edx, 0x7b0(%rsp,%rcx,4)
               	movl	0x898(%rsp), %eax
               	incq	%rax
               	movl	%eax, 0x898(%rsp)
               	movl	0x898(%rsp), %eax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rcx,%rax,4), %edx
               	movl	0x7b0(%rsp,%rax,4), %esi
               	nopl	(%rax)
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x30, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movl	$0x5b, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movl	$0x5a, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movl	$0x3c, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movl	$0x32, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movl	$0x28, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x1e, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movl	$0x14, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%r12
               	vzeroupper
               	addq	$0x898, %rsp            # imm = 0x898
               	retq
