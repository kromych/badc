
loop_invariant_loads_beside_stores.x64:	file format elf64-x86-64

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

<pull>:
               	leaq	<rip>, %rax # <addr>
               	movups	(%rax), %xmm2
               	vsubpd	0x38(%rax), %xmm2, %xmm0
               	vmovapd	%xmm0, %xmm6
               	vpermilpd	$0x1, %xmm0, %xmm7 # xmm7 = xmm0[1,0]
               	movsd	<rip>, %xmm3 # <addr>
               	vsubsd	<rip>, %xmm3, %xmm5 # <addr>
               	movups	0x18(%rax), %xmm1
               	movsd	<rip>, %xmm4 # <addr>
               	vmovddup	%xmm4, %xmm8            # xmm8 = xmm4[0,0]
               	vfnmadd231pd	%xmm8, %xmm0, %xmm1 # xmm1 = -(xmm0 * xmm8) + xmm1
               	vfnmadd213sd	<rip>, %xmm5, %xmm4 # xmm4 = -(xmm5 * xmm4) + mem
                                                # <addr>
               	movsd	<rip>, %xmm8 # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vfmadd213sd	%xmm8, %xmm0, %xmm6 # xmm6 = (xmm0 * xmm6) + xmm8
               	movsd	%xmm6, <rip> # <addr>
               	movapd	%xmm7, %xmm6
               	vfmadd213sd	<rip>, %xmm0, %xmm6 # xmm6 = (xmm0 * xmm6) + mem
                                                # <addr>
               	movsd	%xmm6, <rip> # <addr>
               	vfmadd213sd	<rip>, %xmm0, %xmm5 # xmm5 = (xmm0 * xmm5) + mem
                                                # <addr>
               	movsd	%xmm5, <rip> # <addr>
               	vsubpd	0x70(%rax), %xmm2, %xmm5
               	vmovapd	%xmm5, %xmm8
               	vpermilpd	$0x1, %xmm5, %xmm9 # xmm9 = xmm5[1,0]
               	vsubsd	<rip>, %xmm3, %xmm6 # <addr>
               	movsd	<rip>, %xmm7 # <addr>
               	vmovddup	%xmm7, %xmm10           # xmm10 = xmm7[0,0]
               	vfnmadd231pd	%xmm10, %xmm5, %xmm1 # xmm1 = -(xmm5 * xmm10) + xmm1
               	vfnmadd231sd	%xmm7, %xmm6, %xmm4 # xmm4 = -(xmm6 * xmm7) + xmm4
               	movapd	%xmm8, %xmm5
               	vfmadd213sd	<rip>, %xmm0, %xmm5 # xmm5 = (xmm0 * xmm5) + mem
                                                # <addr>
               	movsd	%xmm5, <rip> # <addr>
               	movapd	%xmm9, %xmm5
               	vfmadd213sd	<rip>, %xmm0, %xmm5 # xmm5 = (xmm0 * xmm5) + mem
                                                # <addr>
               	movsd	%xmm5, <rip> # <addr>
               	vfmadd213sd	<rip>, %xmm6, %xmm0 # xmm0 = (xmm6 * xmm0) + mem
                                                # <addr>
               	movsd	%xmm0, <rip> # <addr>
               	vsubpd	0xa8(%rax), %xmm2, %xmm0
               	vmovapd	%xmm0, %xmm7
               	vpermilpd	$0x1, %xmm0, %xmm8 # xmm8 = xmm0[1,0]
               	vsubsd	<rip>, %xmm3, %xmm6 # <addr>
               	movsd	<rip>, %xmm5 # <addr>
               	vmovddup	%xmm5, %xmm9            # xmm9 = xmm5[0,0]
               	vfnmadd231pd	%xmm9, %xmm0, %xmm1 # xmm1 = -(xmm0 * xmm9) + xmm1
               	vfnmadd231sd	%xmm5, %xmm6, %xmm4 # xmm4 = -(xmm6 * xmm5) + xmm4
               	movsd	<rip>, %xmm5 # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vfmadd231sd	%xmm0, %xmm7, %xmm5 # xmm5 = (xmm7 * xmm0) + xmm5
               	movapd	%xmm8, %xmm7
               	vfmadd213sd	<rip>, %xmm0, %xmm7 # xmm7 = (xmm0 * xmm7) + mem
                                                # <addr>
               	movsd	%xmm7, <rip> # <addr>
               	vfmadd213sd	<rip>, %xmm0, %xmm6 # xmm6 = (xmm0 * xmm6) + mem
                                                # <addr>
               	movsd	%xmm6, <rip> # <addr>
               	vsubpd	0xe0(%rax), %xmm2, %xmm2
               	vmovapd	%xmm2, %xmm7
               	vpermilpd	$0x1, %xmm2, %xmm8 # xmm8 = xmm2[1,0]
               	vsubsd	<rip>, %xmm3, %xmm3 # <addr>
               	movsd	<rip>, %xmm6 # <addr>
               	vmovddup	%xmm6, %xmm9            # xmm9 = xmm6[0,0]
               	vfnmadd231pd	%xmm9, %xmm2, %xmm1 # xmm1 = -(xmm2 * xmm9) + xmm1
               	movups	%xmm1, 0x18(%rax)
               	vfnmadd231sd	%xmm6, %xmm3, %xmm4 # xmm4 = -(xmm3 * xmm6) + xmm4
               	movsd	%xmm4, <rip> # <addr>
               	movapd	%xmm7, %xmm1
               	vfmadd213sd	<rip>, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm1) + mem
                                                # <addr>
               	movsd	%xmm1, <rip> # <addr>
               	movapd	%xmm8, %xmm1
               	vfmadd213sd	<rip>, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm1) + mem
                                                # <addr>
               	movsd	%xmm1, <rip> # <addr>
               	vfmadd213sd	<rip>, %xmm3, %xmm0 # xmm0 = (xmm3 * xmm0) + mem
                                                # <addr>
               	movsd	%xmm0, <rip> # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	vsubsd	<rip>, %xmm1, %xmm8 # <addr>
               	movsd	<rip>, %xmm2 # <addr>
               	vsubsd	<rip>, %xmm2, %xmm9 # <addr>
               	movsd	<rip>, %xmm3 # <addr>
               	vsubsd	<rip>, %xmm3, %xmm10 # <addr>
               	movsd	<rip>, %xmm4 # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vfnmadd231sd	%xmm0, %xmm8, %xmm4 # xmm4 = -(xmm8 * xmm0) + xmm4
               	movapd	%xmm9, %xmm6
               	vfnmadd213sd	<rip>, %xmm0, %xmm6 # xmm6 = -(xmm0 * xmm6) + mem
                                                # <addr>
               	movapd	%xmm0, %xmm7
               	vfnmadd213sd	<rip>, %xmm10, %xmm7 # xmm7 = -(xmm10 * xmm7) + mem
                                                # <addr>
               	movsd	<rip>, %xmm11 # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vfmadd213sd	%xmm11, %xmm0, %xmm8 # xmm8 = (xmm0 * xmm8) + xmm11
               	movsd	%xmm8, <rip> # <addr>
               	movapd	%xmm9, %xmm8
               	vfmadd213sd	<rip>, %xmm0, %xmm8 # xmm8 = (xmm0 * xmm8) + mem
                                                # <addr>
               	movsd	%xmm8, <rip> # <addr>
               	vfmadd213sd	<rip>, %xmm10, %xmm0 # xmm0 = (xmm10 * xmm0) + mem
                                                # <addr>
               	movsd	%xmm0, <rip> # <addr>
               	vsubsd	<rip>, %xmm1, %xmm8 # <addr>
               	vsubsd	<rip>, %xmm2, %xmm9 # <addr>
               	vsubsd	<rip>, %xmm3, %xmm10 # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vfnmadd231sd	%xmm0, %xmm8, %xmm4 # xmm4 = -(xmm8 * xmm0) + xmm4
               	vfnmadd231sd	%xmm0, %xmm9, %xmm6 # xmm6 = -(xmm9 * xmm0) + xmm6
               	vfnmadd231sd	%xmm0, %xmm10, %xmm7 # xmm7 = -(xmm10 * xmm0) + xmm7
               	movsd	<rip>, %xmm0 # <addr>
               	vfmadd231sd	%xmm0, %xmm8, %xmm5 # xmm5 = (xmm8 * xmm0) + xmm5
               	vfmadd213sd	<rip>, %xmm0, %xmm9 # xmm9 = (xmm0 * xmm9) + mem
                                                # <addr>
               	movapd	%xmm10, %xmm11
               	vfmadd213sd	<rip>, %xmm0, %xmm11 # xmm11 = (xmm0 * xmm11) + mem
                                                # <addr>
               	movsd	<rip>, %xmm8 # <addr>
               	vsubsd	%xmm8, %xmm1, %xmm10
               	vsubsd	<rip>, %xmm2, %xmm2 # <addr>
               	vsubsd	<rip>, %xmm3, %xmm3 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	vfnmadd231sd	%xmm1, %xmm10, %xmm4 # xmm4 = -(xmm10 * xmm1) + xmm4
               	movsd	%xmm4, <rip> # <addr>
               	vfnmadd231sd	%xmm1, %xmm2, %xmm6 # xmm6 = -(xmm2 * xmm1) + xmm6
               	movsd	%xmm6, <rip> # <addr>
               	vfnmadd231sd	%xmm1, %xmm3, %xmm7 # xmm7 = -(xmm3 * xmm1) + xmm7
               	movsd	%xmm7, <rip> # <addr>
               	movapd	%xmm10, %xmm1
               	vfmadd213sd	<rip>, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm1) + mem
                                                # <addr>
               	movsd	%xmm1, <rip> # <addr>
               	movapd	%xmm2, %xmm1
               	vfmadd213sd	<rip>, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm1) + mem
                                                # <addr>
               	movsd	%xmm1, <rip> # <addr>
               	vfmadd213sd	<rip>, %xmm3, %xmm0 # xmm0 = (xmm3 * xmm0) + mem
                                                # <addr>
               	movsd	%xmm0, <rip> # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	vsubsd	<rip>, %xmm1, %xmm2 # <addr>
               	movsd	<rip>, %xmm3 # <addr>
               	vsubsd	<rip>, %xmm3, %xmm4 # <addr>
               	movsd	<rip>, %xmm6 # <addr>
               	vsubsd	<rip>, %xmm6, %xmm7 # <addr>
               	movsd	<rip>, %xmm10 # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vfnmadd231sd	%xmm0, %xmm2, %xmm10 # xmm10 = -(xmm2 * xmm0) + xmm10
               	movsd	%xmm10, <rip> # <addr>
               	movapd	%xmm4, %xmm10
               	vfnmadd213sd	<rip>, %xmm0, %xmm10 # xmm10 = -(xmm0 * xmm10) + mem
                                                # <addr>
               	movsd	%xmm10, <rip> # <addr>
               	movapd	%xmm0, %xmm10
               	vfnmadd213sd	<rip>, %xmm7, %xmm10 # xmm10 = -(xmm7 * xmm10) + mem
                                                # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vfmadd231sd	%xmm0, %xmm2, %xmm5 # xmm5 = (xmm2 * xmm0) + xmm5
               	vfmadd231sd	%xmm0, %xmm4, %xmm9 # xmm9 = (xmm4 * xmm0) + xmm9
               	vfmadd231sd	%xmm0, %xmm7, %xmm11 # xmm11 = (xmm7 * xmm0) + xmm11
               	movsd	%xmm11, <rip> # <addr>
               	vsubsd	%xmm8, %xmm1, %xmm2
               	movsd	<rip>, %xmm4 # <addr>
               	subsd	%xmm4, %xmm3
               	movsd	<rip>, %xmm7 # <addr>
               	subsd	%xmm7, %xmm6
               	movsd	<rip>, %xmm1 # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vfnmadd231sd	%xmm0, %xmm2, %xmm1 # xmm1 = -(xmm2 * xmm0) + xmm1
               	movsd	%xmm1, <rip> # <addr>
               	movapd	%xmm3, %xmm1
               	vfnmadd213sd	<rip>, %xmm0, %xmm1 # xmm1 = -(xmm0 * xmm1) + mem
                                                # <addr>
               	movsd	%xmm1, <rip> # <addr>
               	vfnmadd231sd	%xmm0, %xmm6, %xmm10 # xmm10 = -(xmm6 * xmm0) + xmm10
               	movsd	%xmm10, <rip> # <addr>
               	movsd	<rip>, %xmm10 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	vfmadd231sd	%xmm1, %xmm2, %xmm10 # xmm10 = (xmm2 * xmm1) + xmm10
               	movapd	%xmm3, %xmm11
               	vfmadd213sd	<rip>, %xmm1, %xmm11 # xmm11 = (xmm1 * xmm11) + mem
                                                # <addr>
               	vfmadd213sd	<rip>, %xmm1, %xmm6 # xmm6 = (xmm1 * xmm6) + mem
                                                # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	subsd	%xmm8, %xmm1
               	movsd	<rip>, %xmm2 # <addr>
               	subsd	%xmm4, %xmm2
               	movsd	<rip>, %xmm3 # <addr>
               	subsd	%xmm7, %xmm3
               	vfnmadd231sd	%xmm0, %xmm1, %xmm5 # xmm5 = -(xmm1 * xmm0) + xmm5
               	movsd	%xmm5, <rip> # <addr>
               	vfnmadd231sd	%xmm0, %xmm2, %xmm9 # xmm9 = -(xmm2 * xmm0) + xmm9
               	movsd	%xmm9, <rip> # <addr>
               	vfnmadd213sd	<rip>, %xmm3, %xmm0 # xmm0 = -(xmm3 * xmm0) + mem
                                                # <addr>
               	movsd	%xmm0, <rip> # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vfmadd231sd	%xmm0, %xmm1, %xmm10 # xmm10 = (xmm1 * xmm0) + xmm10
               	movsd	%xmm10, <rip> # <addr>
               	vfmadd231sd	%xmm0, %xmm2, %xmm11 # xmm11 = (xmm2 * xmm0) + xmm11
               	movsd	%xmm11, <rip> # <addr>
               	vfmadd231sd	%xmm0, %xmm3, %xmm6 # xmm6 = (xmm3 * xmm0) + xmm6
               	movsd	%xmm6, <rip> # <addr>
               	retq

<next_row>:
               	movslq	%edi, %rdi
               	testl	%edi, %edi
               	jl	<addr>
               	cmpl	$0xe, %edi
               	jle	<addr>
               	movq	$-0x1, %rax
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	addq	0x8(%rdx,%rdi,8), %rcx
               	imull	$0xa, %eax, %r8d
               	movslq	%r8d, %r8
               	movq	%r8, (%rdx,%rax,8)
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<odd_even>:
               	movslq	%edi, %rdi
               	testl	%edi, %edi
               	jl	<addr>
               	cmpl	$0x7, %edi
               	jle	<addr>
               	movq	$-0x1, %rax
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	shlq	%rdi
               	movq	0x8(%rdx,%rdi,8), %rdi
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	addq	%rdi, %rcx
               	movl	%eax, %r8d
               	shll	%r8d
               	movslq	%r8d, %r8
               	movq	%rax, (%rdx,%r8,8)
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<wrapped>:
               	movslq	%edi, %rdi
               	testl	%edi, %edi
               	jl	<addr>
               	cmpl	$0x7, %edi
               	jle	<addr>
               	movq	$-0x1, %rax
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0x38, %rdi, %rdi
               	addq	%rcx, %rdi
               	incq	%rsi
               	imulq	$0x38, %rsi, %rsi
               	addq	%rcx, %rsi
               	movq	%rax, %rcx
               	cmpl	%edx, %eax
               	jge	<addr>
               	addq	0x8(%rdi), %rcx
               	leal	0x64(%rax), %r8d
               	movslq	%r8d, %r8
               	movq	%r8, (%rsi)
               	incl	%eax
               	cmpl	%edx, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<zero_trip>:
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	xorps	%xmm0, %xmm0
               	cmpl	%esi, %eax
               	jge	<addr>
               	vaddsd	0x30(%rdi), %xmm0, %xmm0
               	imulq	$0x38, %rax, %rdx
               	addq	%rcx, %rdx
               	movsd	%xmm0, 0x18(%rdx)
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	cvttsd2si	%xmm0, %rax
               	retq

<through>:
               	xorl	%eax, %eax
               	xorps	%xmm0, %xmm0
               	cmpl	%esi, %eax
               	jge	<addr>
               	vaddsd	<rip>, %xmm0, %xmm0 # <addr>
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	movsd	%xmm1, (%rdi)
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	retq

<local_kept>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	addq	$0x4, %rcx
               	movq	%rcx, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<local_escaped>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rcx
               	leaq	<rip>, %rax # <addr>
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	xorl	%eax, %eax
               	addq	$0x8, %rcx
               	movq	%rcx, (%rdi)
               	movq	%rax, %rcx
               	cmpl	%esi, %eax
               	jge	<addr>
               	addq	0x8(%rsp), %rcx
               	movq	(%rdi), %rdx
               	movq	%rax, (%rdx)
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x38, %rsp
               	callq	<addr>
               	xorl	%eax, %eax
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	incl	%eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x1, %eax
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movl	$0x2, %ecx
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x3, %edx
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x4, %edx
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	<rip>, %xmm1 # <addr>
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rcx, %rdi
               	movl	$0x6, %esi
               	callq	<addr>
               	cmpq	$0x40, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	$0x0, <rip> # <addr>
               	movq	$0x1, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	movl	$0x3, %edi
               	movq	%rdi, <rip> # <addr>
               	movq	$0x4, <rip> # <addr>
               	movq	$0x5, <rip> # <addr>
               	movq	$0x6, <rip> # <addr>
               	movq	$0x7, <rip> # <addr>
               	movl	$0x8, %esi
               	movq	%rsi, <rip> # <addr>
               	movq	$0x9, <rip> # <addr>
               	movq	$0xa, <rip> # <addr>
               	movq	$0xb, <rip> # <addr>
               	movq	$0xc, <rip> # <addr>
               	movq	$0xd, <rip> # <addr>
               	movq	$0xe, <rip> # <addr>
               	movq	$0xf, <rip> # <addr>
               	callq	<addr>
               	cmpq	$0x38, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	$0x9, <rip> # <addr>
               	movl	$0x3, %edi
               	movabsq	$0x6db6db6db6db6db9, %rsi # imm = 0x6DB6DB6DB6DB6DB9
               	movl	$0x4, %edx
               	callq	<addr>
               	cmpq	$0x138, %rax            # imm = 0x138
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	0xa0(%rax), %rdi
               	movsd	<rip>, %xmm0 # <addr>
               	movsd	%xmm0, <rip> # <addr>
               	movl	$0x4, %esi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	cmpq	$0x10, %rax
               	jne	<addr>
               	cmpq	$0x10, 0x28(%rsp)
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x8(%rsp), %rdi
               	movl	$0x4, %esi
               	callq	<addr>
               	cmpq	$0x7, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	%rdx, %rax
               	jmp	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
