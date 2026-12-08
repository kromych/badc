
early_return_before_frame.x64:	file format elf64-x86-64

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

<fib>:
               	cmpl	$0x2, %edi
               	jl	<addr>
               	pushq	%rax
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movslq	%edi, %r13
               	xorl	%r14d, %r14d
               	leaq	-0x1(%r13), %rbx
               	xorl	%r12d, %r12d
               	nop
               	cmpl	$0x2, %ebx
               	jl	<addr>
               	leaq	-0x1(%rbx), %rdi
               	callq	<addr>
               	subq	$0x2, %rbx
               	addq	%rax, %r12
               	cmpl	$0x2, %ebx
               	jge	<addr>
               	leaq	(%r12,%rbx), %rax
               	subq	$0x2, %r13
               	addq	%rax, %r14
               	cmpl	$0x2, %r13d
               	jge	<addr>
               	leaq	(%r14,%r13), %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r11
               	retq
               	movslq	%edi, %rax
               	retq

<qs>:
               	cmpl	%edx, %esi
               	jge	<addr>
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r12
               	movq	%rdx, %r13
               	leaq	(%rsi,%r13), %rax
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rcx, %rax
               	sarq	%rax
               	movq	(%r12,%rax,8), %rax
               	movq	%r13, %rdx
               	movq	%rsi, %rbx
               	cmpl	%edx, %ebx
               	jg	<addr>
               	movslq	%ebx, %rcx
               	movq	(%r12,%rcx,8), %rdi
               	cmpq	%rax, %rdi
               	jge	<addr>
               	incq	%rbx
               	movslq	%ebx, %rcx
               	movq	(%r12,%rcx,8), %rdi
               	cmpq	%rax, %rdi
               	jl	<addr>
               	movslq	%edx, %rdi
               	movq	(%r12,%rdi,8), %r8
               	nopl	(%rax,%rax)
               	cmpq	%rax, %r8
               	jle	<addr>
               	decq	%rdx
               	movslq	%edx, %rdi
               	movq	(%r12,%rdi,8), %r8
               	cmpq	%rax, %r8
               	jg	<addr>
               	cmpl	%edx, %ebx
               	jg	<addr>
               	movq	(%r12,%rcx,8), %r9
               	movq	%r8, (%r12,%rcx,8)
               	movq	%r9, (%r12,%rdi,8)
               	incq	%rbx
               	decq	%rdx
               	cmpl	%edx, %ebx
               	jle	<addr>
               	movq	%r12, %rdi
               	callq	<addr>
               	movq	%rbx, %rsi
               	nopl	(%rax)
               	cmpl	%r13d, %esi
               	jl	<addr>
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	retq
               	retq

<tree_sum>:
               	testq	%rdi, %rdi
               	je	<addr>
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %rbx
               	xorl	%r12d, %r12d
               	movq	0x10(%rbx), %r13
               	movq	(%rbx), %rdi
               	nopl	(%rax,%rax)
               	callq	<addr>
               	addq	%r13, %rax
               	movq	0x8(%rbx), %rbx
               	addq	%rax, %r12
               	testq	%rbx, %rbx
               	jne	<addr>
               	movq	%r12, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	retq
               	xorl	%eax, %eax
               	nop
               	retq

<narrow>:
               	movsbq	%dil, %rdi
               	movswq	%si, %rsi
               	xorl	%eax, %eax
               	testl	%edi, %edi
               	jle	<addr>
               	leaq	-0x1(%rdi), %rcx
               	movq	%rsi, %rdx
               	subq	%rdi, %rdx
               	movswq	%dx, %rsi
               	incq	%rax
               	movswq	%ax, %rax
               	movq	%rcx, %rdi
               	testl	%edi, %edi
               	jg	<addr>
               	addq	%rsi, %rax
               	movswq	%ax, %rax
               	retq

<ucount>:
               	xorl	%ecx, %ecx
               	cmpl	%esi, %edi
               	jb	<addr>
               	subq	%rsi, %rdi
               	xorq	$0x1, %rcx
               	cmpl	%esi, %edi
               	jae	<addr>
               	movq	%rdi, %rax
               	shlq	$0x2, %rax
               	addq	%rsi, %rax
               	movl	%eax, %eax
               	xorq	%rcx, %rax
               	retq

<many>:
               	testq	%rdi, %rdi
               	jle	<addr>
               	subq	$0x38, %rsp
               	subq	$0x20, %rsp
               	decq	%rdi
               	movq	0x70(%rsp), %rax
               	leaq	(%rsi,%rax), %r10
               	movq	%r10, 0x48(%rsp)
               	movq	0x78(%rsp), %rsi
               	addq	%rsi, %rdx
               	movq	0x60(%rsp), %r10
               	movq	%r10, 0x40(%rsp)
               	movq	0x68(%rsp), %r10
               	movq	%r10, 0x38(%rsp)
               	movq	%rcx, 0x30(%rsp)
               	movq	%r8, 0x28(%rsp)
               	movq	%r9, 0x20(%rsp)
               	movq	0x40(%rsp), %r10
               	movq	%r10, (%rsp)
               	movq	0x38(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rsi, 0x18(%rsp)
               	movq	0x48(%rsp), %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x28(%rsp), %r8
               	movq	0x20(%rsp), %r9
               	addq	%rcx, %rax
               	addq	%r8, %rax
               	addq	%r9, %rax
               	movq	0x60(%rsp), %rcx
               	addq	%rcx, %rax
               	movq	0x68(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	$0x20, %rsp
               	addq	$0x38, %rsp
               	retq
               	movq	%rsi, %rax
               	xorq	%rdx, %rax
               	retq

<gcd>:
               	testl	%esi, %esi
               	je	<addr>
               	pushq	%rax
               	movl	%edi, %eax
               	cltd
               	idivl	%esi
               	movq	%rdx, %rax
               	movq	<rip>, %rcx # <addr>
               	movq	%rsi, %rdi
               	movq	%rax, %rsi
               	callq	*%rcx
               	popq	%r11
               	retq
               	movq	%rdi, %rax
               	retq

<count_yield>:
               	movl	<rip>, %eax # <addr>
               	incq	%rax
               	movl	%eax, <rip> # <addr>
               	retq

<lex>:
               	testq	%rdi, %rdi
               	je	<addr>
               	pushq	%rbx
               	movq	%rdi, %rbx
               	jmp	<addr>
               	incq	%rbx
               	movq	<rip>, %rax # <addr>
               	callq	*%rax
               	movsbq	(%rbx), %rax
               	subq	$0x2a, %rax
               	cmpq	$0x10, %rax
               	jae	<addr>
               	leaq	<rip>, %r11
               	movq	(%r11,%rax,8), %r10
               	jmpq	*%r10
               	movl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x0, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x2, <rip> # <addr>
               	popq	%rbx
               	retq
               	retq

<main>:
               	subq	$0x2e0, %rsp            # imm = 0x2E0
               	pushq	%rbx
               	movl	$0x3039, %ecx           # imm = 0x3039
               	xorl	%eax, %eax
               	movabsq	$0x14057b7ef767814f, %rdx # imm = 0x14057B7EF767814F
               	movabsq	$0x5851f42d4c957f2d, %rsi # imm = 0x5851F42D4C957F2D
               	imulq	%rsi, %rcx
               	addq	%rdx, %rcx
               	movq	%rcx, %r8
               	shrq	$0x21, %r8
               	subq	$0x40000000, %r8        # imm = 0x40000000
               	movq	%r8, 0xe0(%rsp,%rax,8)
               	imulq	%rsi, %rcx
               	addq	%rdx, %rcx
               	movq	%rcx, %r8
               	shrq	$0x21, %r8
               	subq	$0x40000000, %r8        # imm = 0x40000000
               	movq	%r8, 0xe8(%rsp,%rax,8)
               	imulq	%rsi, %rcx
               	addq	%rdx, %rcx
               	movq	%rcx, %r8
               	shrq	$0x21, %r8
               	subq	$0x40000000, %r8        # imm = 0x40000000
               	movq	%r8, 0xf0(%rsp,%rax,8)
               	imulq	%rsi, %rcx
               	addq	%rdx, %rcx
               	movq	%rcx, %r8
               	shrq	$0x21, %r8
               	subq	$0x40000000, %r8        # imm = 0x40000000
               	movq	%r8, 0xf8(%rsp,%rax,8)
               	addq	$0x4, %rax
               	nopl	(%rax,%rax)
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rbx
               	movq	%rbx, %rdi
               	xorl	%esi, %esi
               	movl	$0x3f, %edx
               	callq	<addr>
               	movl	$0x1, %eax
               	movq	0xd8(%rsp,%rax,8), %rcx
               	movq	0xe0(%rsp,%rax,8), %rdx
               	cmpq	%rdx, %rcx
               	jg	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x5, %esi
               	movl	$0x5, %edx
               	callq	<addr>
               	xorl	%esi, %esi
               	movq	%rsi, %rax
               	jmp	<addr>
               	movq	%rdx, 0x8(%rcx)
               	incq	%rax
               	cmpl	$0x7, %eax
               	jge	<addr>
               	leaq	0x38(%rsp), %rdx
               	imulq	$0x18, %rax, %rcx
               	addq	%rdx, %rcx
               	leaq	0x1(%rax), %rdi
               	movq	%rdi, 0x10(%rcx)
               	movq	%rax, %rdi
               	shlq	%rdi
               	leaq	0x1(%rdi), %r8
               	imulq	$0x18, %r8, %r9
               	addq	%r9, %rdx
               	cmpl	$0x7, %r8d
               	cmovgeq	%rsi, %rdx
               	movq	%rdx, (%rcx)
               	leaq	0x2(%rdi), %rdx
               	cmpl	$0x7, %edx
               	jge	<addr>
               	leaq	0x38(%rsp), %rdx
               	movq	%rax, %rdi
               	shlq	%rdi
               	addq	$0x2, %rdi
               	imulq	$0x18, %rdi, %rdi
               	addq	%rdi, %rdx
               	nop
               	jmp	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	leaq	0x38(%rsp), %rdi
               	callq	<addr>
               	cmpq	$0x1c, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	addq	$0x2e0, %rsp            # imm = 0x2E0
               	retq
               	movq	<rip>, %rax # <addr>
               	movl	$0x1ce, %edi            # imm = 0x1CE
               	movl	$0x93, %esi
               	callq	*%rax
               	cmpl	$0x15, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%rbx
               	addq	$0x2e0, %rsp            # imm = 0x2E0
               	retq
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rdi # <addr>
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %r8 # <addr>
               	movq	<rip>, %r9 # <addr>
               	movq	<rip>, %r10 # <addr>
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %r11 # <addr>
               	movq	<rip>, %rbx # <addr>
               	movq	%r10, 0x18(%rsp)
               	movq	<rip>, %r10 # <addr>
               	movq	%r10, 0x28(%rsp)
               	movq	<rip>, %r10 # <addr>
               	movq	%r10, 0x20(%rsp)
               	addq	$0x10, %rsi
               	shlq	%rax
               	addq	%rsi, %rax
               	leaq	(%rdi,%rdi,2), %rsi
               	addq	%rsi, %rax
               	shlq	$0x2, %rcx
               	addq	%rcx, %rax
               	leaq	(%r8,%r8,4), %rcx
               	addq	%rcx, %rax
               	imulq	$0x6, %r9, %rcx
               	addq	%rcx, %rax
               	movq	0x18(%rsp), %r10
               	imulq	$0x7, %r10, %rcx
               	addq	%rcx, %rax
               	shlq	$0x3, %rdx
               	addq	%rdx, %rax
               	leaq	(%r11,%r11,8), %rcx
               	addq	%rcx, %rax
               	imulq	$0xa, %rbx, %rcx
               	addq	%rcx, %rax
               	movq	0x28(%rsp), %rcx
               	imulq	$0xb, %rcx, %rcx
               	addq	%rcx, %rax
               	movq	0x20(%rsp), %rcx
               	imulq	$0xc, %rcx, %rcx
               	addq	%rcx, %rax
               	cmpq	$0x29a, %rax            # imm = 0x29A
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%rbx
               	addq	$0x2e0, %rsp            # imm = 0x2E0
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%rbx
               	addq	$0x2e0, %rsp            # imm = 0x2E0
               	retq
               	leaq	<rip>, %rbx
               	jmp	<addr>
               	incq	%rbx
               	movq	<rip>, %rax # <addr>
               	callq	*%rax
               	movsbq	(%rbx), %rax
               	subq	$0x2a, %rax
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x10, %rax
               	jae	<addr>
               	leaq	<rip>, %r11
               	movq	(%r11,%rax,8), %r10
               	jmpq	*%r10
               	movl	$0x1, <rip> # <addr>
               	nop
               	jmp	<addr>
               	movl	$0x0, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x2, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x5, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%rbx
               	addq	$0x2e0, %rsp            # imm = 0x2E0
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x2e0, %rsp            # imm = 0x2E0
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	addq	$0x2e0, %rsp            # imm = 0x2E0
               	retq
