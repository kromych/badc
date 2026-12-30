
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
               	subq	$0x18, %rsp
               	movslq	%edi, %rdi
               	leaq	-0x1(%rdi), %rcx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	subl	$0x2, %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	leaq	-0x1(%rcx), %rdx
               	cmpl	$0x2, %edx
               	jge	<addr>
               	leal	-0x2(%rcx), %edi
               	movq	%rdx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	addq	%rdx, %rax
               	addq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq
               	leaq	%cs:-0x1(%rdx), %rcx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	leal	-0x2(%rdx), %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	leaq	-0x1(%rcx), %rdx
               	cmpl	$0x2, %edx
               	jge	<addr>
               	leal	-0x2(%rcx), %edi
               	movq	%rdx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	addq	%rdx, %rax
               	leaq	(%rax,%rdx), %rcx
               	addq	%rcx, %rax
               	addq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	leaq	-0x1(%rdx), %rcx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	leal	-0x2(%rdx), %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	leaq	-0x1(%rcx), %rdx
               	cmpl	$0x2, %edx
               	jge	<addr>
               	leal	-0x2(%rcx), %edi
               	movq	%rdx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	addq	%rdx, %rax
               	leaq	(%rax,%rdx), %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	leaq	-0x1(%rdx), %rcx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	leal	-0x2(%rdx), %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	leaq	-0x1(%rcx), %rdx
               	cmpl	$0x2, %edx
               	jge	<addr>
               	leal	-0x2(%rcx), %edi
               	movq	%rdx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rdx
               	addq	%rdx, %rax
               	leaq	(%rax,%rdx), %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	leal	-0x1(%rdx), %edi
               	movq	%rdx, 0x8(%rsp)
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	0x8(%rsp), %rdx
               	leal	-0x2(%rdx), %edi
               	movq	%rcx, 0x8(%rsp)
               	callq	<addr>
               	movq	0x8(%rsp), %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	%rax, %rcx
               	addq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq
               	movslq	%edi, %rax
               	retq

<qs>:
               	cmpl	%edx, %esi
               	jge	<addr>
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	movq	%rdx, %r14
               	leal	(%rsi,%r14), %eax
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rcx, %rax
               	sarq	%rax
               	movq	(%rbp,%rax,8), %rax
               	movq	%r14, %rdx
               	movq	%rsi, %rbx
               	cmpl	%edx, %ebx
               	jg	<addr>
               	movslq	%ebx, %rcx
               	cmpq	%rax, (%rbp,%rcx,8)
               	jge	<addr>
               	incl	%ebx
               	movslq	%ebx, %rcx
               	cmpq	%rax, (%rbp,%rcx,8)
               	jl	<addr>
               	movslq	%edx, %rdi
               	movq	%cs:(%rbp,%rdi,8), %r8
               	cmpq	%rax, %r8
               	jle	<addr>
               	decl	%edx
               	movslq	%edx, %rdi
               	movq	(%rbp,%rdi,8), %r8
               	cmpq	%rax, %r8
               	jg	<addr>
               	cmpl	%edx, %ebx
               	jg	<addr>
               	movq	(%rbp,%rcx,8), %r9
               	movq	%r8, (%rbp,%rcx,8)
               	movq	%r9, (%rbp,%rdi,8)
               	incl	%ebx
               	decl	%edx
               	cmpl	%edx, %ebx
               	jle	<addr>
               	movq	%rbp, %rdi
               	callq	<addr>
               	movq	%rbx, %rsi
               	nopw	(%rax,%rax)
               	cmpl	%r14d, %esi
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	retq

<tree_sum>:
               	testq	%rdi, %rdi
               	je	<addr>
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	xorl	%ebp, %ebp
               	movq	0x10(%rbx), %r14
               	movq	(%rbx), %rdi
               	callq	<addr>
               	addq	%r14, %rax
               	movq	0x8(%rbx), %rbx
               	addq	%rax, %rbp
               	testq	%rbx, %rbx
               	jne	<addr>
               	movq	%rbp, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	xorl	%eax, %eax
               	retq

<narrow>:
               	movsbq	%dil, %rdi
               	movswq	%si, %rsi
               	xorl	%eax, %eax
               	testl	%edi, %edi
               	jle	<addr>
               	leal	-0x1(%rdi), %ecx
               	movl	%esi, %edx
               	subl	%edi, %edx
               	movswq	%dx, %rsi
               	incl	%eax
               	movswq	%ax, %rax
               	movq	%rcx, %rdi
               	testl	%edi, %edi
               	jg	<addr>
               	addl	%esi, %eax
               	movswq	%ax, %rax
               	retq

<ucount>:
               	xorl	%ecx, %ecx
               	cmpl	%esi, %edi
               	jb	<addr>
               	subl	%esi, %edi
               	xorq	$0x1, %rcx
               	cmpl	%esi, %edi
               	jae	<addr>
               	movl	%edi, %eax
               	shll	$0x2, %eax
               	addl	%esi, %eax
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
               	addq	0x60(%rsp), %rax
               	addq	0x68(%rsp), %rax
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
               	movq	<rip>, %rax # <addr>
               	movq	%rsi, %rdi
               	movq	%rdx, %rsi
               	popq	%r11
               	jmpq	*%rax
               	movq	%rdi, %rax
               	retq

<count_yield>:
               	addl	$0x1, <rip> # <addr>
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
               	movl	$0xffc0, %ecx           # imm = 0xFFC0
               	shrxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	movl	$0xb, %ecx
               	shrxq	%rax, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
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
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rbx
               	movq	%rbx, %rdi
               	xorl	%esi, %esi
               	movl	$0x3f, %edx
               	callq	<addr>
               	movl	$0x1, %eax
               	movq	0xd8(%rsp,%rax,8), %rcx
               	cmpq	0xe0(%rsp,%rax,8), %rcx
               	jg	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x5, %esi
               	movl	$0x5, %edx
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	leaq	0x38(%rsp), %rsi
               	imulq	$0x18, %rax, %rdx
               	addq	%rsi, %rdx
               	leaq	0x1(%rax), %rdi
               	movq	%rdi, 0x10(%rdx)
               	shlq	%rax
               	leaq	0x1(%rax), %r8
               	cmpl	$0x7, %r8d
               	jge	<addr>
               	leaq	0x38(%rsp), %r9
               	imulq	$0x18, %r8, %r8
               	addq	%r9, %r8
               	movq	%r8, (%rdx)
               	addq	$0x2, %rax
               	imulq	$0x18, %rax, %r8
               	addq	%r8, %rsi
               	cmpl	$0x7, %eax
               	cmovgeq	%rcx, %rsi
               	jmp	<addr>
               	movq	%rcx, %r8
               	jmp	<addr>
               	movq	%rsi, 0x8(%rdx)
               	movq	%rdi, %rax
               	cmpl	$0x7, %eax
               	jl	<addr>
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
               	leaq	(%rdi,%rdi,2), %rdi
               	leaq	(%r8,%r8,4), %r8
               	imulq	$0x6, %r9, %r9
               	movq	0x18(%rsp), %r10
               	imulq	$0x7, %r10, %r10
               	leaq	(%r11,%r11,8), %r11
               	addq	$0x10, %rsi
               	shlq	%rax
               	addq	%rsi, %rax
               	addq	%rdi, %rax
               	shlq	$0x2, %rcx
               	addq	%rcx, %rax
               	addq	%r8, %rax
               	addq	%r9, %rax
               	addq	%r10, %rax
               	shlq	$0x3, %rdx
               	addq	%rdx, %rax
               	imulq	$0xa, %rbx, %rcx
               	movq	0x28(%rsp), %rdx
               	imulq	$0xb, %rdx, %rdx
               	movq	0x20(%rsp), %rsi
               	imulq	$0xc, %rsi, %rsi
               	addq	%r11, %rax
               	addq	%rcx, %rax
               	addq	%rdx, %rax
               	addq	%rsi, %rax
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
               	cmpq	$0x10, %rax
               	jae	<addr>
               	movl	$0xffc0, %ecx           # imm = 0xFFC0
               	shrxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	movl	$0xb, %ecx
               	shrxq	%rax, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x0, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x2, <rip> # <addr>
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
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
