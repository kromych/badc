
int128_divide_edges.x64:	file format elf64-x86-64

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

<udiv>:
               	movq	%rdx, %r8
               	movq	%rsi, %rax
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f, %r11d
               	bsrq	%rcx, %rax
               	cmovel	%r11d, %eax
               	xorl	$0x3f, %eax
               	movq	%rax, %r9
               	xorq	$0x3f, %r9
               	shlxq	%rax, %rcx, %r10
               	movq	%r8, %rax
               	shrq	%rax
               	shrxq	%r9, %rax, %rax
               	orq	%rax, %r10
               	movq	%rsi, %rdx
               	shrq	%rdx
               	movq	%rdi, %rax
               	shrq	%rax
               	movq	%rsi, %r11
               	shlq	$0x3f, %r11
               	orq	%r11, %rax
               	divq	%r10
               	shrxq	%r9, %rax, %r9
               	testq	%r9, %r9
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %r9
               	movq	%r9, %rax
               	mulq	%r8
               	movq	%r9, %r10
               	imulq	%rcx, %r10
               	movq	%r9, %rax
               	imulq	%r8, %rax
               	addq	%r10, %rdx
               	cmpq	%rax, %rdi
               	setb	%r10b
               	movzbq	%r10b, %r10
               	subq	%rax, %rdi
               	movq	%rsi, %rax
               	subq	%rdx, %rax
               	subq	%r10, %rax
               	cmpq	%rcx, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	cmpq	%rcx, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	%r8, %rdi
               	setb	%cl
               	movzbq	%cl, %rcx
               	andq	%rcx, %rax
               	orq	%rax, %rdx
               	xorq	$0x1, %rdx
               	leaq	(%r9,%rdx), %rax
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	retq
               	xorl	%ecx, %ecx
               	cmpq	%r8, %rsi
               	jb	<addr>
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	movq	%rax, %rcx
               	movq	%rcx, %rax
               	imulq	%r8, %rax
               	subq	%rax, %rsi
               	movq	%rsi, %rdx
               	movq	%rdi, %rax
               	divq	%r8
               	jmp	<addr>
               	movq	%rdi, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	xorl	%edx, %edx
               	movq	%rdx, %rcx
               	jmp	<addr>

<umod>:
               	movq	%rdx, %r8
               	movq	%rsi, %rax
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f, %r11d
               	bsrq	%rcx, %rax
               	cmovel	%r11d, %eax
               	xorl	$0x3f, %eax
               	movq	%rax, %r9
               	xorq	$0x3f, %r9
               	shlxq	%rax, %rcx, %r10
               	movq	%r8, %rax
               	shrq	%rax
               	shrxq	%r9, %rax, %rax
               	orq	%rax, %r10
               	movq	%rsi, %rdx
               	shrq	%rdx
               	movq	%rdi, %rax
               	shrq	%rax
               	movq	%rsi, %r11
               	shlq	$0x3f, %r11
               	orq	%r11, %rax
               	divq	%r10
               	shrxq	%r9, %rax, %r9
               	testq	%r9, %r9
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %r9
               	movq	%r9, %rax
               	mulq	%r8
               	movq	%r9, %rax
               	imulq	%rcx, %rax
               	imulq	%r8, %r9
               	leaq	(%rdx,%rax), %r10
               	cmpq	%r9, %rdi
               	setb	%r11b
               	movzbq	%r11b, %r11
               	movq	%rdi, %rax
               	subq	%r9, %rax
               	movq	%rsi, %rdx
               	subq	%r10, %rdx
               	subq	%r11, %rdx
               	cmpq	%rcx, %rdx
               	setb	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rcx, %rdx
               	sete	%dil
               	movzbq	%dil, %rdi
               	cmpq	%r8, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %rdi
               	orq	%rdi, %rsi
               	xorq	$0x1, %rsi
               	negq	%rsi
               	movq	%r8, %rdi
               	andq	%rsi, %rdi
               	andq	%rsi, %rcx
               	cmpq	%rdi, %rax
               	setb	%sil
               	movzbq	%sil, %rsi
               	subq	%rdi, %rax
               	subq	%rcx, %rdx
               	subq	%rsi, %rdx
               	retq
               	cmpq	%r8, %rsi
               	jb	<addr>
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	movq	%rdx, %rsi
               	movq	%rsi, %rdx
               	movq	%rdi, %rax
               	divq	%r8
               	movq	%rax, %r9
               	imulq	%r8, %r9
               	movq	%rdi, %rax
               	subq	%r9, %rax
               	xorl	%edx, %edx
               	jmp	<addr>
               	movq	%rdi, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	movq	%rdx, %rax
               	xorl	%edx, %edx
               	jmp	<addr>

<sdiv>:
               	subq	$0x30, %rsp
               	pushq	%rbx
               	movq	%rdx, %r8
               	movq	%rsi, %r9
               	sarq	$0x3f, %r9
               	movq	%rcx, %r10
               	sarq	$0x3f, %r10
               	xorq	%r9, %rdi
               	xorq	%r9, %rsi
               	cmpq	%r9, %rdi
               	setb	%al
               	movzbq	%al, %rax
               	subq	%r9, %rdi
               	subq	%r9, %rsi
               	subq	%rax, %rsi
               	xorq	%r10, %r8
               	xorq	%r10, %rcx
               	cmpq	%r10, %r8
               	setb	%al
               	movzbq	%al, %rax
               	subq	%r10, %r8
               	subq	%r10, %rcx
               	subq	%rax, %rcx
               	movq	%rsi, %rax
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	movq	%r10, 0x18(%rsp)
               	movl	$0x7f, %r10d
               	bsrq	%rcx, %rax
               	cmovel	%r10d, %eax
               	xorl	$0x3f, %eax
               	movq	%rax, %r11
               	xorq	$0x3f, %r11
               	shlxq	%rax, %rcx, %rax
               	movq	%r8, %rdx
               	shrq	%rdx
               	shrxq	%r11, %rdx, %rdx
               	orq	%rdx, %rax
               	movq	%rsi, %rbx
               	shrq	%rbx
               	movq	%rdi, %rdx
               	shrq	%rdx
               	movq	0x18(%rsp), %r10
               	movq	%r10, 0x20(%rsp)
               	movq	%rsi, %r10
               	shlq	$0x3f, %r10
               	movq	%r10, 0x28(%rsp)
               	orq	0x28(%rsp), %rdx
               	movq	%r11, 0x18(%rsp)
               	movq	%rax, %r11
               	movq	%rdx, %rax
               	movq	%rbx, %rdx
               	divq	%r11
               	movq	0x18(%rsp), %r11
               	shrxq	%r11, %rax, %r11
               	testq	%r11, %r11
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %r11
               	movq	%r11, %rax
               	mulq	%r8
               	movq	%r11, %rbx
               	imulq	%rcx, %rbx
               	movq	%r11, %rax
               	imulq	%r8, %rax
               	addq	%rbx, %rdx
               	cmpq	%rax, %rdi
               	setb	%bl
               	movzbq	%bl, %rbx
               	subq	%rax, %rdi
               	movq	%rsi, %rax
               	subq	%rdx, %rax
               	subq	%rbx, %rax
               	cmpq	%rcx, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	cmpq	%rcx, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	%r8, %rdi
               	setb	%cl
               	movzbq	%cl, %rcx
               	andq	%rcx, %rax
               	orq	%rax, %rdx
               	xorq	$0x1, %rdx
               	leaq	(%r11,%rdx), %rax
               	xorl	%ecx, %ecx
               	movq	0x20(%rsp), %r10
               	movq	%r9, %rdx
               	xorq	%r10, %rdx
               	xorq	%rdx, %rax
               	xorq	%rdx, %rcx
               	cmpq	%rdx, %rax
               	setb	%sil
               	movzbq	%sil, %rsi
               	subq	%rdx, %rax
               	subq	%rdx, %rcx
               	subq	%rsi, %rcx
               	movq	%rcx, %rdx
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	xorl	%ecx, %ecx
               	cmpq	%r8, %rsi
               	jb	<addr>
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	movq	%rax, %rcx
               	movq	%rcx, %rax
               	imulq	%r8, %rax
               	subq	%rax, %rsi
               	movq	%rsi, %rdx
               	movq	%rdi, %rax
               	divq	%r8
               	jmp	<addr>
               	movq	%rdi, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	xorl	%edx, %edx
               	movq	%rdx, %rcx
               	jmp	<addr>

<smod>:
               	subq	$0x28, %rsp
               	movq	%rdx, %r9
               	movq	%rsi, %r8
               	sarq	$0x3f, %r8
               	movq	%rcx, %rax
               	sarq	$0x3f, %rax
               	xorq	%r8, %rdi
               	xorq	%r8, %rsi
               	cmpq	%r8, %rdi
               	setb	%dl
               	movzbq	%dl, %rdx
               	subq	%r8, %rdi
               	subq	%r8, %rsi
               	subq	%rdx, %rsi
               	xorq	%rax, %r9
               	xorq	%rax, %rcx
               	cmpq	%rax, %r9
               	setb	%dl
               	movzbq	%dl, %rdx
               	subq	%rax, %r9
               	subq	%rax, %rcx
               	subq	%rdx, %rcx
               	movq	%rsi, %rax
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f, %r11d
               	bsrq	%rcx, %rax
               	cmovel	%r11d, %eax
               	xorl	$0x3f, %eax
               	movq	%rax, %r10
               	xorq	$0x3f, %r10
               	shlxq	%rax, %rcx, %r11
               	movq	%r9, %rax
               	shrq	%rax
               	shrxq	%r10, %rax, %rax
               	orq	%rax, %r11
               	movq	%rsi, %rdx
               	shrq	%rdx
               	movq	%rdi, %rax
               	shrq	%rax
               	movq	%r10, 0x10(%rsp)
               	movq	%rsi, %r10
               	shlq	$0x3f, %r10
               	movq	%r10, 0x18(%rsp)
               	orq	0x18(%rsp), %rax
               	divq	%r11
               	movq	0x10(%rsp), %r10
               	shrxq	%r10, %rax, %r10
               	testq	%r10, %r10
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %r10
               	movq	%r10, %rax
               	mulq	%r9
               	movq	%r10, %rax
               	imulq	%rcx, %rax
               	imulq	%r9, %r10
               	addq	%rdx, %rax
               	cmpq	%r10, %rdi
               	setb	%r11b
               	movzbq	%r11b, %r11
               	subq	%r10, %rdi
               	movq	%rsi, %rdx
               	subq	%rax, %rdx
               	subq	%r11, %rdx
               	cmpq	%rcx, %rdx
               	setb	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rcx, %rdx
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	%r9, %rdi
               	setb	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rax
               	orq	%rax, %rsi
               	xorq	$0x1, %rsi
               	movq	%rsi, %rax
               	negq	%rax
               	movq	%r9, %rsi
               	andq	%rax, %rsi
               	andq	%rax, %rcx
               	cmpq	%rsi, %rdi
               	setb	%al
               	movzbq	%al, %rax
               	subq	%rsi, %rdi
               	subq	%rcx, %rdx
               	subq	%rax, %rdx
               	xorq	%r8, %rdi
               	xorq	%r8, %rdx
               	cmpq	%r8, %rdi
               	setb	%al
               	movzbq	%al, %rax
               	subq	%r8, %rdi
               	subq	%r8, %rdx
               	subq	%rax, %rdx
               	movq	%rdi, %rax
               	addq	$0x28, %rsp
               	retq
               	cmpq	%r9, %rsi
               	jb	<addr>
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	movq	%rdx, %rsi
               	movq	%rsi, %rdx
               	movq	%rdi, %rax
               	divq	%r9
               	imulq	%r9, %rax
               	subq	%rax, %rdi
               	xorl	%edx, %edx
               	jmp	<addr>
               	movq	%rdi, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	movq	%rdx, %rdi
               	xorl	%edx, %edx
               	jmp	<addr>

<reference>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %r12
               	movq	%r8, 0x30(%rsp)
               	movq	%rcx, %r14
               	movq	%rdx, %rbp
               	movq	%rsi, %rbx
               	xorl	%eax, %eax
               	movl	$0x7f, %r9d
               	movq	%rax, %rcx
               	movq	%rax, %rsi
               	movq	%rax, %rdx
               	jmp	<addr>
               	decq	%r9
               	testl	%r9d, %r9d
               	jl	<addr>
               	movq	%r9, %r11
               	andq	$0x3f, %r11
               	movl	$0x3f, %r10d
               	subq	%r11, %r10
               	shlxq	%r10, %rbx, %rdi
               	shll	%edi
               	shrxq	%r11, %r12, %r10
               	orl	%edi, %r10d
               	movq	%r9, %rdi
               	shrq	$0x6, %rdi
               	negl	%edi
               	movl	%edi, %r8d
               	notl	%r8d
               	andl	%r8d, %r10d
               	shrxq	%r11, %rbx, %r11
               	andl	%edi, %r11d
               	orl	%r11d, %r10d
               	andq	$0x1, %r10
               	movq	%rax, %rdi
               	shlq	%rdi
               	orq	%r10, %rdi
               	shrq	$0x3f, %rax
               	movq	%rcx, %r10
               	shlq	%r10
               	orq	%rax, %r10
               	movq	%rcx, %rax
               	shrq	$0x3f, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	cmpq	%r14, %r10
               	setb	%al
               	movzbq	%al, %rax
               	cmpq	%r14, %r10
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rbp, %rdi
               	setb	%r11b
               	movzbq	%r11b, %r11
               	andq	%r11, %rcx
               	orq	%rcx, %rax
               	xorq	$0x1, %rax
               	testq	%rax, %rax
               	je	<addr>
               	cmpq	%rbp, %rdi
               	setb	%r11b
               	movzbq	%r11b, %r11
               	movq	%rdi, %rax
               	subq	%rbp, %rax
               	movq	%r10, %rcx
               	subq	%r14, %rcx
               	subq	%r11, %rcx
               	movl	$0x1, %r11d
               	xorl	%r10d, %r10d
               	movq	%r10, 0x38(%rsp)
               	movq	%r9, %r10
               	andq	$0x3f, %r10
               	movl	$0x3f, %r8d
               	subq	%r10, %r8
               	movq	%r9, %rdi
               	shrq	$0x6, %rdi
               	movq	%rdi, %r15
               	negq	%r15
               	movq	%r15, %r13
               	notq	%r13
               	shlxq	%r10, %r11, %rdi
               	shrxq	%r8, %r11, %r8
               	shrq	%r8
               	movq	%r10, %r11
               	movq	0x38(%rsp), %r10
               	shlxq	%r11, %r10, %r10
               	orq	%r8, %r10
               	movq	%rdi, %r11
               	andq	%r13, %r11
               	andq	%r13, %r10
               	andq	%r15, %rdi
               	orq	%rdi, %r10
               	orq	%r11, %rdx
               	orq	%r10, %rsi
               	jmp	<addr>
               	movq	%rdi, %rax
               	movq	%r10, %rcx
               	nop
               	jmp	<addr>
               	movq	0x30(%rsp), %rdi
               	movq	%rax, (%rdi)
               	movq	%rcx, 0x8(%rdi)
               	movq	%rdx, %rax
               	movq	%rsi, %rdx
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq

<signed_ok>:
               	subq	$0x78, %rsp
               	movq	%rdi, (%rsp)
               	leaq	(%rsp), %rax
               	movq	%rsi, 0x8(%rsp)
               	movq	%rdx, 0x10(%rsp)
               	movq	%rcx, 0x18(%rsp)
               	movq	(%rsp), %rcx
               	testq	%rsi, %rsi
               	jge	<addr>
               	testq	%rcx, %rcx
               	seta	%al
               	movzbq	%al, %rax
               	movq	%rcx, %rdx
               	negq	%rdx
               	movq	%rsi, %rcx
               	negq	%rcx
               	subq	%rax, %rcx
               	leaq	0x40(%rsp), %rax
               	movq	%rdx, 0x40(%rsp)
               	movq	%rcx, 0x48(%rsp)
               	movq	0x10(%rsp), %rdx
               	movq	0x18(%rsp), %rcx
               	testq	%rcx, %rcx
               	jge	<addr>
               	testq	%rdx, %rdx
               	seta	%sil
               	movzbq	%sil, %rsi
               	negq	%rdx
               	negq	%rcx
               	subq	%rsi, %rcx
               	movq	(%rax), %rdi
               	movq	0x8(%rax), %rsi
               	leaq	0x20(%rsp), %r8
               	callq	<addr>
               	movq	%rax, 0x30(%rsp)
               	movq	%rdx, 0x38(%rsp)
               	movq	(%rsp), %rax
               	movq	0x8(%rsp), %rcx
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	xorq	%r11, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	0x10(%rsp), %rax
               	movq	0x18(%rsp), %rcx
               	notq	%rax
               	notq	%rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x1, %eax
               	addq	$0x78, %rsp
               	retq
               	movq	(%rsp), %rdi
               	movq	0x8(%rsp), %rsi
               	movq	0x10(%rsp), %rdx
               	movq	0x18(%rsp), %rcx
               	callq	<addr>
               	cmpq	$0x0, 0x8(%rsp)
               	setl	%cl
               	movzbq	%cl, %rcx
               	cmpq	$0x0, 0x18(%rsp)
               	setl	%sil
               	movzbq	%sil, %rsi
               	cmpl	%esi, %ecx
               	je	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	testq	%rcx, %rcx
               	seta	%dil
               	movzbq	%dil, %rdi
               	movq	%rcx, %r8
               	negq	%r8
               	negq	%rsi
               	subq	%rdi, %rsi
               	leaq	0x50(%rsp), %rcx
               	movq	%r8, 0x50(%rsp)
               	movq	%rsi, 0x58(%rsp)
               	movq	(%rcx), %rsi
               	movq	0x8(%rcx), %rcx
               	xorq	%rsi, %rax
               	xorq	%rcx, %rdx
               	orq	%rdx, %rax
               	xorl	%ecx, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	movq	(%rsp), %rdi
               	movq	0x8(%rsp), %rsi
               	movq	0x10(%rsp), %rdx
               	movq	0x18(%rsp), %rcx
               	callq	<addr>
               	cmpq	$0x0, 0x8(%rsp)
               	jge	<addr>
               	movq	0x20(%rsp), %rcx
               	movq	0x28(%rsp), %rsi
               	testq	%rcx, %rcx
               	seta	%dil
               	movzbq	%dil, %rdi
               	movq	%rcx, %r8
               	negq	%r8
               	negq	%rsi
               	subq	%rdi, %rsi
               	leaq	0x60(%rsp), %rcx
               	movq	%r8, 0x60(%rsp)
               	movq	%rsi, 0x68(%rsp)
               	movq	(%rcx), %rsi
               	movq	0x8(%rcx), %rcx
               	xorq	%rsi, %rax
               	xorq	%rcx, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %rax
               	addq	$0x78, %rsp
               	retq
               	leaq	0x20(%rsp), %rcx
               	jmp	<addr>
               	leaq	0x30(%rsp), %rcx
               	jmp	<addr>

<main>:
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ecx, %ecx
               	movq	$-0x1, %rdi
               	movl	$0xa, %edx
               	movq	%rdi, %rsi
               	callq	<addr>
               	movabsq	$-0x6666666666666667, %r11 # imm = 0x9999999999999999
               	xorq	%r11, %rax
               	movabsq	$0x1999999999999999, %rcx # imm = 0x1999999999999999
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%ecx, %ecx
               	movq	$-0x1, %rdi
               	movl	$0xa, %edx
               	movq	%rdi, %rsi
               	callq	<addr>
               	xorq	$0x5, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movq	$-0x2, %rsi
               	xorl	%ecx, %ecx
               	movq	$-0x1, %rdi
               	movq	%rdi, %rdx
               	callq	<addr>
               	notq	%rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x2, %rsi
               	xorl	%ecx, %ecx
               	movq	$-0x1, %rdi
               	movq	%rdi, %rdx
               	callq	<addr>
               	xorq	$-0x2, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x5, %esi
               	xorl	%edx, %edx
               	movl	$0x7, %edi
               	movl	$0x1, %ecx
               	callq	<addr>
               	xorq	$0x5, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x5, %esi
               	xorl	%edx, %edx
               	movl	$0x7, %edi
               	movl	$0x1, %ecx
               	callq	<addr>
               	xorq	$0x7, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movq	$-0x1, %rdi
               	movq	%rdi, %rsi
               	movq	%rdi, %rcx
               	movq	%rdi, %rdx
               	callq	<addr>
               	xorq	$0x1, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x1, %rdi
               	movq	%rdi, %rsi
               	movq	%rdi, %rcx
               	movq	%rdi, %rdx
               	callq	<addr>
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x2, %rdi
               	movq	$-0x1, %rsi
               	movq	%rsi, %rdx
               	movq	%rsi, %rcx
               	callq	<addr>
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x123, %esi            # imm = 0x123
               	xorl	%ecx, %ecx
               	movl	$0x456, %edi            # imm = 0x456
               	movl	$0x1, %edx
               	callq	<addr>
               	xorq	$0x456, %rax            # imm = 0x456
               	xorq	$0x123, %rdx            # imm = 0x123
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x123, %esi            # imm = 0x123
               	xorl	%ecx, %ecx
               	movl	$0x456, %edi            # imm = 0x456
               	movl	$0x1, %edx
               	callq	<addr>
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	xorl	%r13d, %r13d
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r13,8), %rbx
               	leaq	-0x1(%rbx), %rbp
               	xorl	%r14d, %r14d
               	movq	$-0x1, %r15
               	movq	%r15, %rdi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%rdx, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%r15, %rdi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	xorq	%r12, %rax
               	xorq	0x68(%rsp), %rdx
               	orq	%rdx, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r15, %rdi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0x1(%rbx), %r14
               	xorl	%ebp, %ebp
               	movq	%rbp, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%r14, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rdx, %r12
               	movq	%rbp, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	xorq	%r15, %rax
               	xorq	%r12, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbp, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	nop
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rbp
               	shrq	%rbp
               	xorl	%r14d, %r14d
               	movl	$0x3039, %r15d          # imm = 0x3039
               	movq	%r15, %rdi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%rdx, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%r15, %rdi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	xorq	%r12, %rax
               	xorq	0x68(%rsp), %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r15, %rdi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%ebp, %ebp
               	movl	$0x1, %r14d
               	movq	%r14, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%rbx, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rdx, %r12
               	movq	%r14, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%rbx, %rsi
               	nopl	(%rax,%rax)
               	callq	<addr>
               	xorq	%r15, %rax
               	xorq	%r12, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r14, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%rbx, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x1, %rbp
               	xorl	%r14d, %r14d
               	movq	%rbp, %rdi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rdx, %r12
               	movq	%rbp, %rdi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	nopl	(%rax,%rax)
               	callq	<addr>
               	xorq	%r15, %rax
               	xorq	%r12, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbp, %rdi
               	movq	%r14, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x3039, %r14d          # imm = 0x3039
               	xorl	%ebp, %ebp
               	movq	%r14, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rdx, %r12
               	movq	%r14, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	xorq	%r15, %rax
               	xorq	%r12, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r14, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	nopl	(%rax)
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r13
               	cmpl	$0x13, %r13d
               	jl	<addr>
               	xorl	%r13d, %r13d
               	movl	$0x1, %eax
               	xorl	%esi, %esi
               	leaq	0x40(%r13), %rdx
               	movq	%rdx, %rcx
               	andq	$0x3f, %rcx
               	movl	$0x3f, %r8d
               	movq	%r8, %r9
               	subq	%rcx, %r9
               	movq	%rdx, %rdi
               	shrq	$0x6, %rdi
               	movq	%rdi, %r10
               	negq	%r10
               	movq	%r10, %r11
               	notq	%r11
               	shlxq	%rcx, %rax, %rdi
               	shrxq	%r9, %rax, %rbx
               	shrq	%rbx
               	shlxq	%rcx, %rsi, %rbp
               	orq	%rbx, %rbp
               	movq	%rdi, %rbx
               	andq	%r11, %rbx
               	andq	%r11, %rbp
               	andq	%r10, %rdi
               	orq	%rdi, %rbp
               	movabsq	$-0x6543210fedcba988, %r11 # imm = 0x9ABCDEF012345678
               	orq	%r11, %rbx
               	shrq	$0x6, %rdx
               	movq	%rdx, %rdi
               	negq	%rdi
               	movq	%rdi, %r10
               	notq	%r10
               	shlxq	%rcx, %rax, %rdx
               	shrxq	%r9, %rax, %r9
               	shrq	%r9
               	shlxq	%rcx, %rsi, %rcx
               	orq	%r9, %rcx
               	movq	%rdx, %r14
               	andq	%r10, %r14
               	andq	%r10, %rcx
               	andq	%rdi, %rdx
               	orq	%rdx, %rcx
               	leaq	0x40(%r13), %rdi
               	movq	%rdi, %rdx
               	andq	$0x3f, %rdx
               	subq	%rdx, %r8
               	shrq	$0x6, %rdi
               	movq	%rdi, %r9
               	negq	%r9
               	movq	%r9, %r10
               	notq	%r10
               	shlxq	%rdx, %rax, %rdi
               	shrxq	%r8, %rax, %rax
               	shrq	%rax
               	shlxq	%rdx, %rsi, %r15
               	orq	%rax, %r15
               	movq	%rdi, %rax
               	andq	%r10, %rax
               	andq	%r10, %r15
               	andq	%r9, %rdi
               	orq	%rdi, %r15
               	cmpq	$0x1, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	decq	%rax
               	subq	%rdx, %r15
               	orq	%rax, %r14
               	orq	%rcx, %r15
               	cmpq	$0x1, %rbx
               	setb	%al
               	movzbq	%al, %rax
               	leaq	-0x1(%rbx), %rcx
               	movq	%rbp, %rsi
               	subq	%rax, %rsi
               	movq	%rcx, 0x58(%rsp)
               	movq	%rsi, 0x50(%rsp)
               	movq	%rcx, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	0x58(%rsp), %rcx
               	movq	0x50(%rsp), %rsi
               	movq	%rax, %r12
               	movq	%rdx, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%rcx, 0x58(%rsp)
               	movq	%rsi, 0x50(%rsp)
               	movq	%rcx, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	callq	<addr>
               	movq	0x58(%rsp), %rcx
               	movq	0x50(%rsp), %rsi
               	xorq	%r12, %rax
               	xorq	0x68(%rsp), %rdx
               	orq	%rdx, %rax
               	nopl	(%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rcx, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%rdx, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%rbx, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	xorq	%r12, %rax
               	xorq	0x68(%rsp), %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	nopl	(%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x1, %rcx
               	movq	%rcx, 0x58(%rsp)
               	movq	%rcx, %rdi
               	movq	%rcx, %rsi
               	movq	%rbx, %rdx
               	movq	%rbp, %rcx
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	0x58(%rsp), %rcx
               	movq	%rax, %r12
               	movq	%rdx, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%rcx, 0x58(%rsp)
               	movq	%rcx, %rdi
               	movq	%rcx, %rsi
               	movq	%rbx, %rdx
               	movq	%rbp, %rcx
               	callq	<addr>
               	movq	0x58(%rsp), %rcx
               	xorq	%r12, %rax
               	xorq	0x68(%rsp), %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rcx, %rdi
               	movq	%rcx, %rsi
               	movq	%rbx, %rdx
               	movq	%rbp, %rcx
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x1, %rbx
               	movq	%rbx, %rdi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	movq	%rbx, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %rbp
               	movq	%rdx, %r12
               	movq	%rbx, %rdi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	movq	%rbx, %rsi
               	callq	<addr>
               	xorq	%rbp, %rax
               	xorq	%r12, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	movq	%rbx, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x1, %rbp
               	cmpq	%r14, %rbp
               	setb	%al
               	movzbq	%al, %rax
               	movq	%rbp, %rbx
               	subq	%r14, %rbx
               	subq	%r15, %rbp
               	subq	%rax, %rbp
               	movq	%rbx, %rdi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	movq	%rbp, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%rdx, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%rbx, %rdi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	xorq	%r12, %rax
               	xorq	0x68(%rsp), %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x1(%r14), %rbx
               	cmpq	%r14, %rbx
               	setb	%al
               	movzbq	%al, %rax
               	leaq	(%r15,%rax), %rbp
               	movq	%rbx, %rdi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	movq	%rbp, %rsi
               	leaq	0x30(%rsp), %r8
               	nopl	(%rax)
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%rdx, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%rbx, %rdi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	movq	%rbp, %rsi
               	nopl	(%rax)
               	callq	<addr>
               	xorq	%r12, %rax
               	xorq	0x68(%rsp), %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	movq	%rbp, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	nopl	(%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r13
               	cmpl	$0x40, %r13d
               	jl	<addr>
               	xorl	%edx, %edx
               	movq	$-0x1, %rdi
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rdi, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%rdx, %rbp
               	movq	$-0x1, %rdi
               	xorl	%edx, %edx
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rdi, %rsi
               	callq	<addr>
               	xorq	%rbx, %rax
               	xorq	%rbp, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x1, %rdi
               	xorl	%edx, %edx
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movq	%rdi, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x1, %rdi
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movl	$0x1, %edx
               	movq	%rdi, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%rdx, %rbp
               	movq	$-0x1, %rdi
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movl	$0x1, %edx
               	movq	%rdi, %rsi
               	callq	<addr>
               	xorq	%rbx, %rax
               	xorq	%rbp, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x1, %rdi
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	movl	$0x1, %edx
               	movq	%rdi, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %edx
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movq	%rdi, %rcx
               	callq	<addr>
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x1, %edx
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movq	%rdi, %rcx
               	callq	<addr>
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movq	%rdi, %rdx
               	movq	%rsi, %rcx
               	callq	<addr>
               	xorq	$0x1, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movl	$0x2, %edx
               	movq	%rdi, %rcx
               	callq	<addr>
               	movabsq	$-0x4000000000000000, %rcx # imm = 0xC000000000000000
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movq	$-0x2, %rdx
               	movq	$-0x1, %rcx
               	callq	<addr>
               	movabsq	$0x4000000000000000, %rcx # imm = 0x4000000000000000
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	movq	$-0x1, %rdx
               	callq	<addr>
               	notq	%rax
               	notq	%rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	movq	$-0x1, %rdx
               	callq	<addr>
               	notq	%rax
               	notq	%rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%edx, %edx
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	movq	$-0x1, %rdi
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	callq	<addr>
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%edx, %edx
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	movq	$-0x1, %rdi
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	callq	<addr>
               	notq	%rax
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movq	$-0x7, %rdi
               	movq	$-0x1, %rsi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	xorq	$-0x3, %rax
               	notq	%rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x7, %rdi
               	movq	$-0x1, %rsi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	notq	%rax
               	notq	%rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x7, %edi
               	xorl	%esi, %esi
               	movq	$-0x2, %rdx
               	movq	$-0x1, %rcx
               	callq	<addr>
               	xorq	$-0x3, %rax
               	notq	%rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x7, %edi
               	xorl	%esi, %esi
               	movq	$-0x2, %rdx
               	movq	$-0x1, %rcx
               	callq	<addr>
               	xorq	$0x1, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movl	$0x3, %edx
               	movq	%rdi, %rcx
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movq	$-0x3, %rdx
               	movq	$-0x1, %rcx
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movq	$-0x1, %rdi
               	movabsq	$0x7fffffffffffffff, %rsi # imm = 0x7FFFFFFFFFFFFFFF
               	movq	%rdi, %rdx
               	movq	%rdi, %rcx
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movq	$-0x1, %rdx
               	movq	%rdx, %rcx
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x10, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movabsq	$0x1000000000, %rcx     # imm = 0x1000000000
               	movq	%rdi, %rdx
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	xorl	%edi, %edi
               	movabsq	$-0x8000000000000000, %rsi # imm = 0x8000000000000000
               	movq	$-0x1, %rdx
               	movq	$-0x2, %rcx
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x11, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	xorl	%r13d, %r13d
               	movabsq	$-0x768fa0ceed5d701b, %r15 # imm = 0x89705F3112A28FE5
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, %rbx
               	shrq	$0x1d, %rbx
               	xorq	%rax, %rbx
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rbp # imm = 0x14057B7EF767814F
               	addq	%rax, %rbp
               	movq	%rbp, <rip> # <addr>
               	movq	%rbp, %rax
               	shrq	$0x1d, %rax
               	xorq	%rax, %rbp
               	movl	$0xa, %esi
               	testq	%rbx, %rbx
               	je	<addr>
               	xorl	%r14d, %r14d
               	cmpq	$0xa, %rbx
               	jb	<addr>
               	movq	%rbx, %rax
               	shrq	%rax
               	movabsq	$0x6666666666666667, %rcx # imm = 0x6666666666666667
               	mulq	%rcx
               	movq	%rdx, %r14
               	shrq	%r14
               	imulq	$0xa, %r14, %rax
               	movq	%rbx, %rdx
               	subq	%rax, %rdx
               	movq	%rbp, %rax
               	divq	%rsi
               	movq	%rax, %r12
               	xorl	%ecx, %ecx
               	movq	%rbp, %rdi
               	movq	%rsi, %rdx
               	movq	%rbx, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	xorq	%r12, %rax
               	xorq	%r14, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0xa, %ecx
               	testq	%rbx, %rbx
               	je	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0xa, %rbx
               	jb	<addr>
               	movq	%rbx, %rax
               	shrq	%rax
               	movabsq	$0x6666666666666667, %rsi # imm = 0x6666666666666667
               	mulq	%rsi
               	movq	%rdx, %rsi
               	shrq	%rsi
               	imulq	$0xa, %rsi, %rax
               	movq	%rbx, %rdx
               	subq	%rax, %rdx
               	movq	%rbp, %rax
               	divq	%rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	movq	%rbp, %rax
               	subq	%rdx, %rax
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rdx
               	xorq	%rcx, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x3b9aca07, %esi       # imm = 0x3B9ACA07
               	nop
               	testq	%rbx, %rbx
               	je	<addr>
               	xorl	%r14d, %r14d
               	cmpq	%rsi, %rbx
               	jb	<addr>
               	movq	%rbx, %rax
               	mulq	%r15
               	movq	%rdx, %r14
               	shrq	$0x1d, %r14
               	imulq	$0x3b9aca07, %r14, %rax # imm = 0x3B9ACA07
               	movq	%rbx, %rdx
               	subq	%rax, %rdx
               	movq	%rbp, %rax
               	divq	%rsi
               	movq	%rax, %r12
               	xorl	%ecx, %ecx
               	movq	%rbp, %rdi
               	movq	%rsi, %rdx
               	movq	%rbx, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	xorq	%r12, %rax
               	xorq	%r14, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x3b9aca07, %ecx       # imm = 0x3B9ACA07
               	testq	%rbx, %rbx
               	je	<addr>
               	cmpq	%rcx, %rbx
               	jb	<addr>
               	movq	%rbx, %rax
               	mulq	%r15
               	movq	%rdx, %rsi
               	shrq	$0x1d, %rsi
               	imulq	$0x3b9aca07, %rsi, %rax # imm = 0x3B9ACA07
               	movq	%rbx, %rdx
               	subq	%rax, %rdx
               	movq	%rbp, %rax
               	divq	%rcx
               	movq	%rax, %rdx
               	imulq	%rcx, %rdx
               	movq	%rbp, %rax
               	subq	%rdx, %rax
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rdx
               	xorq	%rcx, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x3, %ecx
               	movl	$0x5, %edi
               	movabsq	$-0x3fffffffffffffff, %rsi # imm = 0xC000000000000001
               	movq	%rbx, %rdx
               	shrq	%rdx
               	movq	%rbp, %rax
               	shrq	%rax
               	movq	%rbx, %r8
               	shlq	$0x3f, %r8
               	orq	%r8, %rax
               	divq	%rsi
               	movq	%rax, %rsi
               	shrq	%rsi
               	testq	%rsi, %rsi
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %rsi
               	movq	%rsi, %rax
               	mulq	%rdi
               	movq	%rsi, %rax
               	imulq	%rcx, %rax
               	imulq	%rsi, %rdi
               	addq	%rax, %rdx
               	cmpq	%rdi, %rbp
               	setb	%r8b
               	movzbq	%r8b, %r8
               	movq	%rbp, %r9
               	subq	%rdi, %r9
               	movq	%rbx, %rax
               	subq	%rdx, %rax
               	subq	%r8, %rax
               	cmpq	$0x3, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	cmpq	$0x3, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	$0x5, %r9
               	setb	%dil
               	movzbq	%dil, %rdi
               	andq	%rdi, %rax
               	orq	%rax, %rdx
               	xorq	$0x1, %rdx
               	leaq	(%rsi,%rdx), %r14
               	movl	$0x5, %edx
               	movq	%rbp, %rdi
               	movq	%rbx, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	xorq	%r14, %rax
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x3, %edi
               	movl	$0x5, %esi
               	movabsq	$-0x3fffffffffffffff, %rcx # imm = 0xC000000000000001
               	movq	%rbx, %rdx
               	shrq	%rdx
               	movq	%rbp, %rax
               	shrq	%rax
               	movq	%rbx, %r8
               	shlq	$0x3f, %r8
               	orq	%r8, %rax
               	divq	%rcx
               	movq	%rax, %rcx
               	shrq	%rcx
               	testq	%rcx, %rcx
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %rcx
               	movq	%rcx, %rax
               	mulq	%rsi
               	movq	%rcx, %rax
               	imulq	%rdi, %rax
               	imulq	%rsi, %rcx
               	leaq	(%rdx,%rax), %r8
               	cmpq	%rcx, %rbp
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movq	%rbp, %rdx
               	subq	%rcx, %rdx
               	movq	%rbx, %rax
               	subq	%r8, %rax
               	subq	%r9, %rax
               	cmpq	$0x3, %rax
               	setb	%cl
               	movzbq	%cl, %rcx
               	cmpq	$0x3, %rax
               	sete	%r8b
               	movzbq	%r8b, %r8
               	cmpq	$0x5, %rdx
               	setb	%r9b
               	movzbq	%r9b, %r9
               	andl	%r9d, %r8d
               	orl	%r8d, %ecx
               	xorl	$0x1, %ecx
               	negl	%ecx
               	andq	%rcx, %rsi
               	andq	%rcx, %rdi
               	cmpq	%rsi, %rdx
               	setb	%cl
               	movzbq	%cl, %rcx
               	subq	%rsi, %rdx
               	subq	%rdi, %rax
               	subq	%rcx, %rax
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rdx
               	xorq	%rsi, %rax
               	orq	%rax, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movq	$-0x1, %rsi
               	nopw	(%rax,%rax)
               	testq	%rbx, %rbx
               	je	<addr>
               	xorl	%ecx, %ecx
               	cmpq	$-0x1, %rbx
               	setae	%r12b
               	movzbq	%r12b, %r12
               	leaq	(%rbx,%r12), %rdx
               	cmpq	%rsi, %rbx
               	cmovbq	%rbx, %rdx
               	cmovbq	%rcx, %r12
               	movq	%rbp, %rax
               	divq	%rsi
               	movq	%rax, %r14
               	xorl	%ecx, %ecx
               	movq	%rbp, %rdi
               	movq	%rsi, %rdx
               	movq	%rbx, %rsi
               	leaq	0x30(%rsp), %r8
               	nop
               	callq	<addr>
               	xorq	%r14, %rax
               	xorq	%r12, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	$-0x1, %rcx
               	nop
               	testq	%rbx, %rbx
               	je	<addr>
               	cmpq	$-0x1, %rbx
               	setae	%al
               	movzbq	%al, %rax
               	leaq	(%rbx,%rax), %rdx
               	cmpq	%rcx, %rbx
               	cmovbq	%rbx, %rdx
               	movq	%rbp, %rax
               	divq	%rcx
               	leaq	(%rbp,%rax), %rcx
               	movq	0x30(%rsp), %rax
               	movq	0x38(%rsp), %rdx
               	xorq	%rax, %rcx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	nop
               	jmp	<addr>
               	cmpq	$-0x1, %rbp
               	setae	%al
               	movzbq	%al, %rax
               	leaq	(%rbp,%rax), %rcx
               	jmp	<addr>
               	cmpq	$-0x1, %rbp
               	setae	%r14b
               	movzbq	%r14b, %r14
               	xorl	%eax, %eax
               	movq	%rax, %r12
               	jmp	<addr>
               	movq	%rbx, %rdx
               	jmp	<addr>
               	movq	%rbp, %rax
               	mulq	%r15
               	shrq	$0x1d, %rdx
               	imulq	$0x3b9aca07, %rdx, %rcx # imm = 0x3B9ACA07
               	movq	%rbp, %rax
               	subq	%rcx, %rax
               	jmp	<addr>
               	movq	%rbx, %rdx
               	jmp	<addr>
               	movq	%rbp, %rax
               	mulq	%r15
               	movq	%rdx, %r12
               	shrq	$0x1d, %r12
               	xorl	%eax, %eax
               	movq	%rax, %r14
               	jmp	<addr>
               	movq	%rbx, %rdx
               	jmp	<addr>
               	movq	%rbp, %rax
               	shrq	%rax
               	movabsq	$0x6666666666666667, %rcx # imm = 0x6666666666666667
               	mulq	%rcx
               	shrq	%rdx
               	imulq	$0xa, %rdx, %rcx
               	movq	%rbp, %rax
               	subq	%rcx, %rax
               	jmp	<addr>
               	movq	%rbx, %rdx
               	jmp	<addr>
               	movq	%rbp, %rax
               	shrq	%rax
               	movabsq	$0x6666666666666667, %rcx # imm = 0x6666666666666667
               	mulq	%rcx
               	movq	%rdx, %r12
               	shrq	%r12
               	xorl	%eax, %eax
               	movq	%rax, %r14
               	jmp	<addr>
               	incl	%r13d
               	cmpl	$0xc8, %r13d
               	jl	<addr>
               	xorl	%r12d, %r12d
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, %r14
               	shrq	$0x1d, %r14
               	xorq	%rax, %r14
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, %r15
               	shrq	$0x1d, %r15
               	xorq	%rax, %r15
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x1d, %rcx
               	xorq	%rax, %rcx
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x1d, %rsi
               	xorq	%rax, %rsi
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%rax, %rdx
               	shrq	$0x1d, %rdx
               	xorl	%edx, %eax
               	movq	%rax, %rdx
               	andq	$0x7f, %rdx
               	andq	$0x3f, %rax
               	movl	$0x3f, %edi
               	subq	%rax, %rdi
               	shrq	$0x6, %rdx
               	negq	%rdx
               	movq	%rdx, %r8
               	notq	%r8
               	shrxq	%rax, %rcx, %rbp
               	shlxq	%rdi, %rcx, %rcx
               	shlq	%rcx
               	shrxq	%rax, %rsi, %rbx
               	orq	%rcx, %rbx
               	andq	%r8, %rbx
               	andq	%rbp, %rdx
               	orq	%rdx, %rbx
               	andq	%r8, %rbp
               	movq	%rbx, %rax
               	orq	%rbp, %rax
               	movl	$0x1, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbx
               	cmoveq	%rdx, %rbp
               	movq	%r15, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%r14, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	%rax, %r13
               	movq	%rdx, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%r15, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	xorq	%r13, %rax
               	xorq	0x68(%rsp), %rdx
               	orq	%rdx, %rax
               	nopw	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r15, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %r11 # imm = 0x14057B7EF767814F
               	addq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%rax, %rcx
               	shrq	$0x1d, %rcx
               	xorl	%ecx, %eax
               	movq	%rax, %rcx
               	andq	$0x7f, %rcx
               	andq	$0x3f, %rax
               	movl	$0x3f, %edx
               	subq	%rax, %rdx
               	shrq	$0x6, %rcx
               	negq	%rcx
               	movq	%rcx, %rsi
               	notq	%rsi
               	shrxq	%rax, %r14, %rdi
               	shlxq	%rdx, %r14, %rdx
               	shlq	%rdx
               	shrxq	%rax, %r15, %r13
               	orq	%rdx, %r13
               	andq	%rsi, %r13
               	andq	%rdi, %rcx
               	orq	%rcx, %r13
               	movq	%rdi, %rcx
               	andq	%rsi, %rcx
               	movq	%rcx, 0x58(%rsp)
               	movq	%r13, %rdi
               	movq	%rcx, %rsi
               	movq	%rbx, %rdx
               	movq	%rbp, %rcx
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	0x58(%rsp), %rcx
               	movq	%rax, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%rdx, %r10
               	movq	%r10, 0x60(%rsp)
               	movq	%rcx, 0x58(%rsp)
               	movq	%r13, %rdi
               	movq	%rcx, %rsi
               	movq	%rbx, %rdx
               	movq	%rbp, %rcx
               	callq	<addr>
               	movq	0x58(%rsp), %rcx
               	xorq	0x68(%rsp), %rax
               	xorq	0x60(%rsp), %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r13, %rdi
               	movq	%rcx, %rsi
               	movq	%rbx, %rdx
               	movq	%rbp, %rcx
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0x1(%rbx), %r13
               	movq	<rip>, %rax # <addr>
               	movabsq	$0x5851f42d4c957f2d, %r11 # imm = 0x5851F42D4C957F2D
               	imulq	%r11, %rax
               	movabsq	$0x14057b7ef767814f, %rcx # imm = 0x14057B7EF767814F
               	addq	%rax, %rcx
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	shrq	$0x1d, %rax
               	xorq	%rax, %rcx
               	xorl	%esi, %esi
               	movq	%rbx, %rdi
               	orq	$0x1, %rdi
               	movq	%rcx, 0x58(%rsp)
               	movq	%rsi, 0x50(%rsp)
               	movq	%rdi, 0x48(%rsp)
               	movq	%rdi, %rdx
               	movq	%rcx, %rdi
               	movq	%rsi, %rcx
               	movq	%r13, %rsi
               	leaq	0x30(%rsp), %r8
               	callq	<addr>
               	movq	0x58(%rsp), %rcx
               	movq	0x50(%rsp), %rsi
               	movq	0x48(%rsp), %rdi
               	movq	%rax, %r10
               	movq	%r10, 0x68(%rsp)
               	movq	%rdx, %r10
               	movq	%r10, 0x60(%rsp)
               	movq	%rcx, 0x58(%rsp)
               	movq	%rsi, 0x50(%rsp)
               	movq	%rdi, 0x48(%rsp)
               	movq	%rdi, %rdx
               	movq	%rcx, %rdi
               	movq	%rsi, %rcx
               	movq	%r13, %rsi
               	callq	<addr>
               	movq	0x58(%rsp), %rcx
               	movq	0x50(%rsp), %rsi
               	movq	0x48(%rsp), %rdi
               	xorq	0x68(%rsp), %rax
               	xorq	0x60(%rsp), %rdx
               	orq	%rdx, %rax
               	nopw	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rdi, %rdx
               	movq	%rcx, %rdi
               	movq	%rsi, %rcx
               	movq	%r13, %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	movq	0x38(%rsp), %rsi
               	xorq	%rcx, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r15, %rdi
               	movq	%rbp, %rcx
               	movq	%rbx, %rdx
               	movq	%r14, %rsi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movq	%r14, %rcx
               	shrq	%rcx
               	movq	%r15, %rax
               	shrq	%rax
               	movq	%r14, %rdx
               	shlq	$0x3f, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	seta	%dl
               	movzbq	%dl, %rdx
               	movq	%rax, %rdi
               	negq	%rdi
               	movq	%rcx, %rsi
               	negq	%rsi
               	subq	%rdx, %rsi
               	movq	%rbx, %rdx
               	movq	%rbp, %rcx
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movq	%r14, %rsi
               	shrq	%rsi
               	movq	%r15, %rdi
               	shrq	%rdi
               	movq	%r14, %rax
               	shlq	$0x3f, %rax
               	orq	%rax, %rdi
               	movq	%rbp, %rax
               	shrq	%rax
               	movq	%rbx, %rdx
               	shrq	%rdx
               	movq	%rbp, %rcx
               	shlq	$0x3f, %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	seta	%r8b
               	movzbq	%r8b, %r8
               	movq	%rdx, %r9
               	negq	%r9
               	movq	%rax, %rcx
               	negq	%rcx
               	subq	%r8, %rcx
               	cmpq	$0x1, %r9
               	setb	%al
               	movzbq	%al, %rax
               	notq	%rdx
               	subq	%rax, %rcx
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	incl	%r12d
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpl	$0x3e8, %r12d           # imm = 0x3E8
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x19, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x18, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x17, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x16, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x15, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x14, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x13, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x12, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0xa, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x9, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x8, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x7, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x48, %rsp
               	retq
