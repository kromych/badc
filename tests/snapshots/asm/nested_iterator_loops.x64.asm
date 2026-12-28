
nested_iterator_loops.x64:	file format elf64-x86-64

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

<main>:
               	subq	$0x18, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebp, %ebp
               	movq	%rbp, <rip> # <addr>
               	movq	<rip>, %r10 # <addr>
               	xorl	%edx, %edx
               	movq	$-0x1, %rdi
               	leaq	0x2(%r10), %r8
               	movq	%rdx, %rcx
               	cmpq	%r10, %rdx
               	jge	<addr>
               	leaq	0x1(%rdx), %rbx
               	movq	%rdx, %rax
               	cmpq	%r8, %rax
               	jge	<addr>
               	leaq	0x1(%rax), %rdi
               	leaq	(%rcx,%rcx,2), %rcx
               	movq	%rax, %r9
               	imulq	%rdx, %r9
               	addq	%r9, %rcx
               	xchgq	%rdi, %rax
               	cmpq	%r8, %rax
               	jl	<addr>
               	addq	%rdi, %rax
               	addq	%rax, %rcx
               	movq	%rbx, %rdx
               	cmpq	%r10, %rdx
               	jl	<addr>
               	imulq	$0x7, %rcx, %rax
               	leaq	(%rax,%rdx), %r10
               	xorl	%edx, %edx
               	leaq	0x2(%rbp), %r8
               	movq	$-0x1, %rdi
               	movq	%rdx, %rcx
               	cmpq	%rbp, %rdx
               	jge	<addr>
               	movq	%rdx, %rax
               	cmpq	%r8, %rax
               	jge	<addr>
               	leaq	(%rcx,%rcx,2), %rcx
               	movq	%rax, %rdi
               	imulq	%rdx, %rdi
               	addq	%rdi, %rcx
               	leaq	0x1(%rax), %rdi
               	xchgq	%rdi, %rax
               	cmpq	%r8, %rax
               	jl	<addr>
               	leaq	(%r8,%rdi), %rax
               	addq	%rax, %rcx
               	incq	%rdx
               	cmpq	%rbp, %rdx
               	jl	<addr>
               	imulq	$0x7, %rcx, %rax
               	addq	%rbp, %rax
               	cmpq	%rax, %r10
               	jne	<addr>
               	movq	<rip>, %rbx # <addr>
               	xorl	%r8d, %r8d
               	movq	%r8, %r9
               	movq	%r8, %rdi
               	cmpq	%rbx, %rdi
               	jl	<addr>
               	xorl	%eax, %eax
               	nopl	(%rax,%rax)
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	xorl	%ecx, %ecx
               	cmpq	%r11, %rcx
               	jl	<addr>
               	xorl	%edx, %edx
               	testl	%edx, %edx
               	je	<addr>
               	nop
               	cmpl	$0x1, %edx
               	jne	<addr>
               	xorq	%rsi, %r9
               	cmpq	%r11, %rcx
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0x7, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	imulq	%r8, %rax
               	addq	%r11, %rax
               	addq	%rax, %r9
               	cmpq	%r11, %rcx
               	jge	<addr>
               	leaq	%cs:0x1(%rcx), %rsi
               	movabsq	$0x5555555555555556, %r10 # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%r10
               	leal	(%rdx,%rdx,2), %eax
               	movl	%ecx, %edx
               	subl	%eax, %edx
               	movl	$0x1, %eax
               	movl	$0x2, %r10d
               	cmpl	$0x1, %edx
               	movq	%r10, %rdx
               	cmoveq	%rax, %rdx
               	xchgq	%rsi, %rcx
               	testl	%edx, %edx
               	jne	<addr>
               	leaq	(%r9,%r9,4), %rax
               	addq	%rdx, %rax
               	leaq	(%rax,%rcx), %r9
               	cmpq	%rbx, %rdi
               	jge	<addr>
               	leaq	0x1(%rdi), %rcx
               	movabsq	$0x5555555555555556, %r10 # imm = 0x5555555555555556
               	movq	%rdi, %rax
               	mulq	%r10
               	leal	(%rdx,%rdx,2), %eax
               	movl	%edi, %edx
               	subl	%eax, %edx
               	movl	$0x1, %eax
               	movl	$0x2, %r10d
               	cmpl	$0x1, %edx
               	cmovneq	%r10, %rax
               	movq	%rdi, %r11
               	movq	%rcx, %rdi
               	testl	%eax, %eax
               	jne	<addr>
               	incq	%r8
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %r8d
               	jl	<addr>
               	xorl	%ebx, %ebx
               	movq	%rbx, %rdi
               	movq	%rbx, %r10
               	jmp	<addr>
               	incq	%r10
               	nopw	(%rax,%rax)
               	cmpq	%rbp, %r10
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rcx # imm = 0x5555555555555556
               	movq	%r10, %rax
               	mulq	%rcx
               	leal	(%rdx,%rdx,2), %eax
               	movl	%r10d, %ecx
               	subl	%eax, %ecx
               	cmpl	$0x1, %ecx
               	je	<addr>
               	xorl	%r8d, %r8d
               	movq	%r8, %rcx
               	jmp	<addr>
               	incq	%rcx
               	cmpq	%r10, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rax # imm = 0x5555555555555556
               	movq	%r10, %cs:0x18(%rsp)
               	movq	%rax, %r10
               	movq	%rcx, %rax
               	mulq	%r10
               	leal	(%rdx,%rdx,2), %eax
               	movl	%ecx, %edx
               	subl	%eax, %edx
               	cmpl	$0x1, %edx
               	movq	0x18(%rsp), %r10
               	jne	<addr>
               	xorl	%eax, %eax
               	cmpq	$0x7, %rcx
               	cmoveq	%rax, %r8
               	xorq	%rcx, %rdi
               	jmp	<addr>
               	cmpq	$0x7, %rcx
               	je	<addr>
               	movq	%rcx, %rax
               	imulq	%rbx, %rax
               	addq	%r10, %rax
               	addq	%rax, %rdi
               	jmp	<addr>
               	movl	$0x1, %r8d
               	leaq	(%rdi,%rdi,4), %rax
               	movl	$0x3, %edx
               	xorl	%edi, %edi
               	testq	%r8, %r8
               	cmoveq	%rdi, %rdx
               	addq	%rdx, %rax
               	leaq	(%rax,%rcx), %rdi
               	jmp	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0x4, %ebx
               	jl	<addr>
               	cmpq	%rdi, %r9
               	jne	<addr>
               	movq	<rip>, %r8 # <addr>
               	xorl	%edi, %edi
               	movq	%rdi, %rcx
               	cmpq	%r8, %rdi
               	jge	<addr>
               	testb	$0x1, %dil
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x5, %rax
               	jge	<addr>
               	leaq	(%rcx,%rcx,2), %rcx
               	addq	%rax, %rcx
               	incq	%rax
               	cmpq	$0x5, %rax
               	jl	<addr>
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	addq	%rax, %rcx
               	incq	%rdi
               	cmpq	%r8, %rdi
               	jl	<addr>
               	xorl	%r9d, %r9d
               	movq	%r9, %rdx
               	cmpq	%rbp, %r9
               	jge	<addr>
               	xorl	%edi, %edi
               	testb	$0x1, %r9b
               	cmovneq	%rbp, %rdi
               	movq	%rdi, %rax
               	cmpl	$0x5, %eax
               	jge	<addr>
               	leaq	(%rdx,%rdx,2), %rdx
               	addq	%rax, %rdx
               	incq	%rax
               	cmpl	$0x5, %eax
               	jl	<addr>
               	movl	$0x5, %eax
               	cmpl	$0x5, %edi
               	cmovgeq	%rdi, %rax
               	addq	%rax, %rdx
               	incq	%r9
               	cmpq	%rbp, %r9
               	jl	<addr>
               	nopl	(%rax)
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	incq	%rbp
               	cmpl	$0xc, %ebp
               	jl	<addr>
               	movq	$0xb, <rip> # <addr>
               	movq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	imulq	$0x60, %rax, %r8
               	leaq	(%rcx,%r8), %rdx
               	imulq	$0x7, %rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx)
               	leaq	0x5(%rsi), %r9
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%r9, %xmm0
               	movsd	%xmm0, 0x8(%rdx)
               	addq	$0xa, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, 0x10(%rdx)
               	leaq	(%rcx,%r8), %rsi
               	imulq	$0x7, %rax, %rdx
               	leaq	0xf(%rdx), %r8
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%r8, %xmm0
               	movsd	%xmm0, 0x18(%rsi)
               	imulq	$0x60, %rax, %rsi
               	addq	%rcx, %rsi
               	leaq	0x14(%rdx), %r8
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%r8, %xmm0
               	movsd	%xmm0, 0x20(%rsi)
               	leaq	0x19(%rdx), %r8
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%r8, %xmm0
               	movsd	%xmm0, 0x28(%rsi)
               	addq	$0x1e, %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	movsd	%xmm0, 0x30(%rsi)
               	imulq	$0x60, %rax, %r8
               	leaq	(%rcx,%r8), %rdx
               	imulq	$0x7, %rax, %rsi
               	leaq	0x23(%rsi), %r9
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%r9, %xmm0
               	movsd	%xmm0, 0x38(%rdx)
               	leaq	0x28(%rsi), %r9
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%r9, %xmm0
               	movsd	%xmm0, 0x40(%rdx)
               	addq	$0x2d, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, 0x48(%rdx)
               	leaq	(%rcx,%r8), %rsi
               	imulq	$0x7, %rax, %rdx
               	leaq	0x32(%rdx), %r8
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%r8, %xmm0
               	movsd	%xmm0, 0x50(%rsi)
               	imulq	$0x60, %rax, %rsi
               	addq	%rcx, %rsi
               	addq	$0x37, %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	movsd	%xmm0, 0x58(%rsi)
               	incq	%rax
               	cmpl	$0xc, %eax
               	jl	<addr>
               	movl	$0x1, %r9d
               	leaq	<rip>, %rbp # <addr>
               	leaq	<rip>, %rdx # <addr>
               	cmpq	%rdi, %r9
               	jge	<addr>
               	leaq	0x1(%r9), %rbx
               	movl	$0x1, %eax
               	imulq	$0x60, %r9, %rcx
               	leaq	(%rbp,%rcx), %r8
               	addq	%rdx, %rcx
               	leaq	-0x1(%r9), %rsi
               	imulq	$0x60, %rsi, %rsi
               	leaq	(%rdx,%rsi), %r9
               	imulq	$0x60, %rbx, %r10
               	cmpq	%rdi, %rax
               	jge	<addr>
               	leaq	0x1(%rax), %rsi
               	vmovq	-0x8(%rcx,%rax,8), %xmm0
               	vaddsd	0x8(%rcx,%rax,8), %xmm0, %xmm0
               	vmovq	(%r9,%rax,8), %xmm1
               	leaq	(%rdx,%r10), %r11
               	vfmadd231sd	(%r11,%rax,8), %xmm1, %xmm0 # xmm0 = (xmm1 * mem) + xmm0
               	movsd	%xmm0, (%r8,%rax,8)
               	movq	%rsi, %rax
               	cmpq	%rdi, %rax
               	jl	<addr>
               	movq	%rbx, %r9
               	cmpq	%rdi, %r9
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	xorps	%xmm1, %xmm1
               	imulq	$0x60, %rax, %rdi
               	leaq	(%rcx,%rdi), %rdx
               	movsd	(%rdx), %xmm0
               	imulq	$0xc, %rax, %rsi
               	leaq	0x1(%rsi), %r8
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%r8, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	movsd	0x8(%rdx), %xmm0
               	incq	%r8
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%r8, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	movsd	0x10(%rdx), %xmm0
               	leaq	0x2(%rsi), %rdx
               	incq	%rdx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rdx, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	leaq	(%rcx,%rdi), %rdx
               	movsd	0x18(%rdx), %xmm0
               	leaq	0x3(%rsi), %rdx
               	incq	%rdx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rdx, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	imulq	$0x60, %rax, %rdi
               	leaq	(%rcx,%rdi), %rsi
               	movsd	0x20(%rsi), %xmm0
               	imulq	$0xc, %rax, %rdx
               	leaq	0x4(%rdx), %r8
               	incq	%r8
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%r8, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	movsd	0x28(%rsi), %xmm0
               	leaq	0x5(%rdx), %r8
               	incq	%r8
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%r8, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	movsd	0x30(%rsi), %xmm0
               	leaq	0x6(%rdx), %rsi
               	incq	%rsi
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rsi, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	leaq	(%rcx,%rdi), %rsi
               	movsd	0x38(%rsi), %xmm0
               	addq	$0x7, %rdx
               	incq	%rdx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rdx, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	movsd	0x40(%rsi), %xmm0
               	imulq	$0xc, %rax, %rdx
               	leaq	0x8(%rdx), %rsi
               	incq	%rsi
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rsi, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	imulq	$0x60, %rax, %rsi
               	addq	%rcx, %rsi
               	movsd	0x48(%rsi), %xmm0
               	leaq	0x9(%rdx), %rdi
               	incq	%rdi
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rdi, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	movsd	0x50(%rsi), %xmm0
               	leaq	0xa(%rdx), %rdi
               	incq	%rdi
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rdi, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	movsd	0x58(%rsi), %xmm0
               	addq	$0xb, %rdx
               	incq	%rdx
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rdx, %xmm2
               	vfmadd231sd	%xmm2, %xmm0, %xmm1 # xmm1 = (xmm0 * xmm2) + xmm1
               	incq	%rax
               	cmpl	$0xc, %eax
               	jl	<addr>
               	movl	$0x1, %r8d
               	xorps	%xmm0, %xmm0
               	imulq	$0x7, %r8, %rdx
               	imulq	$0xc, %r8, %rsi
               	movl	$0x1, %eax
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rdx, %rcx
               	movq	%rcx, %rdi
               	shlq	%rdi
               	xorps	%xmm2, %xmm2
               	cvtsi2sd	%rdi, %xmm2
               	leaq	-0x7(%rcx), %rdi
               	xorps	%xmm3, %xmm3
               	cvtsi2sd	%rdi, %xmm3
               	addq	$0x7, %rcx
               	xorps	%xmm4, %xmm4
               	cvtsi2sd	%rcx, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	(%rsi,%rax), %rcx
               	incq	%rcx
               	xorps	%xmm3, %xmm3
               	cvtsi2sd	%rcx, %xmm3
               	vfmadd231sd	%xmm3, %xmm2, %xmm0 # xmm0 = (xmm2 * xmm3) + xmm0
               	incq	%rax
               	cmpl	$0xb, %eax
               	jl	<addr>
               	incq	%r8
               	cmpl	$0xb, %r8d
               	jl	<addr>
               	ucomisd	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
