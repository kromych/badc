
vectorize_loop_reuse.x64:	file format elf64-x86-64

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

<columns>:
               	testl	%r8d, %r8d
               	jle	<addr>
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdx, 0x48(%rsp)
               	movslq	%r8d, %rbp
               	movslq	%ecx, %rdx
               	xorl	%r9d, %r9d
               	movq	%rdx, %rbx
               	andq	$-0x8, %rbx
               	movq	%rbx, %r15
               	shlq	$0x3, %r15
               	movl	%edx, %r8d
               	andl	$0x7, %r8d
               	movq	0x48(%rsp), %r10
               	vmovq	(%r10,%r9,8), %xmm0
               	xorl	%eax, %eax
               	leaq	-0x8(%rdx), %rcx
               	movl	%r9d, %r14d
               	shll	$0x5, %r14d
               	cmpq	$0x7ffffff7, %rcx       # imm = 0x7FFFFFF7
               	ja	<addr>
               	movq	%r9, %rcx
               	shlq	$0x5, %rcx
               	shlq	$0x3, %rcx
               	leaq	(%rsi,%rcx), %r13
               	leaq	(%rdi,%r15), %rcx
               	leaq	(%r13,%r15), %r10
               	cmpq	%r13, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rdi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movq	%r14, 0x30(%rsp)
               	xorl	%eax, %eax
               	vbroadcastsd	%xmm0, %ymm1
               	leaq	0x1(%r9), %r14
               	leaq	-0x2(%rbp), %rcx
               	cmpq	$0x7ffffffd, %rcx       # imm = 0x7FFFFFFD
               	setbe	%cl
               	movzbq	%cl, %rcx
               	cmpq	$0x7ffffffd, %r9        # imm = 0x7FFFFFFD
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	testl	%r8d, %r8d
               	sete	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	movq	%r14, %r10
               	shlq	$0x5, %r10
               	shlq	$0x3, %r10
               	leaq	(%rsi,%r10), %r12
               	leaq	-0x1(%r15), %r10
               	movq	%r10, 0x40(%rsp)
               	movq	%r12, %r10
               	subq	%rdi, %r10
               	movq	%r10, %r11
               	addq	0x40(%rsp), %r11
               	movq	%r11, 0x38(%rsp)
               	movq	%r15, %r10
               	addq	0x40(%rsp), %r10
               	movq	%r10, 0x40(%rsp)
               	movq	0x38(%rsp), %r10
               	cmpq	0x40(%rsp), %r10
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	shlq	$0x3, %r14
               	movq	0x48(%rsp), %r11
               	addq	%r14, %r11
               	movl	$0x8, %r10d
               	decq	%r10
               	subq	%rdi, %r11
               	addq	%r10, %r11
               	addq	%r15, %r10
               	cmpq	%r10, %r11
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movq	0x48(%rsp), %r10
               	vmovq	0x8(%r10,%r9,8), %xmm0
               	vbroadcastsd	%xmm0, %ymm0
               	xorl	%eax, %eax
               	leaq	(%rdi,%rax), %rcx
               	vmovups	(%rcx), %ymm2
               	leaq	(%r13,%rax), %r10
               	vmulpd	(%r10), %ymm1, %ymm3
               	vaddpd	%ymm3, %ymm2, %ymm2
               	leaq	(%r12,%rax), %r11
               	vmulpd	(%r11), %ymm0, %ymm3
               	vaddpd	%ymm3, %ymm2, %ymm2
               	vmovups	%ymm2, (%rcx)
               	vmovups	0x20(%rcx), %ymm2
               	vmulpd	0x20(%r10), %ymm1, %ymm3
               	vaddpd	%ymm3, %ymm2, %ymm2
               	vmulpd	0x20(%r11), %ymm0, %ymm3
               	vaddpd	%ymm3, %ymm2, %ymm2
               	vmovups	%ymm2, 0x20(%rcx)
               	addq	$0x40, %rax
               	cmpq	%r15, %rax
               	jne	<addr>
               	vzeroupper
               	addq	$0x2, %r9
               	subq	$0x2, %rbp
               	testl	%ebp, %ebp
               	jg	<addr>
               	jmp	<addr>
               	leaq	(%rdi,%rax), %rcx
               	vmovups	(%rcx), %ymm2
               	leaq	(%r13,%rax), %r10
               	vmulpd	(%r10), %ymm1, %ymm3
               	vaddpd	%ymm3, %ymm2, %ymm2
               	vmovups	%ymm2, (%rcx)
               	vmovups	0x20(%rcx), %ymm2
               	vmulpd	0x20(%r10), %ymm1, %ymm3
               	vaddpd	%ymm3, %ymm2, %ymm2
               	vmovups	%ymm2, 0x20(%rcx)
               	addq	$0x40, %rax
               	cmpq	%r15, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%r8, %rcx
               	movq	%rbx, %rax
               	movq	0x30(%rsp), %r14
               	testl	%ecx, %ecx
               	jle	<addr>
               	vmovq	(%rdi,%rax,8), %xmm1
               	leal	%cs:(%r14,%rax), %r10d
               	movslq	%r10d, %r10
               	vmulsd	(%rsi,%r10,8), %xmm0, %xmm2
               	addsd	%xmm2, %xmm1
               	vmovsd	%xmm1, (%rdi,%rax,8)
               	incq	%rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jg	<addr>
               	jmp	<addr>
               	movq	%rdx, %rcx
               	testl	%ecx, %ecx
               	jg	<addr>
               	incq	%r9
               	decq	%rbp
               	testl	%ebp, %ebp
               	jg	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
               	retq

<neighbors>:
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movslq	%edx, %rdx
               	xorl	%eax, %eax
               	cmpl	$0x8, %edx
               	jl	<addr>
               	movq	%rdx, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r8
               	shlq	$0x3, %r8
               	leaq	0x10(%rsi), %r9
               	leaq	0x8(%rsi), %r10
               	leaq	0x18(%rsi), %r11
               	leaq	(%rdi,%r8), %rbx
               	leaq	(%rsi,%r8), %rbp
               	cmpq	%rsi, %rbx
               	setbe	%bl
               	movzbq	%bl, %rbx
               	cmpq	%rdi, %rbp
               	setbe	%bpl
               	movzbq	%bpl, %rbp
               	orq	%rbp, %rbx
               	leaq	(%rdi,%r8), %rbp
               	leaq	(%r9,%r8), %r14
               	cmpq	%r9, %rbp
               	setbe	%bpl
               	movzbq	%bpl, %rbp
               	cmpq	%rdi, %r14
               	setbe	%r14b
               	movzbq	%r14b, %r14
               	orq	%r14, %rbp
               	andq	%rbp, %rbx
               	leaq	(%rdi,%r8), %rbp
               	leaq	(%r10,%r8), %r14
               	cmpq	%r10, %rbp
               	setbe	%bpl
               	movzbq	%bpl, %rbp
               	cmpq	%rdi, %r14
               	setbe	%r14b
               	movzbq	%r14b, %r14
               	orq	%r14, %rbp
               	andq	%rbp, %rbx
               	leaq	(%rdi,%r8), %rbp
               	leaq	(%r11,%r8), %r14
               	cmpq	%r11, %rbp
               	setbe	%bpl
               	movzbq	%bpl, %rbp
               	cmpq	%rdi, %r14
               	setbe	%r14b
               	movzbq	%r14b, %r14
               	orq	%r14, %rbp
               	andq	%rbp, %rbx
               	testq	%rbx, %rbx
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rsi,%rax), %rbx
               	vmovups	(%rbx), %ymm0
               	vaddpd	(%r9,%rax), %ymm0, %ymm0
               	vaddpd	(%r10,%rax), %ymm0, %ymm0
               	vaddpd	(%r11,%rax), %ymm0, %ymm0
               	leaq	(%rdi,%rax), %rbx
               	vmovups	%ymm0, (%rbx)
               	addq	$0x20, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpl	%edx, %eax
               	jge	<addr>
               	vmovq	(%rsi,%rax,8), %xmm0
               	leal	0x2(%rax), %ecx
               	movslq	%ecx, %rcx
               	vaddsd	(%rsi,%rcx,8), %xmm0, %xmm0
               	leaq	0x1(%rax), %rcx
               	vaddsd	0x8(%rsi,%rax,8), %xmm0, %xmm0
               	leal	0x3(%rax), %r8d
               	movslq	%r8d, %r8
               	vaddsd	(%rsi,%r8,8), %xmm0, %xmm0
               	vmovsd	%xmm0, (%rdi,%rax,8)
               	movq	%rcx, %rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq

<pair>:
               	pushq	%rbx
               	movslq	%ecx, %rcx
               	xorl	%eax, %eax
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	movq	%rcx, %r8
               	andq	$-0x4, %r8
               	movq	%r8, %r9
               	shlq	$0x3, %r9
               	leaq	(%rdi,%r9), %r10
               	leaq	(%rdx,%r9), %r11
               	cmpq	%rdx, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	cmpq	%rdi, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	orq	%r11, %r10
               	leaq	(%rdi,%r9), %r11
               	leaq	(%rsi,%r9), %rbx
               	cmpq	%rsi, %r11
               	setbe	%r11b
               	movzbq	%r11b, %r11
               	cmpq	%rdi, %rbx
               	setbe	%bl
               	movzbq	%bl, %rbx
               	orq	%rbx, %r11
               	andq	%r11, %r10
               	testq	%r10, %r10
               	je	<addr>
               	xorl	%eax, %eax
               	vbroadcastsd	%xmm0, %ymm2
               	vbroadcastsd	%xmm1, %ymm3
               	vmulpd	(%rsi,%rax), %ymm2, %ymm5
               	leaq	(%rdi,%rax), %r10
               	vmovups	(%r10), %ymm6
               	vaddpd	%ymm5, %ymm6, %ymm5
               	vmulpd	(%rdx,%rax), %ymm3, %ymm4
               	vaddpd	%ymm4, %ymm5, %ymm4
               	vmovups	%ymm4, (%r10)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%r8, %rax
               	cmpl	%ecx, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm2
               	vmulsd	(%rsi,%rax,8), %xmm0, %xmm3
               	vaddsd	(%rdi,%rax,8), %xmm3, %xmm3
               	vmulsd	%xmm2, %xmm1, %xmm2
               	vaddsd	%xmm2, %xmm3, %xmm2
               	vmovsd	%xmm2, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	%ecx, %eax
               	jl	<addr>
               	popq	%rbx
               	retq

<main>:
               	subq	$0x428, %rsp            # imm = 0x428
               	leaq	0x20(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	movups	%xmm14, 0x30(%rax)
               	movups	%xmm14, 0x40(%rax)
               	movups	%xmm14, 0x50(%rax)
               	movups	%xmm14, 0x60(%rax)
               	movups	%xmm14, 0x70(%rax)
               	movups	%xmm14, 0x80(%rax)
               	movups	%xmm14, 0x90(%rax)
               	movups	%xmm14, 0xa0(%rax)
               	movups	%xmm14, 0xb0(%rax)
               	movups	%xmm14, 0xc0(%rax)
               	movups	%xmm14, 0xd0(%rax)
               	movups	%xmm14, 0xe0(%rax)
               	movups	%xmm14, 0xf0(%rax)
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	xorl	%eax, %eax
               	leaq	0x120(%rsp), %rcx
               	leaq	0x1(%rax), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	movsd	%xmm0, 0x120(%rsp,%rax,8)
               	leaq	0x2(%rax), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	movsd	%xmm0, 0x128(%rsp,%rax,8)
               	leaq	0x3(%rax), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	movsd	%xmm0, 0x130(%rsp,%rax,8)
               	leaq	0x4(%rax), %rdx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rdx, %xmm0
               	movsd	%xmm0, 0x138(%rsp,%rax,8)
               	movq	%rdx, %rax
               	cmpl	$0x60, %eax
               	jl	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	0x120(%rsp), %rsi
               	leaq	0x8(%rsp), %rdx
               	movl	$0x20, %ecx
               	movl	$0x3, %r8d
               	callq	<addr>
               	movsd	0x20(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x118(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x20(%rsp)
               	movq	$0x0, 0x28(%rsp)
               	leaq	0x20(%rsp), %rdi
               	leaq	0x120(%rsp), %rsi
               	leaq	0x20(%rsp), %rdx
               	movl	$0x20, %ecx
               	movl	$0x2, %r8d
               	callq	<addr>
               	movsd	0x20(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x28(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	leaq	0x20(%rsp), %rdi
               	leaq	0x120(%rsp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movsd	0x20(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x118(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	leaq	0x120(%rsp), %rsi
               	leaq	0x100(%rsi), %rdx
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	leaq	0x20(%rsp), %rdi
               	movl	$0x20, %ecx
               	callq	<addr>
               	movsd	0x20(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	0x118(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
               	xorl	%eax, %eax
               	addq	$0x428, %rsp            # imm = 0x428
               	retq
