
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
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r14d, %r14d
               	movabsq	$0x5555555555555556, %r11 # imm = 0x5555555555555556
               	movq	%r14, <rip> # <addr>
               	movq	<rip>, %r9 # <addr>
               	xorl	%edx, %edx
               	movq	$-0x1, %rsi
               	leaq	0x2(%r9), %rdi
               	movq	%rdx, %rcx
               	cmpq	%r9, %rdx
               	jge	<addr>
               	leaq	0x1(%rdx), %r10
               	movq	%rdx, %rax
               	cmpq	%rdi, %rax
               	jge	<addr>
               	leaq	(%rcx,%rcx,2), %rcx
               	movq	%rax, %rsi
               	imulq	%rdx, %rsi
               	leaq	0x1(%rax), %r8
               	addq	%rsi, %rcx
               	movq	%rax, %rsi
               	movq	%r8, %rax
               	cmpq	%rdi, %rax
               	jl	<addr>
               	addq	%rsi, %rax
               	addq	%rax, %rcx
               	movq	%r10, %rdx
               	cmpq	%r9, %rdx
               	jl	<addr>
               	imulq	$0x7, %rcx, %rax
               	leaq	(%rax,%rdx), %r9
               	xorl	%edx, %edx
               	leaq	0x2(%r14), %rdi
               	movq	$-0x1, %rsi
               	movq	%rdx, %rcx
               	cmpq	%r14, %rdx
               	jge	<addr>
               	movq	%rdx, %rax
               	cmpq	%rdi, %rax
               	jge	<addr>
               	leaq	(%rcx,%rcx,2), %rcx
               	movq	%rax, %rsi
               	imulq	%rdx, %rsi
               	addq	%rsi, %rcx
               	leaq	0x1(%rax), %rsi
               	xchgq	%rsi, %rax
               	cmpq	%rdi, %rax
               	jl	<addr>
               	leaq	%cs:(%rdi,%rsi), %rax
               	addq	%rax, %rcx
               	incq	%rdx
               	cmpq	%r14, %rdx
               	jl	<addr>
               	imulq	$0x7, %rcx, %rax
               	addq	%r14, %rax
               	cmpq	%rax, %r9
               	jne	<addr>
               	movq	<rip>, %r15 # <addr>
               	xorl	%r10d, %r10d
               	movq	%r10, %rdi
               	movq	%r10, %r8
               	cmpq	%r15, %r8
               	jge	<addr>
               	leaq	0x1(%r8), %rbp
               	movq	%r8, %rax
               	mulq	%r11
               	leal	(%rdx,%rdx,2), %eax
               	movl	%r8d, %ecx
               	subl	%eax, %ecx
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	movq	%rbp, %r8
               	cmpq	%r15, %r8
               	jl	<addr>
               	jmp	<addr>
               	xorl	%r9d, %r9d
               	movq	%r9, %rcx
               	cmpq	%r8, %rcx
               	jl	<addr>
               	movq	%r9, %rdx
               	testl	%edx, %edx
               	je	<addr>
               	cmpl	$0x1, %edx
               	jne	<addr>
               	xorq	%rsi, %rdi
               	cmpq	%r8, %rcx
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0x7, %rsi
               	je	<addr>
               	movq	%rsi, %rax
               	imulq	%r10, %rax
               	addq	%r8, %rax
               	addq	%rax, %rdi
               	cmpq	%r8, %rcx
               	jge	<addr>
               	leaq	0x1(%rcx), %rsi
               	movq	%rcx, %rax
               	mulq	%r11
               	leal	(%rdx,%rdx,2), %eax
               	movl	%ecx, %edx
               	subl	%eax, %edx
               	movl	$0x1, %eax
               	movl	$0x2, %ebx
               	cmpl	$0x1, %edx
               	movq	%rbx, %rdx
               	cmoveq	%rax, %rdx
               	xchgq	%rcx, %rsi
               	testl	%edx, %edx
               	jne	<addr>
               	leaq	(%rdi,%rdi,4), %rax
               	addq	%rdx, %rax
               	leaq	(%rax,%rcx), %rdi
               	movq	%rbp, %r8
               	cmpq	%r15, %r8
               	jl	<addr>
               	incq	%r10
               	nopl	(%rax)
               	cmpl	$0x4, %r10d
               	jl	<addr>
               	xorl	%ebx, %ebx
               	movq	%rbx, %rsi
               	movq	%rbx, %r9
               	jmp	<addr>
               	incq	%r9
               	nopw	(%rax,%rax)
               	cmpq	%r14, %r9
               	jge	<addr>
               	movq	%r9, %rax
               	mulq	%r11
               	leal	(%rdx,%rdx,2), %eax
               	movl	%r9d, %ecx
               	subl	%eax, %ecx
               	cmpl	$0x1, %ecx
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, %r8
               	movq	%r10, %rcx
               	jmp	<addr>
               	incq	%rcx
               	cmpq	%r9, %rcx
               	jge	<addr>
               	movq	%rcx, %rax
               	mulq	%r11
               	leal	(%rdx,%rdx,2), %eax
               	movl	%ecx, %edx
               	subl	%eax, %edx
               	cmpl	$0x1, %edx
               	jne	<addr>
               	cmpq	$0x7, %rcx
               	cmoveq	%r10, %r8
               	xorq	%rcx, %rsi
               	jmp	<addr>
               	cmpq	$0x7, %rcx
               	je	<addr>
               	movq	%rcx, %rax
               	imulq	%rbx, %rax
               	addq	%r9, %rax
               	addq	%rax, %rsi
               	jmp	<addr>
               	movl	$0x1, %r8d
               	leaq	(%rsi,%rsi,4), %rax
               	movl	$0x3, %edx
               	xorl	%esi, %esi
               	testq	%r8, %r8
               	cmoveq	%rsi, %rdx
               	addq	%rdx, %rax
               	leaq	(%rax,%rcx), %rsi
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x4, %ebx
               	jl	<addr>
               	nopw	(%rax,%rax)
               	cmpq	%rsi, %rdi
               	jne	<addr>
               	movq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	movq	%rsi, %rcx
               	cmpq	%rdi, %rsi
               	jge	<addr>
               	nopw	(%rax,%rax)
               	testb	$0x1, %sil
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x5, %rax
               	jge	<addr>
               	leaq	%cs:(%rcx,%rcx,2), %rcx
               	addq	%rax, %rcx
               	incq	%rax
               	cmpq	$0x5, %rax
               	jl	<addr>
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	addq	%rax, %rcx
               	incq	%rsi
               	cmpq	%rdi, %rsi
               	jl	<addr>
               	xorl	%r8d, %r8d
               	movq	%r8, %rdx
               	cmpq	%r14, %r8
               	jge	<addr>
               	xorl	%esi, %esi
               	testb	$0x1, %r8b
               	cmovneq	%r14, %rsi
               	movq	%rsi, %rax
               	cmpl	$0x5, %eax
               	jge	<addr>
               	leaq	(%rdx,%rdx,2), %rdx
               	addq	%rax, %rdx
               	incq	%rax
               	cmpl	$0x5, %eax
               	jl	<addr>
               	movl	$0x5, %eax
               	cmpl	$0x5, %esi
               	cmovgeq	%rsi, %rax
               	addq	%rax, %rdx
               	incq	%r8
               	cmpq	%r14, %r8
               	jl	<addr>
               	nopl	(%rax)
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	incq	%r14
               	cmpl	$0xc, %r14d
               	jl	<addr>
               	movq	$0xb, <rip> # <addr>
               	movq	<rip>, %rsi # <addr>
               	xorl	%edx, %edx
               	leaq	<rip>, %rdi # <addr>
               	imulq	$0x60, %rdx, %rax
               	addq	%rdi, %rax
               	imulq	$0x7, %rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	vmovsd	%xmm0, (%rax)
               	leaq	0x5(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x8(%rax)
               	leaq	0xa(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x10(%rax)
               	leaq	0xf(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x18(%rax)
               	leaq	0x14(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x20(%rax)
               	leaq	0x19(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x28(%rax)
               	leaq	0x1e(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x30(%rax)
               	leaq	0x23(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x38(%rax)
               	leaq	0x28(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x40(%rax)
               	leaq	0x2d(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x48(%rax)
               	leaq	0x32(%rcx), %r8
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%r8, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x50(%rax)
               	addq	$0x37, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x58(%rax)
               	incq	%rdx
               	cmpl	$0xc, %edx
               	jl	<addr>
               	movl	$0x1, %ecx
               	cmpq	%rsi, %rcx
               	jge	<addr>
               	leaq	%cs:0x1(%rcx), %r15
               	movl	$0x1, %eax
               	cmpq	$0x1, %rsi
               	setg	%r10b
               	movzbq	%r10b, %r10
               	leaq	-0x1(%rsi), %r11
               	movq	%r11, 0x48(%rsp)
               	cmpq	$0x8, %r11
               	setae	%r11b
               	movzbq	%r11b, %r11
               	imulq	$0x60, %rcx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rdi,%rdx), %r8
               	leaq	<rip>, %rdi # <addr>
               	addq	%rdi, %rdx
               	leaq	-0x1(%rcx), %r9
               	imulq	$0x60, %r9, %r9
               	addq	%rdi, %r9
               	imulq	$0x60, %r15, %rbx
               	andq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	andq	$-0x4, 0x48(%rsp)
               	movq	0x48(%rsp), %rdi
               	shlq	$0x3, %rdi
               	leaq	<rip>, %rbp # <addr>
               	imulq	$0x60, %rcx, %r13
               	leaq	(%rbp,%r13), %r10
               	addq	$0x8, %r10
               	leaq	-0x8(%r10), %r12
               	leaq	(%rbp,%r13), %r10
               	addq	$0x8, %r10
               	leaq	0x8(%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	decq	%rcx
               	imulq	$0x60, %rcx, %rcx
               	addq	%rbp, %rcx
               	leaq	0x8(%rcx), %r10
               	movq	%r10, 0x40(%rsp)
               	imulq	$0x60, %r15, %rcx
               	addq	%rbp, %rcx
               	leaq	0x8(%rcx), %r14
               	leaq	<rip>, %rcx # <addr>
               	addq	%r13, %rcx
               	leaq	0x8(%rcx), %rbp
               	leaq	(%rbp,%rdi), %rcx
               	leaq	(%r12,%rdi), %r13
               	cmpq	%r12, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rbp, %r13
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	leaq	(%rbp,%rdi), %r13
               	movq	0x38(%rsp), %r10
               	addq	%rdi, %r10
               	movq	%r10, 0x30(%rsp)
               	cmpq	0x38(%rsp), %r13
               	setbe	%r13b
               	movzbq	%r13b, %r13
               	movq	0x30(%rsp), %r10
               	cmpq	%rbp, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r13
               	andq	%r13, %rcx
               	leaq	(%rbp,%rdi), %r13
               	movq	0x40(%rsp), %r10
               	addq	%rdi, %r10
               	movq	%r10, 0x38(%rsp)
               	cmpq	0x40(%rsp), %r13
               	setbe	%r13b
               	movzbq	%r13b, %r13
               	movq	0x38(%rsp), %r10
               	cmpq	%rbp, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r13
               	andq	%r13, %rcx
               	leaq	(%rbp,%rdi), %r13
               	leaq	(%r14,%rdi), %r10
               	movq	%r10, 0x30(%rsp)
               	cmpq	%r14, %r13
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x38(%rsp)
               	movq	0x30(%rsp), %r10
               	cmpq	%rbp, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	movq	0x38(%rsp), %r11
               	orq	%r10, %r11
               	movq	%r11, 0x38(%rsp)
               	movq	%r12, %r13
               	movq	0x40(%rsp), %r12
               	andq	0x38(%rsp), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movq	0x48(%rsp), %rax
               	incq	%rax
               	xorl	%ecx, %ecx
               	leaq	(%r13,%rcx), %r10
               	vmovups	(%r10), %ymm0
               	vaddpd	0x10(%r10), %ymm0, %ymm0
               	leaq	(%r12,%rcx), %r10
               	vmovups	(%r10), %ymm1
               	vfmadd231pd	(%r14,%rcx), %ymm1, %ymm0 # ymm0 = (ymm1 * mem) + ymm0
               	leaq	(%rbp,%rcx), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rcx
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpq	%rsi, %rax
               	jge	<addr>
               	leaq	%cs:0x1(%rax), %rcx
               	leaq	<rip>, %rdi # <addr>
               	vmovq	-0x8(%rdx,%rax,8), %xmm0
               	vaddsd	0x8(%rdx,%rax,8), %xmm0, %xmm0
               	vmovq	(%r9,%rax,8), %xmm1
               	addq	%rbx, %rdi
               	vfmadd231sd	(%rdi,%rax,8), %xmm1, %xmm0 # xmm0 = (xmm1 * mem) + xmm0
               	vmovsd	%xmm0, (%r8,%rax,8)
               	movq	%rcx, %rax
               	cmpq	%rsi, %rax
               	jl	<addr>
               	movq	%r15, %rcx
               	cmpq	%rsi, %rcx
               	jl	<addr>
               	leaq	<rip>, %rdi # <addr>
               	xorl	%edx, %edx
               	vxorps	%xmm0, %xmm0, %xmm0
               	imulq	$0x60, %rdx, %rax
               	addq	%rdi, %rax
               	vmovsd	(%rax), %xmm1
               	imulq	$0xc, %rdx, %rcx
               	leaq	0x1(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x8(%rax), %xmm1
               	leaq	0x2(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x10(%rax), %xmm1
               	leaq	0x3(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x18(%rax), %xmm1
               	leaq	0x4(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x20(%rax), %xmm1
               	leaq	0x5(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x28(%rax), %xmm1
               	leaq	0x6(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x30(%rax), %xmm1
               	leaq	0x7(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x38(%rax), %xmm1
               	leaq	0x8(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x40(%rax), %xmm1
               	leaq	0x9(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x48(%rax), %xmm1
               	leaq	0xa(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x50(%rax), %xmm1
               	leaq	0xb(%rcx), %rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	0x58(%rax), %xmm1
               	leaq	0xc(%rcx), %rax
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rax, %xmm2, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	incq	%rdx
               	cmpl	$0xc, %edx
               	jl	<addr>
               	movl	$0x1, %edx
               	vxorps	%xmm1, %xmm1, %xmm1
               	imulq	$0x7, %rdx, %rax
               	leaq	0x5(%rax), %rcx
               	movq	%rcx, %rsi
               	shlq	%rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	leaq	-0x7(%rcx), %rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	addq	$0x7, %rcx
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rcx, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	imulq	$0xc, %rdx, %rcx
               	leaq	0x1(%rcx), %rsi
               	incq	%rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	leaq	0xa(%rax), %rsi
               	movq	%rsi, %rdi
               	shlq	%rdi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rdi, %xmm2, %xmm2
               	leaq	-0x7(%rsi), %rdi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rdi, %xmm3, %xmm3
               	addq	$0x7, %rsi
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rsi, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	0x2(%rcx), %rsi
               	incq	%rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	leaq	0xf(%rax), %rsi
               	movq	%rsi, %rdi
               	shlq	%rdi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rdi, %xmm2, %xmm2
               	leaq	-0x7(%rsi), %rdi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rdi, %xmm3, %xmm3
               	addq	$0x7, %rsi
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rsi, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	0x3(%rcx), %rsi
               	incq	%rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	leaq	0x14(%rax), %rsi
               	movq	%rsi, %rdi
               	shlq	%rdi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rdi, %xmm2, %xmm2
               	leaq	-0x7(%rsi), %rdi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rdi, %xmm3, %xmm3
               	addq	$0x7, %rsi
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rsi, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	0x4(%rcx), %rsi
               	incq	%rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	leaq	0x19(%rax), %rsi
               	movq	%rsi, %rdi
               	shlq	%rdi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rdi, %xmm2, %xmm2
               	leaq	-0x7(%rsi), %rdi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rdi, %xmm3, %xmm3
               	addq	$0x7, %rsi
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rsi, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	0x5(%rcx), %rsi
               	incq	%rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	leaq	0x1e(%rax), %rsi
               	movq	%rsi, %rdi
               	shlq	%rdi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rdi, %xmm2, %xmm2
               	leaq	-0x7(%rsi), %rdi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rdi, %xmm3, %xmm3
               	addq	$0x7, %rsi
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rsi, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	0x6(%rcx), %rsi
               	incq	%rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	leaq	0x23(%rax), %rsi
               	movq	%rsi, %rdi
               	shlq	%rdi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rdi, %xmm2, %xmm2
               	leaq	-0x7(%rsi), %rdi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rdi, %xmm3, %xmm3
               	addq	$0x7, %rsi
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rsi, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	0x7(%rcx), %rsi
               	incq	%rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	leaq	0x28(%rax), %rsi
               	movq	%rsi, %rdi
               	shlq	%rdi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rdi, %xmm2, %xmm2
               	leaq	-0x7(%rsi), %rdi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rdi, %xmm3, %xmm3
               	addq	$0x7, %rsi
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rsi, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	0x8(%rcx), %rsi
               	incq	%rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	leaq	0x2d(%rax), %rsi
               	movq	%rsi, %rdi
               	shlq	%rdi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rdi, %xmm2, %xmm2
               	leaq	-0x7(%rsi), %rdi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rdi, %xmm3, %xmm3
               	addq	$0x7, %rsi
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rsi, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	0x9(%rcx), %rsi
               	incq	%rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	addq	$0x32, %rax
               	movq	%rax, %rsi
               	shlq	%rsi
               	vxorps	%xmm2, %xmm2, %xmm2
               	vcvtsi2sd	%rsi, %xmm2, %xmm2
               	leaq	-0x7(%rax), %rsi
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rsi, %xmm3, %xmm3
               	addq	$0x7, %rax
               	vxorps	%xmm4, %xmm4, %xmm4
               	vcvtsi2sd	%rax, %xmm4, %xmm4
               	vfmadd231sd	%xmm4, %xmm3, %xmm2 # xmm2 = (xmm3 * xmm4) + xmm2
               	leaq	0xa(%rcx), %rax
               	incq	%rax
               	vxorps	%xmm3, %xmm3, %xmm3
               	vcvtsi2sd	%rax, %xmm3, %xmm3
               	vmulsd	%xmm3, %xmm2, %xmm2
               	vaddsd	%xmm2, %xmm1, %xmm1
               	incq	%rdx
               	cmpl	$0xb, %edx
               	jl	<addr>
               	vucomisd	%xmm1, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
