
vectorize_every_other_element.x64:	file format elf64-x86-64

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

<even_f64>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x8, %edx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rdi,%r9), %r8
               	leaq	(%rsi,%r9), %r10
               	addq	%r9, %r10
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
               	leaq	(%rsi,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x18(%r8), %ymm1
               	vshufpd	$0xa, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0],ymm1[1],ymm0[2],ymm1[3]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	vmovsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<odd_f64>:
               	movslq	%edx, %rdx
               	movslq	%ecx, %rcx
               	cmpl	%ecx, %edx
               	setl	%r8b
               	movzbq	%r8b, %r8
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	cmpq	$0x8, %rax
               	setae	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	andq	$-0x4, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	movq	%rdx, %r8
               	shlq	$0x3, %r8
               	movq	%rdx, %r10
               	shlq	$0x4, %r10
               	addq	%rsi, %r10
               	addq	$0x8, %r10
               	leaq	(%rdi,%r8), %r11
               	addq	%rax, %rdx
               	xorl	%eax, %eax
               	leaq	(%r10,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x18(%r8), %ymm1
               	vshufpd	$0xa, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0],ymm1[1],ymm0[2],ymm1[3]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	leaq	(%r11,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	cmpl	%ecx, %edx
               	jge	<addr>
               	movl	%edx, %eax
               	shll	%eax
               	incl	%eax
               	movslq	%eax, %rax
               	vmovq	(%rsi,%rax,8), %xmm0
               	vmovsd	%xmm0, (%rdi,%rdx,8)
               	incq	%rdx
               	cmpl	%ecx, %edx
               	jl	<addr>
               	retq

<both_f64>:
               	xorl	%eax, %eax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rsi, %rcx
               	movsd	(%rcx), %xmm0
               	vmulsd	0x8(%rcx), %xmm0, %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<mixed_f64>:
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
               	leaq	(%rdi,%r8), %r10
               	leaq	(%rsi,%r8), %r11
               	addq	%r8, %r11
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%rdi, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	andq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %r9
               	vmovups	(%r9), %ymm0
               	leaq	(%rsi,%rax), %r9
               	addq	%rax, %r9
               	vmovups	(%r9), %ymm1
               	vmovups	0x18(%r9), %ymm2
               	vshufpd	$0xa, %ymm2, %ymm1, %ymm1 # ymm1 = ymm1[0],ymm2[1],ymm1[2],ymm2[3]
               	vpermq	$0xd8, %ymm1, %ymm1     # ymm1 = ymm1[0,2,1,3]
               	vaddpd	%ymm1, %ymm0, %ymm0
               	leaq	(%rdi,%rax), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	movq	%rax, %rcx
               	shlq	%rcx
               	vaddsd	(%rsi,%rcx,8), %xmm0, %xmm0
               	vmovsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<one_f64>:
               	movq	%rdx, %rax
               	shlq	$0x3, %rax
               	leaq	(%rdi,%rax), %rcx
               	addq	%rsi, %rax
               	movsd	(%rax), %xmm0
               	shlq	%rdx
               	vaddsd	(%rsi,%rdx,8), %xmm0, %xmm0
               	movsd	%xmm0, (%rcx)
               	retq

<even_f32>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rdi,%r9), %r8
               	leaq	(%rsi,%r9), %r10
               	addq	%r9, %r10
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
               	leaq	(%rsi,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x1c(%r8), %ymm1
               	vshufps	$0xd8, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0,2],ymm1[1,3],ymm0[4,6],ymm1[5,7]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	vmovss	(%rsi,%rcx,4), %xmm0
               	vmovss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<odd_f32>:
               	movslq	%edx, %rdx
               	movslq	%ecx, %rcx
               	cmpl	%ecx, %edx
               	setl	%r8b
               	movzbq	%r8b, %r8
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	cmpq	$0x10, %rax
               	setae	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	movq	%rdx, %r10
               	shlq	$0x3, %r10
               	addq	%rsi, %r10
               	addq	$0x4, %r10
               	leaq	(%rdi,%r8), %r11
               	addq	%rax, %rdx
               	xorl	%eax, %eax
               	leaq	(%r10,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x1c(%r8), %ymm1
               	vshufps	$0xd8, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0,2],ymm1[1,3],ymm0[4,6],ymm1[5,7]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	leaq	(%r11,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	cmpl	%ecx, %edx
               	jge	<addr>
               	movl	%edx, %eax
               	shll	%eax
               	incl	%eax
               	movslq	%eax, %rax
               	vmovss	(%rsi,%rax,4), %xmm0
               	vmovss	%xmm0, (%rdi,%rdx,4)
               	incq	%rdx
               	cmpl	%ecx, %edx
               	jl	<addr>
               	retq

<both_f32>:
               	pushq	%rbx
               	xorl	%eax, %eax
               	cmpq	$0x10, %rdx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	0x4(%rsi), %r10
               	leaq	(%rdi,%r9), %r8
               	leaq	(%rsi,%r9), %r11
               	addq	%r9, %r11
               	cmpq	%rsi, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdi, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r8
               	leaq	(%rdi,%r9), %r11
               	leaq	(%r10,%r9), %rbx
               	addq	%r9, %rbx
               	cmpq	%r10, %r11
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%rdi, %rbx
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	andq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x1c(%r8), %ymm1
               	vshufps	$0xd8, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0,2],ymm1[1,3],ymm0[4,6],ymm1[5,7]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	vmovups	0x4(%r8), %ymm1
               	vmovups	0x20(%r8), %ymm2
               	vshufps	$0xd8, %ymm2, %ymm1, %ymm1 # ymm1 = ymm1[0,2],ymm2[1,3],ymm1[4,6],ymm2[5,7]
               	vpermq	$0xd8, %ymm1, %ymm1     # ymm1 = ymm1[0,2,1,3]
               	vmulps	%ymm1, %ymm0, %ymm0
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rsi, %rcx
               	vmovss	(%rcx), %xmm0
               	vmulss	0x4(%rcx), %xmm0, %xmm0
               	vmovss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	popq	%rbx
               	retq

<mixed_f32>:
               	xorl	%eax, %eax
               	cmpq	$0x10, %rdx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r8
               	shlq	$0x2, %r8
               	leaq	(%rdi,%r8), %r9
               	leaq	(%rsi,%r8), %r10
               	cmpq	%rsi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%rdi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r9
               	leaq	(%rdi,%r8), %r10
               	leaq	(%rsi,%r8), %r11
               	addq	%r8, %r11
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%rdi, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	andq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %r9
               	vmovups	(%r9), %ymm0
               	leaq	(%rsi,%rax), %r9
               	addq	%rax, %r9
               	vmovups	(%r9), %ymm1
               	vmovups	0x1c(%r9), %ymm2
               	vshufps	$0xd8, %ymm2, %ymm1, %ymm1 # ymm1 = ymm1[0,2],ymm2[1,3],ymm1[4,6],ymm2[5,7]
               	vpermq	$0xd8, %ymm1, %ymm1     # ymm1 = ymm1[0,2,1,3]
               	vaddps	%ymm1, %ymm0, %ymm0
               	leaq	(%rdi,%rax), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	vmovss	(%rsi,%rax,4), %xmm0
               	movq	%rax, %rcx
               	shlq	%rcx
               	vaddss	(%rsi,%rcx,4), %xmm0, %xmm0
               	vmovss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<one_f32>:
               	movq	%rdx, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdi,%rax), %rcx
               	addq	%rsi, %rax
               	movss	(%rax), %xmm0
               	shlq	%rdx
               	vaddss	(%rsi,%rdx,4), %xmm0, %xmm0
               	movss	%xmm0, (%rcx)
               	retq

<even_i64>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x8, %edx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rdi,%r9), %r8
               	leaq	(%rsi,%r9), %r10
               	addq	%r9, %r10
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
               	leaq	(%rsi,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x18(%r8), %ymm1
               	vshufpd	$0xa, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0],ymm1[1],ymm0[2],ymm1[3]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movq	%rcx, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<odd_i64>:
               	movslq	%edx, %rdx
               	movslq	%ecx, %rcx
               	cmpl	%ecx, %edx
               	setl	%r8b
               	movzbq	%r8b, %r8
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	cmpq	$0x8, %rax
               	setae	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	andq	$-0x4, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	movq	%rdx, %r8
               	shlq	$0x3, %r8
               	movq	%rdx, %r10
               	shlq	$0x4, %r10
               	addq	%rsi, %r10
               	addq	$0x8, %r10
               	leaq	(%rdi,%r8), %r11
               	addq	%rax, %rdx
               	xorl	%eax, %eax
               	leaq	(%r10,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x18(%r8), %ymm1
               	vshufpd	$0xa, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0],ymm1[1],ymm0[2],ymm1[3]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	leaq	(%r11,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	cmpl	%ecx, %edx
               	jge	<addr>
               	movl	%edx, %eax
               	shll	%eax
               	incl	%eax
               	movslq	%eax, %rax
               	movq	(%rsi,%rax,8), %rax
               	movq	%rax, (%rdi,%rdx,8)
               	incq	%rdx
               	cmpl	%ecx, %edx
               	jl	<addr>
               	retq

<both_i64>:
               	xorl	%eax, %eax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rsi, %rcx
               	movq	(%rcx), %r8
               	imulq	0x8(%rcx), %r8
               	movq	%r8, (%rdi,%rax,8)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<mixed_i64>:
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
               	leaq	(%rdi,%r8), %r10
               	leaq	(%rsi,%r8), %r11
               	addq	%r8, %r11
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%rdi, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	andq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %r9
               	vmovups	(%r9), %ymm0
               	leaq	(%rsi,%rax), %r9
               	addq	%rax, %r9
               	vmovups	(%r9), %ymm1
               	vmovups	0x18(%r9), %ymm2
               	vshufpd	$0xa, %ymm2, %ymm1, %ymm1 # ymm1 = ymm1[0],ymm2[1],ymm1[2],ymm2[3]
               	vpermq	$0xd8, %ymm1, %ymm1     # ymm1 = ymm1[0,2,1,3]
               	vpaddq	%ymm1, %ymm0, %ymm0
               	leaq	(%rdi,%rax), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	(%rsi,%rax,8), %rcx
               	movq	%rax, %r8
               	shlq	%r8
               	addq	(%rsi,%r8,8), %rcx
               	movq	%rcx, (%rdi,%rax,8)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<one_i64>:
               	movq	%rdx, %rax
               	shlq	$0x3, %rax
               	leaq	(%rdi,%rax), %rcx
               	addq	%rsi, %rax
               	movq	(%rax), %rax
               	shlq	%rdx
               	addq	(%rsi,%rdx,8), %rax
               	movq	%rax, (%rcx)
               	retq

<even_i32>:
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x10, %edx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rdi,%r9), %r8
               	leaq	(%rsi,%r9), %r10
               	addq	%r9, %r10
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
               	leaq	(%rsi,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x1c(%r8), %ymm1
               	vshufps	$0xd8, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0,2],ymm1[1,3],ymm0[4,6],ymm1[5,7]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	movl	(%rsi,%rcx,4), %ecx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<odd_i32>:
               	movslq	%edx, %rdx
               	movslq	%ecx, %rcx
               	cmpl	%ecx, %edx
               	setl	%r8b
               	movzbq	%r8b, %r8
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	cmpq	$0x10, %rax
               	setae	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	movq	%rdx, %r8
               	shlq	$0x2, %r8
               	movq	%rdx, %r10
               	shlq	$0x3, %r10
               	addq	%rsi, %r10
               	addq	$0x4, %r10
               	leaq	(%rdi,%r8), %r11
               	addq	%rax, %rdx
               	xorl	%eax, %eax
               	leaq	(%r10,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x1c(%r8), %ymm1
               	vshufps	$0xd8, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0,2],ymm1[1,3],ymm0[4,6],ymm1[5,7]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	leaq	(%r11,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	cmpl	%ecx, %edx
               	jge	<addr>
               	movl	%edx, %eax
               	shll	%eax
               	incl	%eax
               	movslq	%eax, %rax
               	movl	(%rsi,%rax,4), %eax
               	movl	%eax, (%rdi,%rdx,4)
               	incq	%rdx
               	cmpl	%ecx, %edx
               	jl	<addr>
               	retq

<both_i32>:
               	pushq	%rbx
               	xorl	%eax, %eax
               	cmpq	$0x10, %rdx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	0x4(%rsi), %r10
               	leaq	(%rdi,%r9), %r8
               	leaq	(%rsi,%r9), %r11
               	addq	%r9, %r11
               	cmpq	%rsi, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdi, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r8
               	leaq	(%rdi,%r9), %r11
               	leaq	(%r10,%r9), %rbx
               	addq	%r9, %rbx
               	cmpq	%r10, %r11
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%rdi, %rbx
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	andq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %r8
               	addq	%rax, %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x1c(%r8), %ymm1
               	vshufps	$0xd8, %ymm1, %ymm0, %ymm0 # ymm0 = ymm0[0,2],ymm1[1,3],ymm0[4,6],ymm1[5,7]
               	vpermq	$0xd8, %ymm0, %ymm0     # ymm0 = ymm0[0,2,1,3]
               	vmovups	0x4(%r8), %ymm1
               	vmovups	0x20(%r8), %ymm2
               	vshufps	$0xd8, %ymm2, %ymm1, %ymm1 # ymm1 = ymm1[0,2],ymm2[1,3],ymm1[4,6],ymm2[5,7]
               	vpermq	$0xd8, %ymm1, %ymm1     # ymm1 = ymm1[0,2,1,3]
               	vpmulld	%ymm1, %ymm0, %ymm0
               	leaq	(%rdi,%rax), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	addq	%rsi, %rcx
               	movl	(%rcx), %r8d
               	imull	0x4(%rcx), %r8d
               	movl	%r8d, (%rdi,%rax,4)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	popq	%rbx
               	retq

<mixed_i32>:
               	xorl	%eax, %eax
               	cmpq	$0x10, %rdx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r8
               	shlq	$0x2, %r8
               	leaq	(%rdi,%r8), %r9
               	leaq	(%rsi,%r8), %r10
               	cmpq	%rsi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%rdi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r9
               	leaq	(%rdi,%r8), %r10
               	leaq	(%rsi,%r8), %r11
               	addq	%r8, %r11
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%rdi, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	andq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %r9
               	vmovups	(%r9), %ymm0
               	leaq	(%rsi,%rax), %r9
               	addq	%rax, %r9
               	vmovups	(%r9), %ymm1
               	vmovups	0x1c(%r9), %ymm2
               	vshufps	$0xd8, %ymm2, %ymm1, %ymm1 # ymm1 = ymm1[0,2],ymm2[1,3],ymm1[4,6],ymm2[5,7]
               	vpermq	$0xd8, %ymm1, %ymm1     # ymm1 = ymm1[0,2,1,3]
               	vpaddd	%ymm1, %ymm0, %ymm0
               	leaq	(%rdi,%rax), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	movq	%rax, %r8
               	shlq	%r8
               	addl	(%rsi,%r8,4), %ecx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<one_i32>:
               	movq	%rdx, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdi,%rax), %rcx
               	addq	%rsi, %rax
               	movl	(%rax), %eax
               	shlq	%rdx
               	addl	(%rsi,%rdx,4), %eax
               	movl	%eax, (%rcx)
               	retq

<even_i16>:
               	xorl	%eax, %eax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	%rcx
               	leaq	(%rdi,%rcx), %r8
               	movslq	%ecx, %rcx
               	movswq	(%rsi,%rcx,2), %rcx
               	movw	%cx, (%r8)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<odd_i16>:
               	movslq	%edx, %rdx
               	cmpl	%ecx, %edx
               	jge	<addr>
               	movq	%rdx, %rax
               	shlq	%rax
               	leaq	(%rdi,%rax), %r8
               	incl	%eax
               	movslq	%eax, %rax
               	movswq	(%rsi,%rax,2), %rax
               	movw	%ax, (%r8)
               	incq	%rdx
               	cmpl	%ecx, %edx
               	jl	<addr>
               	retq

<both_i16>:
               	xorl	%eax, %eax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	$0x2, %rcx
               	addq	%rsi, %rcx
               	movswq	(%rcx), %r8
               	movswq	0x2(%rcx), %rcx
               	imull	%ecx, %r8d
               	movw	%r8w, (%rdi,%rax,2)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<mixed_i16>:
               	xorl	%eax, %eax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	%rcx
               	leaq	(%rdi,%rcx), %r8
               	leaq	(%rsi,%rcx), %r9
               	movswq	(%r9), %r9
               	movswq	(%rsi,%rcx,2), %rcx
               	addl	%r9d, %ecx
               	movw	%cx, (%r8)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<one_i16>:
               	shlq	%rdx
               	leaq	(%rdi,%rdx), %rax
               	leaq	(%rsi,%rdx), %rcx
               	movswq	(%rcx), %rcx
               	movswq	(%rsi,%rdx,2), %rdx
               	addl	%edx, %ecx
               	movw	%cx, (%rax)
               	retq

<even_i8>:
               	xorl	%eax, %eax
               	cmpl	%edx, %eax
               	jge	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	movsbq	(%rsi,%rcx), %rcx
               	movb	%cl, (%rdi,%rax)
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	retq

<odd_i8>:
               	movslq	%edx, %rdx
               	cmpl	%ecx, %edx
               	jge	<addr>
               	movl	%edx, %eax
               	shll	%eax
               	incl	%eax
               	movslq	%eax, %rax
               	movsbq	(%rsi,%rax), %rax
               	movb	%al, (%rdi,%rdx)
               	incq	%rdx
               	cmpl	%ecx, %edx
               	jl	<addr>
               	retq

<both_i8>:
               	xorl	%eax, %eax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	%rcx
               	addq	%rsi, %rcx
               	movsbq	(%rcx), %r8
               	movsbq	0x1(%rcx), %rcx
               	imull	%ecx, %r8d
               	movb	%r8b, (%rdi,%rax)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<mixed_i8>:
               	xorl	%eax, %eax
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movsbq	(%rsi,%rax), %rcx
               	movq	%rax, %r8
               	shlq	%r8
               	movsbq	(%rsi,%r8), %r8
               	addl	%r8d, %ecx
               	movb	%cl, (%rdi,%rax)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	retq

<one_i8>:
               	leaq	(%rdi,%rdx), %rax
               	movsbq	(%rsi,%rdx), %rcx
               	shlq	%rdx
               	movsbq	(%rsi,%rdx), %rdx
               	addl	%edx, %ecx
               	movb	%cl, (%rax)
               	retq

<main>:
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x10, %rsp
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
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x78(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x70(%rsp)
               	movq	0x70(%rsp), %rbx
               	subq	$0x230, %rbx            # imm = 0x230
               	cmpq	$0x0, 0x78(%rsp)
               	jne	<addr>
               	movl	$0x1, %r10d
               	movq	%r10, 0x68(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x78(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x70(%rsp)
               	movq	0x70(%rsp), %rbx
               	subq	$0x118, %rbx            # imm = 0x118
               	cmpq	$0x0, 0x78(%rsp)
               	jne	<addr>
               	movl	$0x1, %r10d
               	movq	%r10, 0x60(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x78(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x70(%rsp)
               	movq	0x70(%rsp), %rbx
               	subq	$0x230, %rbx            # imm = 0x230
               	cmpq	$0x0, 0x78(%rsp)
               	jne	<addr>
               	movl	$0x1, %r10d
               	movq	%r10, 0x58(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x78(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x70(%rsp)
               	movq	0x70(%rsp), %rbx
               	subq	$0x118, %rbx            # imm = 0x118
               	cmpq	$0x0, 0x78(%rsp)
               	jne	<addr>
               	movl	$0x1, %r10d
               	movq	%r10, 0x50(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x70(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x78(%rsp)
               	movq	0x78(%rsp), %rbx
               	subq	$0x8c, %rbx
               	cmpq	$0x0, 0x70(%rsp)
               	jne	<addr>
               	movl	$0x1, %r10d
               	movq	%r10, 0x48(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x78(%rsp)
               	movq	<rip>, %rax # <addr>
               	leaq	(%rax,%rax,2), %rsi
               	xorl	%edi, %edi
               	movl	$0x3, %edx
               	movl	$0x22, %ecx
               	movq	$-0x1, %r8
               	xorl	%r9d, %r9d
               	callq	<addr>
               	movq	%rax, %rbx
               	cmpq	$-0x1, %rbx
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	shlq	%rax
               	leaq	(%rbx,%rax), %rdi
               	xorl	%edx, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x70(%rsp)
               	movq	0x70(%rsp), %rbx
               	subq	$0x46, %rbx
               	cmpq	$0x0, 0x78(%rsp)
               	jne	<addr>
               	movl	$0x1, %ebx
               	movq	0x68(%rsp), %rax
               	orq	0x60(%rsp), %rax
               	orq	0x58(%rsp), %rax
               	orq	0x50(%rsp), %rax
               	orq	0x48(%rsp), %rax
               	orq	%rbx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, (%rsp)
               	leaq	<rip>, %rdi
               	movq	0x68(%rsp), %rsi
               	movq	0x60(%rsp), %rdx
               	movq	0x58(%rsp), %rcx
               	movq	0x50(%rsp), %r8
               	movq	0x48(%rsp), %r9
               	movb	$0x0, %al
               	callq	<addr>
               	movq	0x68(%rsp), %rax
               	orl	0x60(%rsp), %eax
               	orl	0x58(%rsp), %eax
               	orl	0x50(%rsp), %eax
               	orl	0x48(%rsp), %eax
               	orl	%ebx, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %eax
               	movq	0x78(%rsp), %rsi
               	subq	%rax, %rsi
               	imulq	$0x7, %rax, %rcx
               	imulq	$0x1745d175, %rcx, %rdx # imm = 0x1745D175
               	shrq	$0x20, %rdx
               	imull	$0xb, %edx, %edx
               	subl	%edx, %ecx
               	movb	%cl, (%rsi)
               	incq	%rax
               	cmpl	$0x8c, %eax
               	jle	<addr>
               	movl	$0x1, %ebp
               	movq	%rbp, %rax
               	shlq	%rax
               	decq	%rax
               	movq	0x78(%rsp), %r14
               	subq	%rax, %r14
               	movq	0x70(%rsp), %rdi
               	subq	%rbp, %rdi
               	movq	%r14, %rsi
               	movq	%rbp, %rdx
               	callq	<addr>
               	movl	$0x46, %ecx
               	subl	%ebp, %ecx
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	%cs:(%rcx,%rax), %edx
               	movslq	%edx, %rdx
               	movsbq	(%rbx,%rdx), %rdx
               	movl	%eax, %esi
               	shll	%esi
               	movslq	%esi, %rsi
               	movsbq	(%r14,%rsi), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	movq	%rbp, %rax
               	shlq	%rax
               	movq	0x78(%rsp), %r13
               	subq	%rax, %r13
               	movq	0x70(%rsp), %r12
               	subq	%rbp, %r12
               	movl	$0x46, %r15d
               	subl	%ebp, %r15d
               	xorl	%r14d, %r14d
               	cmpl	%ebp, %r14d
               	jge	<addr>
               	movl	$0x40, %eax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0
               	leaq	(%rbx,%rcx), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	$0x40, %rcx
               	jne	<addr>
               	vzeroupper
               	nop
               	cmpl	$0x46, %eax
               	jge	<addr>
               	movb	$0x63, (%rbx,%rax)
               	incq	%rax
               	cmpl	$0x46, %eax
               	jl	<addr>
               	movq	%r12, %rdi
               	movq	%rbp, %rcx
               	movq	%r14, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%r15,%rax), %ecx
               	movslq	%ecx, %rcx
               	movsbq	(%rbx,%rcx), %rdx
               	cmpl	%r14d, %eax
               	jge	<addr>
               	movl	$0x63, %ecx
               	cmpl	%ecx, %edx
               	je	<addr>
               	jmp	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movsbq	(%r13,%rcx), %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incl	%r14d
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	movsbq	(%rbx,%rax), %rsi
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	movsbq	(%r13,%rcx), %rdx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movsbq	(%r13,%rcx), %rcx
               	imull	%ecx, %edx
               	movsbq	%dl, %rcx
               	cmpl	%ecx, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incq	%rbp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	leaq	<rip>, %rbx # <addr>
               	leaq	<rip>, %rbp # <addr>
               	leaq	0x8(%rbp), %r15
               	xorl	%r12d, %r12d
               	xorl	%eax, %eax
               	leaq	(%rax,%rax,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movb	%cl, (%rbp,%rax)
               	movb	%cl, (%rbx,%rax)
               	leaq	0x1(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movb	%cl, 0x1(%rbp,%rax)
               	movb	%cl, 0x1(%rbx,%rax)
               	leaq	0x2(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movb	%cl, 0x2(%rbp,%rax)
               	movb	%cl, 0x2(%rbx,%rax)
               	leaq	0x3(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movb	%cl, 0x3(%rbp,%rax)
               	movb	%cl, 0x3(%rbx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	leaq	%cs:(%rbx,%r12), %rdi
               	leaq	0x8(%rbx), %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	leaq	(%rbp,%r12), %r13
               	xorl	%r14d, %r14d
               	movq	%r13, %rdi
               	movq	%r14, %rdx
               	movq	%r15, %rsi
               	callq	<addr>
               	incq	%r14
               	cmpl	$0x46, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	movsbq	(%rbx,%rax), %rcx
               	movsbq	(%rbp,%rax), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	incq	%r12
               	cmpl	$0x8c, %r12d
               	jle	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	movl	$0x5, %ebx
               	jmp	<addr>
               	movl	$0x4, %ebx
               	jmp	<addr>
               	movl	$0x3, %ebx
               	jmp	<addr>
               	movl	$0x2, %ebx
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x70(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x78(%rsp)
               	jmp	<addr>
               	movl	$0x1, %eax
               	movq	%rax, %rsi
               	negq	%rsi
               	imulq	$0x7, %rax, %rcx
               	imulq	$0x1745d175, %rcx, %rdx # imm = 0x1745D175
               	shrq	$0x20, %rdx
               	imull	$0xb, %edx, %edx
               	subl	%edx, %ecx
               	movq	0x70(%rsp), %r10
               	movw	%cx, (%r10,%rsi,2)
               	incq	%rax
               	cmpl	$0x8c, %eax
               	jle	<addr>
               	movl	$0x1, %ebp
               	movq	%rbp, %rax
               	shlq	%rax
               	leaq	-0x1(%rax), %rcx
               	shlq	%rcx
               	movq	0x70(%rsp), %r14
               	subq	%rcx, %r14
               	movq	0x78(%rsp), %rdi
               	subq	%rax, %rdi
               	movq	%r14, %rsi
               	movq	%rbp, %rdx
               	callq	<addr>
               	movl	$0x46, %ecx
               	subl	%ebp, %ecx
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	%cs:(%rcx,%rax), %edx
               	movslq	%edx, %rdx
               	movswq	(%rbx,%rdx,2), %rdx
               	movl	%eax, %esi
               	shll	%esi
               	movslq	%esi, %rsi
               	movswq	(%r14,%rsi,2), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	movq	%rbp, %rax
               	shlq	%rax
               	shlq	%rax
               	movq	0x70(%rsp), %r13
               	subq	%rax, %r13
               	movq	%rbp, %rax
               	shlq	%rax
               	movq	0x78(%rsp), %r12
               	subq	%rax, %r12
               	movl	$0x46, %r15d
               	subl	%ebp, %r15d
               	xorl	%r14d, %r14d
               	cmpl	%ebp, %r14d
               	jge	<addr>
               	movl	$0x40, %eax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0
               	leaq	(%rbx,%rcx), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	$0x80, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x46, %eax
               	jge	<addr>
               	movw	$0x63, %cs:(%rbx,%rax,2)
               	incq	%rax
               	cmpl	$0x46, %eax
               	jl	<addr>
               	movq	%r12, %rdi
               	movq	%rbp, %rcx
               	movq	%r14, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%r15,%rax), %ecx
               	movslq	%ecx, %rcx
               	movswq	(%rbx,%rcx,2), %rdx
               	cmpl	%r14d, %eax
               	jge	<addr>
               	movl	$0x63, %ecx
               	cmpl	%ecx, %edx
               	je	<addr>
               	jmp	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movswq	(%r13,%rcx,2), %rcx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incl	%r14d
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	movq	%rax, %rcx
               	shlq	%rcx
               	movq	0x78(%rsp), %rdx
               	addq	%rcx, %rdx
               	movswq	-0x8c(%rdx), %rsi
               	movslq	%ecx, %rcx
               	movswq	(%r13,%rcx,2), %rdx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movswq	(%r13,%rcx,2), %rcx
               	imull	%ecx, %edx
               	movswq	%dx, %rcx
               	cmpl	%ecx, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incq	%rbp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	leaq	<rip>, %rbx # <addr>
               	leaq	<rip>, %rbp # <addr>
               	leaq	0x10(%rbp), %r15
               	xorl	%r12d, %r12d
               	xorl	%eax, %eax
               	leaq	(%rax,%rax,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movw	%cx, (%rbp,%rax,2)
               	movw	%cx, (%rbx,%rax,2)
               	leaq	0x1(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movw	%cx, 0x2(%rbp,%rax,2)
               	movw	%cx, 0x2(%rbx,%rax,2)
               	leaq	0x2(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movw	%cx, 0x4(%rbp,%rax,2)
               	movw	%cx, 0x4(%rbx,%rax,2)
               	leaq	0x3(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movw	%cx, 0x6(%rbp,%rax,2)
               	movw	%cx, 0x6(%rbx,%rax,2)
               	addq	$0x4, %rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	movq	%r12, %r14
               	shlq	%r14
               	leaq	(%rbx,%r14), %rdi
               	leaq	0x10(%rbx), %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	leaq	%cs:(%rbp,%r14), %r13
               	xorl	%r14d, %r14d
               	movq	%r13, %rdi
               	movq	%r14, %rdx
               	movq	%r15, %rsi
               	callq	<addr>
               	incq	%r14
               	cmpl	$0x46, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	movswq	(%rbx,%rax,2), %rcx
               	movswq	(%rbp,%rax,2), %rdx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	incq	%r12
               	cmpl	$0x8c, %r12d
               	jle	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x48(%rsp)
               	jmp	<addr>
               	movl	$0x5, %r10d
               	movq	%r10, 0x48(%rsp)
               	jmp	<addr>
               	movl	$0x4, %r10d
               	movq	%r10, 0x48(%rsp)
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	%r10, 0x48(%rsp)
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	%r10, 0x48(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x78(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x70(%rsp)
               	jmp	<addr>
               	movl	$0x1, %eax
               	movq	%rax, %rsi
               	negq	%rsi
               	imulq	$0x7, %rax, %rcx
               	imulq	$0x1745d175, %rcx, %rdx # imm = 0x1745D175
               	shrq	$0x20, %rdx
               	imull	$0xb, %edx, %edx
               	subl	%edx, %ecx
               	movq	0x78(%rsp), %r10
               	movl	%ecx, (%r10,%rsi,4)
               	incq	%rax
               	cmpl	$0x8c, %eax
               	jle	<addr>
               	movl	$0x1, %ebp
               	movq	%rbp, %rax
               	shlq	%rax
               	decq	%rax
               	shlq	$0x2, %rax
               	movq	0x78(%rsp), %r14
               	subq	%rax, %r14
               	movq	%rbp, %rax
               	shlq	$0x2, %rax
               	movq	0x70(%rsp), %rdi
               	subq	%rax, %rdi
               	movq	%r14, %rsi
               	movq	%rbp, %rdx
               	callq	<addr>
               	movl	$0x46, %ecx
               	subl	%ebp, %ecx
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	%cs:(%rcx,%rax), %edx
               	movslq	%edx, %rdx
               	movl	(%rbx,%rdx,4), %edx
               	movl	%eax, %esi
               	shll	%esi
               	movslq	%esi, %rsi
               	cmpl	(%r14,%rsi,4), %edx
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	movq	%rbp, %rax
               	shlq	%rax
               	shlq	$0x2, %rax
               	movq	0x78(%rsp), %r13
               	subq	%rax, %r13
               	movq	%rbp, %rax
               	shlq	$0x2, %rax
               	movq	0x70(%rsp), %r12
               	subq	%rax, %r12
               	movl	$0x46, %r15d
               	subl	%ebp, %r15d
               	xorl	%r14d, %r14d
               	cmpl	%ebp, %r14d
               	jge	<addr>
               	movl	$0x40, %eax
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0
               	leaq	(%rbx,%rcx), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	$0x100, %rcx            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x46, %eax
               	jge	<addr>
               	movl	$0x63, (%rbx,%rax,4)
               	incq	%rax
               	cmpl	$0x46, %eax
               	jl	<addr>
               	movq	%r12, %rdi
               	movq	%rbp, %rcx
               	movq	%r14, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%r15,%rax), %ecx
               	movslq	%ecx, %rcx
               	movl	(%rbx,%rcx,4), %edx
               	cmpl	%r14d, %eax
               	jge	<addr>
               	movl	$0x63, %ecx
               	cmpl	%ecx, %edx
               	je	<addr>
               	jmp	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movl	(%r13,%rcx,4), %ecx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incl	%r14d
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	movl	%cs:(%rbx,%rax,4), %esi
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	movl	(%r13,%rcx,4), %edx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	imull	(%r13,%rcx,4), %edx
               	cmpl	%edx, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incq	%rbp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	leaq	<rip>, %rbx # <addr>
               	leaq	<rip>, %rbp # <addr>
               	leaq	0x20(%rbp), %r15
               	xorl	%r12d, %r12d
               	xorl	%eax, %eax
               	leaq	(%rax,%rax,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movl	%ecx, (%rbp,%rax,4)
               	movl	%ecx, (%rbx,%rax,4)
               	leaq	0x1(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movl	%ecx, 0x4(%rbp,%rax,4)
               	movl	%ecx, 0x4(%rbx,%rax,4)
               	leaq	0x2(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movl	%ecx, 0x8(%rbp,%rax,4)
               	movl	%ecx, 0x8(%rbx,%rax,4)
               	leaq	0x3(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imull	$0xd, %edx, %edx
               	subl	%edx, %ecx
               	movl	%ecx, 0xc(%rbp,%rax,4)
               	movl	%ecx, 0xc(%rbx,%rax,4)
               	addq	$0x4, %rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	movq	%r12, %r14
               	shlq	$0x2, %r14
               	leaq	(%rbx,%r14), %rdi
               	leaq	0x20(%rbx), %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	leaq	(%rbp,%r14), %r13
               	xorl	%r14d, %r14d
               	movq	%r13, %rdi
               	movq	%r14, %rdx
               	movq	%r15, %rsi
               	callq	<addr>
               	incq	%r14
               	cmpl	$0x46, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	(%rbx,%rax,4), %ecx
               	cmpl	(%rbp,%rax,4), %ecx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	incq	%r12
               	cmpl	$0x8c, %r12d
               	jle	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x50(%rsp)
               	jmp	<addr>
               	movl	$0x5, %r10d
               	movq	%r10, 0x50(%rsp)
               	jmp	<addr>
               	movl	$0x4, %r10d
               	movq	%r10, 0x50(%rsp)
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	%r10, 0x50(%rsp)
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	%r10, 0x50(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x70(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x78(%rsp)
               	jmp	<addr>
               	movl	$0x1, %eax
               	movq	%rax, %rsi
               	negq	%rsi
               	imulq	$0x7, %rax, %rcx
               	imulq	$0x1745d175, %rcx, %rdx # imm = 0x1745D175
               	shrq	$0x20, %rdx
               	imulq	$0xb, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	0x78(%rsp), %r10
               	movq	%rcx, (%r10,%rsi,8)
               	incq	%rax
               	cmpl	$0x8c, %eax
               	jle	<addr>
               	movl	$0x1, %ebp
               	movq	%rbp, %rax
               	shlq	%rax
               	decq	%rax
               	shlq	$0x3, %rax
               	movq	0x78(%rsp), %r14
               	subq	%rax, %r14
               	movq	%rbp, %rax
               	shlq	$0x3, %rax
               	movq	0x70(%rsp), %rdi
               	subq	%rax, %rdi
               	movq	%r14, %rsi
               	movq	%rbp, %rdx
               	callq	<addr>
               	movl	$0x46, %ecx
               	subl	%ebp, %ecx
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	%cs:(%rcx,%rax), %edx
               	movslq	%edx, %rdx
               	movq	(%rbx,%rdx,8), %rdx
               	movl	%eax, %esi
               	shll	%esi
               	movslq	%esi, %rsi
               	cmpq	(%r14,%rsi,8), %rdx
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	movq	%rbp, %rax
               	shlq	%rax
               	shlq	$0x3, %rax
               	movq	0x78(%rsp), %r13
               	subq	%rax, %r13
               	movq	%rbp, %rax
               	shlq	$0x3, %rax
               	movq	0x70(%rsp), %r12
               	subq	%rax, %r12
               	movl	$0x46, %r15d
               	subl	%ebp, %r15d
               	xorl	%r14d, %r14d
               	cmpl	%ebp, %r14d
               	jge	<addr>
               	movl	$0x44, %eax
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0
               	leaq	(%rbx,%rcx), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	$0x220, %rcx            # imm = 0x220
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x46, %eax
               	jge	<addr>
               	movq	$0x63, (%rbx,%rax,8)
               	incq	%rax
               	cmpl	$0x46, %eax
               	jl	<addr>
               	movq	%r12, %rdi
               	movq	%rbp, %rcx
               	movq	%r14, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%r15,%rax), %ecx
               	movslq	%ecx, %rcx
               	movq	(%rbx,%rcx,8), %rdx
               	cmpl	%r14d, %eax
               	jge	<addr>
               	movl	$0x63, %ecx
               	cmpq	%rcx, %rdx
               	je	<addr>
               	jmp	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	movq	(%r13,%rcx,8), %rcx
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incl	%r14d
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	movq	%cs:(%rbx,%rax,8), %rsi
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	movq	(%r13,%rcx,8), %rdx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	imulq	(%r13,%rcx,8), %rdx
               	cmpq	%rdx, %rsi
               	jne	<addr>
               	incq	%rax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incq	%rbp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	leaq	<rip>, %rbx # <addr>
               	leaq	<rip>, %rbp # <addr>
               	leaq	0x40(%rbp), %r15
               	xorl	%r12d, %r12d
               	xorl	%eax, %eax
               	leaq	(%rax,%rax,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, (%rbp,%rax,8)
               	movq	%rcx, (%rbx,%rax,8)
               	leaq	0x1(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, 0x8(%rbp,%rax,8)
               	movq	%rcx, 0x8(%rbx,%rax,8)
               	leaq	0x2(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, 0x10(%rbp,%rax,8)
               	movq	%rcx, 0x10(%rbx,%rax,8)
               	leaq	0x3(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	%rcx, 0x18(%rbp,%rax,8)
               	movq	%rcx, 0x18(%rbx,%rax,8)
               	addq	$0x4, %rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	movq	%r12, %r14
               	shlq	$0x3, %r14
               	leaq	(%rbx,%r14), %rdi
               	leaq	0x40(%rbx), %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	leaq	(%rbp,%r14), %r13
               	xorl	%r14d, %r14d
               	movq	%r13, %rdi
               	movq	%r14, %rdx
               	movq	%r15, %rsi
               	callq	<addr>
               	incq	%r14
               	cmpl	$0x46, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	(%rbx,%rax,8), %rcx
               	cmpq	(%rbp,%rax,8), %rcx
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	incq	%r12
               	cmpl	$0x8c, %r12d
               	jle	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x58(%rsp)
               	jmp	<addr>
               	movl	$0x5, %r10d
               	movq	%r10, 0x58(%rsp)
               	jmp	<addr>
               	movl	$0x4, %r10d
               	movq	%r10, 0x58(%rsp)
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	%r10, 0x58(%rsp)
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	%r10, 0x58(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x70(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x78(%rsp)
               	jmp	<addr>
               	movl	$0x1, %eax
               	movq	%rax, %rsi
               	negq	%rsi
               	imulq	$0x7, %rax, %rcx
               	imulq	$0x1745d175, %rcx, %rdx # imm = 0x1745D175
               	shrq	$0x20, %rdx
               	imulq	$0xb, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2ss	%rcx, %xmm0, %xmm0
               	movq	0x78(%rsp), %r10
               	vmovss	%xmm0, (%r10,%rsi,4)
               	incq	%rax
               	cmpl	$0x8c, %eax
               	jle	<addr>
               	movl	$0x1, %ebp
               	movq	%rbp, %rax
               	shlq	%rax
               	decq	%rax
               	shlq	$0x2, %rax
               	movq	0x78(%rsp), %r14
               	subq	%rax, %r14
               	movq	%rbp, %rax
               	shlq	$0x2, %rax
               	movq	0x70(%rsp), %rdi
               	subq	%rax, %rdi
               	movq	%r14, %rsi
               	movq	%rbp, %rdx
               	callq	<addr>
               	movl	$0x46, %ecx
               	subl	%ebp, %ecx
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%rcx,%rax), %edx
               	movslq	%edx, %rdx
               	vmovss	(%rbx,%rdx,4), %xmm0
               	movl	%eax, %edx
               	shll	%edx
               	movslq	%edx, %rdx
               	vmovss	(%r14,%rdx,4), %xmm1
               	vucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	movq	%rbp, %rax
               	shlq	%rax
               	shlq	$0x2, %rax
               	movq	0x78(%rsp), %r13
               	subq	%rax, %r13
               	movq	%rbp, %rax
               	shlq	$0x2, %rax
               	movq	0x70(%rsp), %r12
               	subq	%rax, %r12
               	movl	$0x46, %r15d
               	subl	%ebp, %r15d
               	xorl	%r14d, %r14d
               	cmpl	%ebp, %r14d
               	jge	<addr>
               	movl	$0x40, %eax
               	xorl	%ecx, %ecx
               	vmovss	<rip>, %xmm0
               	vbroadcastss	%xmm0, %ymm0
               	leaq	(%rbx,%rcx), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	$0x100, %rcx            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x46, %eax
               	jge	<addr>
               	movl	$0x42c60000, (%rbx,%rax,4) # imm = 0x42C60000
               	incq	%rax
               	cmpl	$0x46, %eax
               	jl	<addr>
               	movq	%r12, %rdi
               	movq	%rbp, %rcx
               	movq	%r14, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%r15,%rax), %ecx
               	movslq	%ecx, %rcx
               	vmovss	(%rbx,%rcx,4), %xmm1
               	cmpl	%r14d, %eax
               	jge	<addr>
               	movl	$0x42c60000, %r11d      # imm = 0x42C60000
               	vmovq	%r11, %xmm0
               	vucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	jmp	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	vmovss	(%r13,%rcx,4), %xmm0
               	vucomiss	%xmm0, %xmm1
               	jp	<addr>
               	jne	<addr>
               	incl	%eax
               	nopl	(%rax,%rax)
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incl	%r14d
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	vmovss	(%rbx,%rax,4), %xmm0
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	vmovss	(%r13,%rcx,4), %xmm1
               	incl	%ecx
               	movslq	%ecx, %rcx
               	vmulss	(%r13,%rcx,4), %xmm1, %xmm1
               	vucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incq	%rbp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	leaq	<rip>, %rbx # <addr>
               	leaq	<rip>, %rbp # <addr>
               	leaq	0x20(%rbp), %r15
               	xorl	%r12d, %r12d
               	xorl	%eax, %eax
               	leaq	(%rax,%rax,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2ss	%rcx, %xmm0, %xmm0
               	vmovss	%xmm0, (%rbp,%rax,4)
               	vmovss	%xmm0, (%rbx,%rax,4)
               	leaq	0x1(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2ss	%rcx, %xmm0, %xmm0
               	vmovss	%xmm0, 0x4(%rbp,%rax,4)
               	vmovss	%xmm0, 0x4(%rbx,%rax,4)
               	leaq	0x2(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2ss	%rcx, %xmm0, %xmm0
               	vmovss	%xmm0, 0x8(%rbp,%rax,4)
               	vmovss	%xmm0, 0x8(%rbx,%rax,4)
               	leaq	0x3(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2ss	%rcx, %xmm0, %xmm0
               	vmovss	%xmm0, 0xc(%rbp,%rax,4)
               	vmovss	%xmm0, 0xc(%rbx,%rax,4)
               	addq	$0x4, %rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	movq	%r12, %r14
               	shlq	$0x2, %r14
               	leaq	(%rbx,%r14), %rdi
               	leaq	0x20(%rbx), %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	leaq	(%rbp,%r14), %r13
               	xorl	%r14d, %r14d
               	movq	%r13, %rdi
               	movq	%r14, %rdx
               	movq	%r15, %rsi
               	callq	<addr>
               	incq	%r14
               	cmpl	$0x46, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	vmovss	(%rbx,%rax,4), %xmm0
               	vmovss	(%rbp,%rax,4), %xmm1
               	vucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	incq	%r12
               	cmpl	$0x8c, %r12d
               	jle	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x60(%rsp)
               	jmp	<addr>
               	movl	$0x5, %r10d
               	movq	%r10, 0x60(%rsp)
               	jmp	<addr>
               	movl	$0x4, %r10d
               	movq	%r10, 0x60(%rsp)
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	%r10, 0x60(%rsp)
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	%r10, 0x60(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x70(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x78(%rsp)
               	jmp	<addr>
               	movl	$0x1, %eax
               	movq	%rax, %rsi
               	negq	%rsi
               	imulq	$0x7, %rax, %rcx
               	imulq	$0x1745d175, %rcx, %rdx # imm = 0x1745D175
               	shrq	$0x20, %rdx
               	imulq	$0xb, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	movq	0x78(%rsp), %r10
               	vmovsd	%xmm0, (%r10,%rsi,8)
               	incq	%rax
               	cmpl	$0x8c, %eax
               	jle	<addr>
               	movl	$0x1, %ebp
               	movq	%rbp, %rax
               	shlq	%rax
               	decq	%rax
               	shlq	$0x3, %rax
               	movq	0x78(%rsp), %r14
               	subq	%rax, %r14
               	movq	%rbp, %rax
               	shlq	$0x3, %rax
               	movq	0x70(%rsp), %rdi
               	subq	%rax, %rdi
               	movq	%r14, %rsi
               	movq	%rbp, %rdx
               	callq	<addr>
               	movl	$0x46, %ecx
               	subl	%ebp, %ecx
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%rcx,%rax), %edx
               	movslq	%edx, %rdx
               	vmovq	(%rbx,%rdx,8), %xmm0
               	movl	%eax, %edx
               	shll	%edx
               	movslq	%edx, %rdx
               	vmovq	(%r14,%rdx,8), %xmm1
               	vucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	movq	%rbp, %rax
               	shlq	%rax
               	shlq	$0x3, %rax
               	movq	0x78(%rsp), %r13
               	subq	%rax, %r13
               	movq	%rbp, %rax
               	shlq	$0x3, %rax
               	movq	0x70(%rsp), %r12
               	subq	%rax, %r12
               	movl	$0x46, %r15d
               	subl	%ebp, %r15d
               	xorl	%r14d, %r14d
               	cmpl	%ebp, %r14d
               	jge	<addr>
               	movl	$0x44, %eax
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0
               	vbroadcastsd	%xmm0, %ymm0
               	leaq	(%rbx,%rcx), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	$0x220, %rcx            # imm = 0x220
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x46, %eax
               	jge	<addr>
               	movabsq	$0x4058c00000000000, %rcx # imm = 0x4058C00000000000
               	vmovq	%rcx, %xmm14
               	vmovsd	%xmm14, (%rbx,%rax,8)
               	incq	%rax
               	cmpl	$0x46, %eax
               	jl	<addr>
               	movq	%r12, %rdi
               	movq	%rbp, %rcx
               	movq	%r14, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%r15,%rax), %ecx
               	movslq	%ecx, %rcx
               	vmovq	(%rbx,%rcx,8), %xmm1
               	cmpl	%r14d, %eax
               	jge	<addr>
               	movabsq	$0x4058c00000000000, %r11 # imm = 0x4058C00000000000
               	vmovq	%r11, %xmm0
               	vucomisd	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	jmp	<addr>
               	movl	%eax, %ecx
               	shll	%ecx
               	incl	%ecx
               	movslq	%ecx, %rcx
               	vmovq	(%r13,%rcx,8), %xmm0
               	vucomisd	%xmm0, %xmm1
               	jp	<addr>
               	jne	<addr>
               	incl	%eax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incl	%r14d
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rdx
               	movq	%r13, %rsi
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	vmovq	(%rbx,%rax,8), %xmm0
               	movl	%eax, %ecx
               	shll	%ecx
               	movslq	%ecx, %rcx
               	vmovq	(%r13,%rcx,8), %xmm1
               	incl	%ecx
               	movslq	%ecx, %rcx
               	vmulsd	(%r13,%rcx,8), %xmm1, %xmm1
               	vucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	incq	%rbp
               	cmpl	$0x46, %ebp
               	jle	<addr>
               	leaq	<rip>, %rbx # <addr>
               	leaq	<rip>, %rbp # <addr>
               	leaq	0x40(%rbp), %r15
               	xorl	%r12d, %r12d
               	xorl	%eax, %eax
               	leaq	(%rax,%rax,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	vmovsd	%xmm0, (%rbp,%rax,8)
               	vmovsd	%xmm0, (%rbx,%rax,8)
               	leaq	0x1(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x8(%rbp,%rax,8)
               	vmovsd	%xmm0, 0x8(%rbx,%rax,8)
               	leaq	0x2(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x10(%rbp,%rax,8)
               	vmovsd	%xmm0, 0x10(%rbx,%rax,8)
               	leaq	0x3(%rax), %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	vmovsd	%xmm0, 0x18(%rbp,%rax,8)
               	vmovsd	%xmm0, 0x18(%rbx,%rax,8)
               	addq	$0x4, %rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	movq	%r12, %r14
               	shlq	$0x3, %r14
               	leaq	(%rbx,%r14), %rdi
               	leaq	0x40(%rbx), %rsi
               	movl	$0x46, %edx
               	callq	<addr>
               	leaq	(%rbp,%r14), %r13
               	xorl	%r14d, %r14d
               	movq	%r13, %rdi
               	movq	%r14, %rdx
               	movq	%r15, %rsi
               	callq	<addr>
               	incq	%r14
               	cmpl	$0x46, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	vmovq	(%rbx,%rax,8), %xmm0
               	vmovq	(%rbp,%rax,8), %xmm1
               	vucomisd	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x118, %eax            # imm = 0x118
               	jl	<addr>
               	incq	%r12
               	cmpl	$0x8c, %r12d
               	jle	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x68(%rsp)
               	jmp	<addr>
               	movl	$0x5, %r10d
               	movq	%r10, 0x68(%rsp)
               	jmp	<addr>
               	movl	$0x4, %r10d
               	movq	%r10, 0x68(%rsp)
               	jmp	<addr>
               	movl	$0x3, %r10d
               	movq	%r10, 0x68(%rsp)
               	jmp	<addr>
               	movl	$0x2, %r10d
               	movq	%r10, 0x68(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x70(%rsp)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	%rax
               	leaq	(%rbx,%rax), %r10
               	movq	%r10, 0x78(%rsp)
               	jmp	<addr>
