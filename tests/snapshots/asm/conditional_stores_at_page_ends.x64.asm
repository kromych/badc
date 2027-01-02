
conditional_stores_at_page_ends.x64:	file format elf64-x86-64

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

<raise_f64>:
               	xorl	%eax, %eax
               	cmpq	$0x8, %rdi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vcmpltpd	%ymm0, %ymm1, %ymm1
               	vtestpd	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovpd	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpq	%rdi, %rax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vcomisd	%xmm1, %xmm0
               	jbe	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	jmp	<addr>
               	retq

<raise_f32>:
               	xorl	%eax, %eax
               	cmpq	$0x10, %rdi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vcmpltps	%ymm0, %ymm1, %ymm1
               	vtestps	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovps	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpq	%rdi, %rax
               	jge	<addr>
               	vmovss	(%rdx,%rax,4), %xmm0
               	vmovss	(%rsi,%rax,4), %xmm1
               	vcomiss	%xmm1, %xmm0
               	jbe	<addr>
               	vmovss	%xmm0, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<raise_i64>:
               	xorl	%eax, %eax
               	cmpq	$0x8, %rdi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vpcmpgtq	%ymm1, %ymm0, %ymm1
               	vtestpd	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovpd	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpq	%rdi, %rax
               	jge	<addr>
               	movq	(%rdx,%rax,8), %rcx
               	cmpq	(%rsi,%rax,8), %rcx
               	jle	<addr>
               	movq	%rcx, (%rsi,%rax,8)
               	jmp	<addr>
               	retq

<raise_u32>:
               	xorl	%eax, %eax
               	cmpq	$0x10, %rdi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vpxor	<rip>, %ymm0, %ymm2
               	vpxor	<rip>, %ymm1, %ymm1
               	vpcmpgtd	%ymm1, %ymm2, %ymm1
               	vtestps	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovps	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpq	%rdi, %rax
               	jge	<addr>
               	movl	(%rdx,%rax,4), %ecx
               	cmpl	(%rsi,%rax,4), %ecx
               	jbe	<addr>
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<raise_i16>:
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpq	%rdi, %rax
               	jge	<addr>
               	movswq	(%rdx,%rax,2), %rcx
               	movswq	(%rsi,%rax,2), %r8
               	cmpl	%r8d, %ecx
               	jle	<addr>
               	movw	%cx, %cs:(%rsi,%rax,2)
               	jmp	<addr>
               	retq

<main>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x1e, %edi
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %r13
               	cmpq	$-0x1, %r13
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%r13,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r13d, %r13d
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %r12
               	cmpq	$-0x1, %r12
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%r12,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r12d, %r12d
               	testq	%r13, %r13
               	je	<addr>
               	testq	%r12, %r12
               	jne	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x3d, %rcx
               	addq	%rcx, %rax
               	movq	%rax, %r10
               	sarq	$0x3, %r10
               	movq	%r10, 0x38(%rsp)
               	xorl	%ebx, %ebx
               	movq	%rbx, %rbp
               	addq	0x38(%rsp), %rbp
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%r13,%rax), %r14
               	movq	%rbp, %rax
               	shlq	$0x3, %rax
               	subq	%rax, %r14
               	movq	%rsi, %rcx
               	shlq	%rcx
               	leaq	(%r12,%rcx), %r15
               	subq	%rax, %r15
               	leaq	(%r13,%rsi), %rdi
               	movl	$0x3, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%esi, %esi
               	movq	%rsi, %rcx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	movsd	%xmm0, (%r15,%rcx,8)
               	incq	%rcx
               	cmpq	%rbp, %rcx
               	jge	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rdi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rdi
               	shrq	$0x5, %rdx
               	imulq	$0x32, %rdx, %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	movsd	%xmm0, (%r14,%rcx,8)
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rdi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rdi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	jmp	<addr>
               	movq	%rsi, %rax
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	(%r13,%rsi), %rdi
               	movl	$0x1, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbp, %rdi
               	movq	%r15, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpq	%rbp, %rcx
               	jge	<addr>
               	vmovq	(%r14,%rcx,8), %xmm0
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rsi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rsi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	ucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	jmp	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rsi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rsi
               	shrq	$0x5, %rdx
               	imulq	$0x32, %rdx, %rdx
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	jmp	<addr>
               	incq	%rcx
               	cmpq	%rbp, %rcx
               	jl	<addr>
               	incq	%rbx
               	cmpl	$0x14, %ebx
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %r13
               	cmpq	$-0x1, %r13
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%r13,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r13d, %r13d
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %r12
               	cmpq	$-0x1, %r12
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%r12,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r12d, %r12d
               	testq	%r13, %r13
               	je	<addr>
               	testq	%r12, %r12
               	jne	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x3e, %rcx
               	addq	%rcx, %rax
               	movq	%rax, %r10
               	sarq	$0x2, %r10
               	movq	%r10, 0x38(%rsp)
               	xorl	%ebx, %ebx
               	movq	%rbx, %rbp
               	addq	0x38(%rsp), %rbp
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%r13,%rax), %r14
               	movq	%rbp, %rax
               	shlq	$0x2, %rax
               	subq	%rax, %r14
               	movq	%rsi, %rcx
               	shlq	%rcx
               	leaq	(%r12,%rcx), %r15
               	subq	%rax, %r15
               	leaq	(%r13,%rsi), %rdi
               	movl	$0x3, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%esi, %esi
               	movq	%rsi, %rcx
               	jmp	<addr>
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rax, %xmm0
               	movss	%xmm0, (%r15,%rcx,4)
               	incq	%rcx
               	cmpq	%rbp, %rcx
               	jge	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rdi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rdi
               	shrq	$0x5, %rdx
               	imulq	$0x32, %rdx, %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rdx, %xmm0
               	movss	%xmm0, (%r14,%rcx,4)
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rdi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rdi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	jmp	<addr>
               	movq	%rsi, %rax
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	%cs:(%r13,%rsi), %rdi
               	movl	$0x1, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbp, %rdi
               	movq	%r15, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpq	%rbp, %rcx
               	jge	<addr>
               	movss	(%r14,%rcx,4), %xmm0
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rsi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rsi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rax, %xmm1
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	jmp	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rsi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rsi
               	shrq	$0x5, %rdx
               	imulq	$0x32, %rdx, %rdx
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	jmp	<addr>
               	incq	%rcx
               	cmpq	%rbp, %rcx
               	jl	<addr>
               	incq	%rbx
               	cmpl	$0x14, %ebx
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbp
               	cmpq	$-0x1, %rbp
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbp,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%ebp, %ebp
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %r15
               	cmpq	$-0x1, %r15
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%r15,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r15d, %r15d
               	testq	%rbp, %rbp
               	je	<addr>
               	testq	%r15, %r15
               	jne	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x3d, %rcx
               	addq	%rcx, %rax
               	movq	%rax, %r10
               	sarq	$0x3, %r10
               	movq	%r10, 0x38(%rsp)
               	xorl	%ebx, %ebx
               	movq	%rbx, %r14
               	addq	0x38(%rsp), %r14
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbp,%rax), %r13
               	movq	%r14, %rax
               	shlq	$0x3, %rax
               	subq	%rax, %r13
               	movq	%rsi, %rcx
               	shlq	%rcx
               	leaq	(%r15,%rcx), %r12
               	subq	%rax, %r12
               	leaq	(%rbp,%rsi), %rdi
               	movl	$0x3, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%esi, %esi
               	movq	%rsi, %rcx
               	jmp	<addr>
               	movq	%rax, (%r12,%rcx,8)
               	incq	%rcx
               	cmpq	%r14, %rcx
               	jge	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rdi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rdi
               	shrq	$0x5, %rdx
               	imulq	$0x32, %rdx, %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	movq	%rdx, (%r13,%rcx,8)
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rdi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rdi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	jmp	<addr>
               	movq	%rsi, %rax
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	(%rbp,%rsi), %rdi
               	movl	$0x1, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r14, %rdi
               	movq	%r12, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	nopl	(%rax)
               	cmpq	%r14, %rcx
               	jge	<addr>
               	movq	(%r13,%rcx,8), %rsi
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rdi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rdi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	nopw	(%rax,%rax)
               	cmpq	%rax, %rsi
               	jne	<addr>
               	jmp	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rdi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rdi
               	shrq	$0x5, %rdx
               	imulq	$0x32, %rdx, %rdx
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	cmpq	%rax, %rsi
               	jne	<addr>
               	incq	%rcx
               	cmpq	%r14, %rcx
               	jl	<addr>
               	incq	%rbx
               	cmpl	$0x14, %ebx
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbp
               	cmpq	$-0x1, %rbp
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbp,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%ebp, %ebp
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %r13
               	cmpq	$-0x1, %r13
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%r13,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r13d, %r13d
               	testq	%rbp, %rbp
               	je	<addr>
               	testq	%r13, %r13
               	jne	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x3e, %rcx
               	addq	%rcx, %rax
               	movq	%rax, %r10
               	sarq	$0x2, %r10
               	movq	%r10, 0x38(%rsp)
               	xorl	%ebx, %ebx
               	movq	%rbx, %r14
               	addq	0x38(%rsp), %r14
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbp,%rax), %r15
               	movq	%r14, %rax
               	shlq	$0x2, %rax
               	subq	%rax, %r15
               	movq	%rsi, %rcx
               	shlq	%rcx
               	leaq	(%r13,%rcx), %r12
               	subq	%rax, %r12
               	leaq	(%rbp,%rsi), %rdi
               	movl	$0x3, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%esi, %esi
               	movq	%rsi, %rcx
               	jmp	<addr>
               	movl	%eax, (%r12,%rcx,4)
               	incq	%rcx
               	cmpq	%r14, %rcx
               	jge	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rdi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rdi
               	shrq	$0x5, %rdx
               	imull	$0x32, %edx, %eax
               	movl	%ecx, %edx
               	subl	%eax, %edx
               	movl	%edx, (%r15,%rcx,4)
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rdi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rdi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	jmp	<addr>
               	movq	%rsi, %rax
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	(%rbp,%rsi), %rdi
               	movl	$0x1, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r14, %rdi
               	movq	%r12, %rdx
               	movq	%r15, %rsi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	nopl	(%rax)
               	cmpq	%r14, %rcx
               	jge	<addr>
               	movl	(%r15,%rcx,4), %esi
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rdi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rdi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	cmpl	%eax, %esi
               	jne	<addr>
               	nop
               	jmp	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rdi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rdi
               	shrq	$0x5, %rdx
               	imull	$0x32, %edx, %edx
               	movl	%ecx, %eax
               	subl	%edx, %eax
               	cmpl	%eax, %esi
               	jne	<addr>
               	incq	%rcx
               	cmpq	%r14, %rcx
               	jl	<addr>
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0x14, %ebx
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbp
               	cmpq	$-0x1, %rbp
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbp,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%ebp, %ebp
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %r13
               	cmpq	$-0x1, %r13
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%r13,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r13d, %r13d
               	testq	%rbp, %rbp
               	je	<addr>
               	testq	%r13, %r13
               	jne	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rcx, %rax
               	movq	%rax, %r10
               	sarq	%r10
               	movq	%r10, 0x38(%rsp)
               	xorl	%ebx, %ebx
               	movq	%rbx, %r14
               	addq	0x38(%rsp), %r14
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbp,%rax), %r15
               	movq	%r14, %rax
               	shlq	%rax
               	subq	%rax, %r15
               	movq	%rsi, %rcx
               	shlq	%rcx
               	leaq	(%r13,%rcx), %r12
               	subq	%rax, %r12
               	leaq	(%rbp,%rsi), %rdi
               	movl	$0x3, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%esi, %esi
               	movq	%rsi, %rcx
               	jmp	<addr>
               	movw	%ax, (%r12,%rcx,2)
               	incq	%rcx
               	cmpq	%r14, %rcx
               	jge	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rdi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rdi
               	shrq	$0x5, %rdx
               	imull	$0x32, %edx, %eax
               	movl	%ecx, %edx
               	subl	%eax, %edx
               	movw	%dx, (%r15,%rcx,2)
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rdi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rdi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	jmp	<addr>
               	movq	%rsi, %rax
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	(%rbp,%rsi), %rdi
               	movl	$0x1, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r14, %rdi
               	movq	%r12, %rdx
               	movq	%r15, %rsi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	cmpq	%r14, %rcx
               	jge	<addr>
               	movswq	%cs:(%r15,%rcx,2), %rsi
               	cmpq	%rbx, %rcx
               	jge	<addr>
               	movabsq	$0x5555555555555556, %rdi # imm = 0x5555555555555556
               	movq	%rcx, %rax
               	mulq	%rdi
               	leaq	(%rdx,%rdx,2), %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	$0x5a, %eax
               	cmpl	%eax, %esi
               	jne	<addr>
               	jmp	<addr>
               	movabsq	$-0x5c28f5c28f5c28f5, %rdi # imm = 0xA3D70A3D70A3D70B
               	movq	%rcx, %rax
               	mulq	%rdi
               	shrq	$0x5, %rdx
               	imull	$0x32, %edx, %edx
               	movl	%ecx, %eax
               	subl	%edx, %eax
               	cmpl	%eax, %esi
               	jne	<addr>
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpq	%r14, %rcx
               	jl	<addr>
               	incq	%rbx
               	cmpl	$0x14, %ebx
               	jle	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
