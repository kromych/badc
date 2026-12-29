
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
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %rbx
               	shlq	$0x2, %rbx
               	xorl	%r8d, %r8d
               	leaq	(%rsi,%r8), %r9
               	vmovups	(%r9), %ymm0
               	vmovups	0x20(%r9), %ymm1
               	leaq	(%rdx,%r8), %r9
               	vaddps	(%r9), %ymm0, %ymm0
               	vaddps	0x20(%r9), %ymm1, %ymm1
               	leaq	(%rdi,%r8), %r9
               	vmovups	%ymm0, (%r9)
               	vmovups	%ymm1, 0x20(%r9)
               	addq	$0x40, %r8
               	cmpq	%rbx, %r8
               	jne	<addr>
               	vzeroupper
               	cmpl	%ecx, %eax
               	jge	<addr>
               	vmovss	(%rsi,%rax,4), %xmm0
               	vaddss	(%rdx,%rax,4), %xmm0, %xmm0
               	vmovss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%ecx, %eax
               	jl	<addr>
               	popq	%rbx
               	retq

<scale_bias_f64_may_alias>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x8, %edx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rdi,%r9), %r8
               	leaq	(%rsi,%r9), %r10
               	cmpq	%rsi, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	vbroadcastsd	%xmm1, %ymm2
               	vbroadcastsd	%xmm0, %ymm3
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm4
               	vmovups	0x20(%r8), %ymm5
               	vmovaps	%ymm2, %ymm6
               	vfmadd231pd	%ymm3, %ymm4, %ymm6 # ymm6 = (ymm4 * ymm3) + ymm6
               	vmovaps	%ymm2, %ymm4
               	vfmadd231pd	%ymm3, %ymm5, %ymm4 # ymm4 = (ymm5 * ymm3) + ymm4
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm6, (%r8)
               	vmovups	%ymm4, 0x20(%r8)
               	addq	$0x40, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movapd	%xmm0, %xmm2
               	vfmadd132sd	(%rsi,%rax,8), %xmm1, %xmm2 # xmm2 = (xmm2 * mem) + xmm1
               	vmovsd	%xmm2, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<sdiv_pow2_i32>:
               	pushq	%rbx
               	movslq	%ecx, %rcx
               	xorl	%eax, %eax
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rbx
               	shlq	$0x2, %rbx
               	xorl	%r8d, %r8d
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
               	vpand	<rip>, %ymm0, %ymm0
               	vpsubd	%ymm1, %ymm0, %ymm0
               	leaq	(%rsi,%r8), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %r8
               	cmpq	%rbx, %r8
               	jne	<addr>
               	vzeroupper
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
               	addl	%r9d, %r8d
               	andl	$0x7, %r8d
               	subl	%r9d, %r8d
               	movl	%r8d, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%ecx, %eax
               	jl	<addr>
               	popq	%rbx
               	retq

<header_iv_extend>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edx
               	jl	<addr>
               	movq	%rdx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0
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
               	vpaddd	(%rsi,%rcx), %ymm0, %ymm1
               	leaq	(%rdi,%rcx), %r9
               	vmovups	%ymm1, (%r9)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	nopl	(%rax)
               	cmpl	%edx, %eax
               	jge	<addr>
               	movl	%eax, %ecx
               	addl	(%rsi,%rax,4), %ecx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<zext_iv_high_bits>:
               	movl	(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, (%rdi)
               	movl	0x4(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x4(%rdi)
               	movl	0x8(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x8(%rdi)
               	movl	0xc(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0xc(%rdi)
               	movl	0x10(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x10(%rdi)
               	movl	0x14(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x14(%rdi)
               	movl	0x18(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x18(%rdi)
               	movl	0x1c(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x1c(%rdi)
               	movl	0x20(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x20(%rdi)
               	movl	0x24(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x24(%rdi)
               	movl	0x28(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x28(%rdi)
               	movl	0x2c(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x2c(%rdi)
               	movl	0x30(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x30(%rdi)
               	movl	0x34(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x34(%rdi)
               	movl	0x38(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x38(%rdi)
               	movl	0x3c(%rsi), %eax
               	addl	$0x3, %eax
               	movl	%eax, 0x3c(%rdi)
               	retq

<i32_cast_cond_wrap>:
               	movl	$0x7ffffff0, %eax       # imm = 0x7FFFFFF0
               	cmpl	%esi, %eax
               	je	<addr>
               	leaq	-0x7ffffff0(%rax), %rcx
               	movl	$0x7, (%rdi,%rcx,4)
               	incq	%rax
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

<global_overlap_i32>:
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rcx,%rax,4), %edx
               	incl	%edx
               	movl	%edx, 0x8(%rcx,%rax,4)
               	movl	0x4(%rcx,%rax,4), %edx
               	incl	%edx
               	movl	%edx, 0xc(%rcx,%rax,4)
               	leaq	0x4(%rax), %rdx
               	movl	0x8(%rcx,%rax,4), %esi
               	incl	%esi
               	movl	%esi, 0x10(%rcx,%rax,4)
               	movl	0xc(%rcx,%rax,4), %esi
               	incl	%esi
               	movl	%esi, 0x14(%rcx,%rax,4)
               	movq	%rdx, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	retq

<global_step4_i32>:
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rcx
               	movups	(%rcx), %xmm0
               	vpaddd	<rip>, %xmm0, %xmm0
               	movups	%xmm0, 0x10(%rcx)
               	addq	$0x10, %rax
               	cmpq	$0x80, %rax
               	jne	<addr>
               	retq

<scratch_flip_i32>:
               	subq	$0x88, %rsp
               	xorl	%eax, %eax
               	leal	-0x1(%rdi), %ecx
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	%ecx, %esi
               	subl	%eax, %esi
               	movl	%esi, 0x40(%rsp,%rax,4)
               	incq	%rax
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
               	leal	-0x1(%rdi), %edx
               	movslq	%edx, %rdx
               	movl	(%rsp,%rdx,4), %eax
               	movl	%eax, 0x40(%rsp)
               	addl	%ecx, %eax
               	addq	$0x88, %rsp
               	retq

<main>:
               	subq	$0x878, %rsp            # imm = 0x878
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%eax, %eax
               	leaq	0x3f0(%rsp), %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x3f0(%rsp,%rax,4)
               	leaq	0x490(%rsp), %rdx
               	movq	%rax, %rsi
               	andq	$0x3, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x490(%rsp,%rax,4)
               	leaq	0x1(%rax), %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x3f4(%rsp,%rax,4)
               	andq	$0x3, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x494(%rsp,%rax,4)
               	leaq	0x2(%rax), %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x3f8(%rsp,%rax,4)
               	andq	$0x3, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x498(%rsp,%rax,4)
               	leaq	0x3(%rax), %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	vmulss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x3fc(%rsp,%rax,4)
               	andq	$0x3, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	vaddss	<rip>, %xmm0, %xmm0
               	vmovss	%xmm0, 0x49c(%rsp,%rax,4)
               	addq	$0x4, %rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	0x830(%rsp), %rax
               	leaq	<rip>, %rcx
               	vmovups	(%rcx), %xmm14
               	vmovups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	movl	0x18(%rcx), %r10d
               	movl	%r10d, 0x18(%rax)
               	xorl	%ebp, %ebp
               	vzeroupper
               	movl	0x830(%rsp,%rbp,4), %ebx
               	leaq	0x350(%rsp), %rcx
               	xorl	%eax, %eax
               	vmovss	<rip>, %xmm0
               	vbroadcastss	%xmm0, %ymm0
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rbx, %rcx
               	leaq	0x350(%rsp), %rdi
               	leaq	0x3f0(%rsp), %rsi
               	leaq	0x490(%rsp), %rdx
               	callq	<addr>
               	movl	$0x0, 0x850(%rsp)
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	movl	0x850(%rsp), %eax
               	cmpl	%ebx, %eax
               	jge	<addr>
               	leaq	%cs:0x3f0(%rsp), %rax
               	movslq	%cs:0x850(%rsp), %rcx
               	vmovss	0x3f0(%rsp,%rcx,4), %xmm0
               	leaq	0x490(%rsp), %rax
               	movslq	0x850(%rsp), %rcx
               	vaddss	0x490(%rsp,%rcx,4), %xmm0, %xmm0
               	leaq	0x350(%rsp), %rax
               	movslq	0x850(%rsp), %rcx
               	vmovss	0x350(%rsp,%rcx,4), %xmm1
               	ucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	jmp	<addr>
               	movl	$0xc2c60000, %r11d      # imm = 0xC2C60000
               	vmovq	%r11, %xmm0
               	jmp	<addr>
               	movl	0x850(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x850(%rsp)
               	movl	0x850(%rsp), %eax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	incq	%rbp
               	cmpl	$0x7, %ebp
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	0x5d0(%rsp), %rcx
               	leaq	0x1(%rax), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	vmovsd	%xmm0, 0x5d0(%rsp,%rax,8)
               	leaq	0x710(%rsp), %rdx
               	vmovsd	%xmm0, 0x710(%rsp,%rax,8)
               	leaq	0x2(%rax), %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	vmovsd	%xmm0, 0x5d8(%rsp,%rax,8)
               	vmovsd	%xmm0, 0x718(%rsp,%rax,8)
               	leaq	0x3(%rax), %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	vmovsd	%xmm0, 0x5e0(%rsp,%rax,8)
               	vmovsd	%xmm0, 0x720(%rsp,%rax,8)
               	leaq	0x4(%rax), %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	vmovsd	%xmm0, 0x5e8(%rsp,%rax,8)
               	vmovsd	%xmm0, 0x728(%rsp,%rax,8)
               	movq	%rsi, %rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	0x5d0(%rsp), %rbx
               	leaq	0x8(%rbx), %rdi
               	vmovsd	<rip>, %xmm0
               	vmovsd	<rip>, %xmm1
               	movq	%rbx, %rsi
               	movl	$0x23, %edx
               	callq	<addr>
               	vmovsd	<rip>, %xmm0
               	vmovsd	<rip>, %xmm1
               	movl	$0x0, 0x858(%rsp)
               	jmp	<addr>
               	leaq	0x710(%rsp), %rax
               	movl	0x858(%rsp), %ecx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movslq	0x858(%rsp), %rdx
               	movapd	%xmm0, %xmm2
               	vfmadd132sd	0x710(%rsp,%rdx,8), %xmm1, %xmm2 # xmm2 = (xmm2 * mem) + xmm1
               	vmovsd	%xmm2, 0x710(%rsp,%rcx,8)
               	movl	0x858(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x858(%rsp)
               	movl	0x858(%rsp), %eax
               	cmpl	$0x23, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	vmovq	0x5d0(%rsp,%rax,8), %xmm0
               	vmovq	0x710(%rsp,%rax,8), %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	0x1a0(%rsp), %rdx
               	movabsq	$-0x7fffffff80000001, %rax # imm = 0x800000007FFFFFFF
               	movq	%rax, 0x1a0(%rsp)
               	movabsq	$-0x40000002bffffffd, %rax # imm = 0xBFFFFFFD40000003
               	movq	%rax, 0x1a8(%rsp)
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	movq	%rax, 0x1b0(%rsp)
               	movabsq	$-0x6ffffffff, %rax     # imm = 0xFFFFFFF900000001
               	movq	%rax, 0x1b8(%rsp)
               	leaq	0x20(%rdx), %rsi
               	movl	$0x20, %eax
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0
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
               	vpaddd	<rip>, %ymm0, %ymm0
               	vpsubd	<rip>, %ymm0, %ymm1
               	vpmulld	<rip>, %ymm1, %ymm1
               	leaq	(%rsi,%rcx), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x60, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x24, %eax
               	jge	<addr>
               	leal	-0x14(%rax), %ecx
               	imull	$0x5f5e103, %ecx, %ecx  # imm = 0x5F5E103
               	movl	%ecx, 0x1a0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x24, %eax
               	jl	<addr>
               	leaq	0x2c0(%rsp), %rbx
               	movq	%rbx, %rsi
               	leaq	0x230(%rsp), %rdi
               	leaq	0x1a0(%rsp), %rdx
               	movl	$0x24, %ecx
               	callq	<addr>
               	movl	$0x0, 0x860(%rsp)
               	jmp	<addr>
               	movslq	0x860(%rsp), %rcx
               	movslq	0x1a0(%rsp,%rcx,4), %rax
               	movslq	0x860(%rsp), %rdx
               	movl	0x230(%rsp,%rdx,4), %edx
               	movq	%rax, %rcx
               	shrq	$0x3e, %rcx
               	addq	%rax, %rcx
               	sarq	$0x2, %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	movslq	0x860(%rsp), %rcx
               	movl	0x2c0(%rsp,%rcx,4), %edx
               	movq	%rax, %rcx
               	shrq	$0x3d, %rcx
               	addl	%ecx, %eax
               	andl	$0x7, %eax
               	subl	%ecx, %eax
               	cmpl	%eax, %edx
               	jne	<addr>
               	movl	0x860(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x860(%rsp)
               	movl	0x860(%rsp), %eax
               	cmpl	$0x24, %eax
               	jl	<addr>
               	movl	$0x18, %eax
               	leaq	0x138(%rsp), %rdx
               	leaq	0xd0(%rsp), %rsi
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0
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
               	vpxor	%xmm1, %xmm1, %xmm1
               	vpmulld	<rip>, %ymm0, %ymm2
               	leaq	(%rdx,%rcx), %rdi
               	vmovups	%ymm2, (%rdi)
               	leaq	(%rsi,%rcx), %rdi
               	vmovups	%ymm1, (%rdi)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	$0x60, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x19, %eax
               	jge	<addr>
               	imull	$0xa, %eax, %edx
               	movl	%edx, 0x138(%rsp,%rax,4)
               	movl	$0x0, 0xd0(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x19, %eax
               	jl	<addr>
               	leaq	0x138(%rsp), %rbx
               	movq	%rbx, %rsi
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x15, %edx
               	callq	<addr>
               	movl	$0x0, 0x868(%rsp)
               	jmp	<addr>
               	movslq	0x868(%rsp), %rcx
               	movl	0xd0(%rsp,%rcx,4), %eax
               	movslq	0x868(%rsp), %rcx
               	movl	0x138(%rsp,%rcx,4), %ecx
               	movl	0x868(%rsp), %edx
               	addl	%edx, %ecx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	0x868(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x868(%rsp)
               	movl	0x868(%rsp), %eax
               	cmpl	$0x15, %eax
               	jl	<addr>
               	leaq	0x90(%rsp), %rbx
               	movabsq	$0x200000000, %rax      # imm = 0x200000000
               	movq	%rax, 0x90(%rsp)
               	movq	$0x0, 0x50(%rsp)
               	movabsq	$0x600000004, %rax      # imm = 0x600000004
               	movq	%rax, 0x98(%rsp)
               	movq	$0x0, 0x58(%rsp)
               	movabsq	$0xa00000008, %rax      # imm = 0xA00000008
               	movq	%rax, 0xa0(%rsp)
               	movq	$0x0, 0x60(%rsp)
               	movabsq	$0xe0000000c, %rax      # imm = 0xE0000000C
               	movq	%rax, 0xa8(%rsp)
               	movq	$0x0, 0x68(%rsp)
               	movabsq	$0x1200000010, %rax     # imm = 0x1200000010
               	movq	%rax, 0xb0(%rsp)
               	movq	$0x0, 0x70(%rsp)
               	movabsq	$0x1600000014, %rax     # imm = 0x1600000014
               	movq	%rax, 0xb8(%rsp)
               	movq	$0x0, 0x78(%rsp)
               	movabsq	$0x1a00000018, %rax     # imm = 0x1A00000018
               	movq	%rax, 0xc0(%rsp)
               	movq	$0x0, 0x80(%rsp)
               	movabsq	$0x1e0000001c, %rax     # imm = 0x1E0000001C
               	movq	%rax, 0xc8(%rsp)
               	movq	$0x0, 0x88(%rsp)
               	movq	%rbx, %rsi
               	leaq	0x50(%rsp), %rdi
               	callq	<addr>
               	xorl	%eax, %eax
               	movl	0x50(%rsp,%rax,4), %ecx
               	movl	0x90(%rsp,%rax,4), %edx
               	addl	$0x3, %edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	leaq	0x530(%rsp), %rbx
               	movq	$0x0, 0x530(%rsp)
               	movq	$0x0, 0x538(%rsp)
               	movq	$0x0, 0x540(%rsp)
               	movq	$0x0, 0x548(%rsp)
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
               	movq	%rbx, %rdi
               	movq	$-0x7ffffff0, %rsi      # imm = 0x80000010
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movl	$0x7, %edx
               	cmpl	$0x20, %eax
               	cmovgeq	%rcx, %rdx
               	cmpl	%edx, 0x530(%rsp,%rax,4)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	0x30(%rsp), %rdi
               	leaq	<rip>, %rax
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	movabsq	$0x100000000, %rsi      # imm = 0x100000000
               	callq	<addr>
               	cmpl	$0x1, 0x30(%rsp)
               	jne	<addr>
               	cmpl	$0x8, 0x4c(%rsp)
               	je	<addr>
               	movl	$0x46, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	movl	$0x0, 0x18(%rsp)
               	leaq	0x18(%rsp), %rdi
               	leaq	0x18(%rsp), %rsi
               	callq	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x50, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	xorl	%edx, %edx
               	movl	%edx, 0x20(%rsp)
               	movl	%edx, 0x28(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x28(%rsp), %rsi
               	callq	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x51, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x790(%rsp), %rdx
               	xorl	%eax, %eax
               	vpbroadcastq	<rip>, %ymm0
               	movabsq	$0x300000002, %rsi      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rsi      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rsi      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpmulld	<rip>, %ymm0, %ymm1
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0xc0, %rax
               	jne	<addr>
               	vzeroupper
               	callq	<addr>
               	movl	$0x0, 0x870(%rsp)
               	jmp	<addr>
               	movl	0x870(%rsp), %ecx
               	addl	$0x2, %ecx
               	movslq	%ecx, %rcx
               	movslq	0x870(%rsp), %rdx
               	movl	0x790(%rsp,%rdx,4), %edx
               	incl	%edx
               	movl	%edx, 0x790(%rsp,%rcx,4)
               	movl	0x870(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x870(%rsp)
               	movl	0x870(%rsp), %eax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rcx,%rax,4), %edx
               	nopw	%cs:(%rax,%rax)
               	cmpl	0x790(%rsp,%rax,4), %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x30, %eax
               	jl	<addr>
               	callq	<addr>
               	movl	$0x0, 0x878(%rsp)
               	jmp	<addr>
               	movl	0x878(%rsp), %ecx
               	addl	$0x4, %ecx
               	movslq	%ecx, %rcx
               	movslq	0x878(%rsp), %rdx
               	movl	0x790(%rsp,%rdx,4), %edx
               	addl	$0x3, %edx
               	movl	%edx, 0x790(%rsp,%rcx,4)
               	movl	0x878(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x878(%rsp)
               	movl	0x878(%rsp), %eax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rcx,%rax,4), %edx
               	cmpl	0x790(%rsp,%rax,4), %edx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x30, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	movl	$0x5b, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	movl	$0x5a, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	movl	$0x3c, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	movl	$0x32, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	movl	$0x28, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	movl	$0x1e, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	movl	$0x14, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x878, %rsp            # imm = 0x878
               	retq
