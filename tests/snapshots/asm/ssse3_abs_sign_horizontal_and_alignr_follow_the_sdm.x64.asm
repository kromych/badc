
ssse3_abs_sign_horizontal_and_alignr_follow_the_sdm.x64:	file format elf64-x86-64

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

<check_sign>:
               	subq	$0x68, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r14d, %r14d
               	movl	$0x1, %eax
               	shlxq	%r14, %rax, %r9
               	xorl	%r12d, %r12d
               	leal	-0x1(%r9), %r8d
               	movl	%r9d, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r13
               	movslq	%eax, %rax
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %r15
               	shlxq	%rax, %rcx, %rbp
               	movl	$0x10, %eax
               	cltd
               	idivl	%r9d
               	cmpl	%eax, %r12d
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movl	%r9d, %edx
               	imull	%r12d, %edx
               	movq	%r8, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%rdx,%rax), %r10d
               	movslq	%r10d, %r10
               	movzbq	(%rdi,%r10), %r10
               	orq	%r10, %rcx
               	decl	%eax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jge	<addr>
               	shrxq	%r13, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	orq	%r15, %rcx
               	xorl	%eax, %eax
               	movl	%r9d, %r10d
               	imull	%r12d, %r10d
               	movq	%r8, %rdx
               	nopl	(%rax)
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%r10,%rdx), %r11d
               	movslq	%r11d, %r11
               	movzbq	(%rsi,%r11), %r11
               	orq	%r11, %rax
               	decl	%edx
               	nopl	(%rax)
               	testl	%edx, %edx
               	jge	<addr>
               	shrxq	%r13, %rax, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	orq	%rbp, %rax
               	leaq	0x60(%rsp), %rdx
               	movq	%r14, %r10
               	shlq	$0x4, %r10
               	leaq	(%rdx,%r10), %r11
               	testq	%rax, %rax
               	jge	<addr>
               	movq	%rcx, %rdx
               	negq	%rdx
               	movl	%r9d, %r10d
               	imull	%r12d, %r10d
               	xorl	%eax, %eax
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leal	(%r10,%rax), %ecx
               	movslq	%ecx, %rbx
               	movl	%eax, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, (%r11,%rbx)
               	incl	%eax
               	nopw	(%rax,%rax)
               	cmpl	%r9d, %eax
               	jl	<addr>
               	jmp	<addr>
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rdx
               	jmp	<addr>
               	incl	%r12d
               	movl	$0x10, %eax
               	cltd
               	idivl	%r9d
               	nop
               	cmpl	%eax, %r12d
               	jl	<addr>
               	incq	%r14
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpsignb	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x50(%rsp)
               	movups	%xmm0, 0x40(%rsp)
               	movups	%xmm1, 0x30(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x40(%rsp), %xmm14
               	movups	0x30(%rsp), %xmm15
               	vpsignw	%xmm15, %xmm14, %xmm0
               	leaq	0x60(%rsp), %rax
               	leaq	0x10(%rax), %rsi
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x40(%rsp), %xmm14
               	movups	0x30(%rsp), %xmm15
               	vpsignd	%xmm15, %xmm14, %xmm0
               	leaq	0x60(%rsp), %rax
               	leaq	0x20(%rax), %rsi
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x68, %rsp
               	retq
               	movl	$0x2, %eax
               	jmp	<addr>

<model_horizontal>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rsi, 0x38(%rsp)
               	movq	%rcx, 0x30(%rsp)
               	movq	%rdx, %r13
               	movl	$0x8, %eax
               	cltd
               	idivl	%r13d
               	movq	%rax, %r15
               	xorl	%r14d, %r14d
               	leal	-0x1(%r13), %ebx
               	movl	%r13d, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %rbp
               	movslq	%eax, %rsi
               	movl	%r15d, %eax
               	shll	%eax
               	cmpl	%eax, %r14d
               	jge	<addr>
               	cmpl	%r15d, %r14d
               	movq	0x38(%rsp), %r11
               	movq	%r11, %r12
               	cmovlq	%rdi, %r12
               	movl	%r14d, %eax
               	cltd
               	idivl	%r15d
               	shll	%edx
               	xorl	%r10d, %r10d
               	movl	%r13d, %eax
               	imull	%edx, %eax
               	movq	%rbx, %r11
               	testl	%r11d, %r11d
               	jl	<addr>
               	shlq	$0x8, %r10
               	leal	(%rax,%r11), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%r12,%rcx), %rcx
               	orq	%rcx, %r10
               	decl	%r11d
               	testl	%r11d, %r11d
               	jge	<addr>
               	shrxq	%rbp, %r10, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%rsi, %rax, %rax
               	orq	%rax, %r10
               	incl	%edx
               	xorl	%r11d, %r11d
               	imull	%r13d, %edx
               	movq	%rbx, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %r11
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%r12,%rcx), %rcx
               	orq	%rcx, %r11
               	decl	%eax
               	testl	%eax, %eax
               	jge	<addr>
               	shrxq	%rbp, %r11, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%rsi, %rax, %rax
               	orq	%rax, %r11
               	movq	%r10, %rax
               	subq	%r11, %rax
               	leaq	(%r10,%r11), %rcx
               	movq	0x30(%rsp), %r10
               	testl	%r10d, %r10d
               	cmoveq	%rcx, %rax
               	nopl	(%rax)
               	testl	%r8d, %r8d
               	je	<addr>
               	movl	$0x1, %ecx
               	shlxq	%rbp, %rcx, %rcx
               	leaq	-0x1(%rcx), %rdx
               	cmpq	%rdx, %rax
               	jle	<addr>
               	movq	%rdx, %rax
               	movl	%r13d, %edx
               	imull	%r14d, %edx
               	xorl	%r10d, %r10d
               	cmpl	%r13d, %r10d
               	jge	<addr>
               	leal	(%rdx,%r10), %r11d
               	movslq	%r11d, %rcx
               	movl	%r10d, %r11d
               	shll	$0x3, %r11d
               	movslq	%r11d, %r11
               	shrxq	%r11, %rax, %r11
               	andl	$0xff, %r11d
               	movb	%r11b, (%r9,%rcx)
               	incl	%r10d
               	cmpl	%r13d, %r10d
               	jl	<addr>
               	jmp	<addr>
               	movq	%rdx, %rcx
               	notq	%rcx
               	cmpq	%rcx, %rax
               	cmovlq	%rcx, %rax
               	jmp	<addr>
               	incl	%r14d
               	movl	%r15d, %eax
               	shll	%eax
               	cmpl	%eax, %r14d
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq

<check_horizontal>:
               	subq	$0x48, %rsp
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rsi, %r12
               	movups	(%rbx), %xmm14
               	movups	%xmm14, 0x30(%rsp)
               	movups	(%r12), %xmm14
               	movups	%xmm14, 0x20(%rsp)
               	movq	%rbx, %rdi
               	movq	%r12, %rsi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	xorl	%r8d, %r8d
               	leaq	0x40(%rsp), %r9
               	callq	<addr>
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vphaddw	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r13b
               	movzbq	%r13b, %r13
               	xorl	%eax, %eax
               	orq	%rax, %r13
               	movq	%rbx, %rdi
               	movq	%r12, %rsi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	xorl	%r8d, %r8d
               	leaq	0x40(%rsp), %r9
               	callq	<addr>
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vphaddd	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r13
               	movq	%rbx, %rdi
               	movq	%r12, %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	0x40(%rsp), %r9
               	callq	<addr>
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vphsubw	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r13
               	movq	%rbx, %rdi
               	movq	%r12, %rsi
               	movl	$0x4, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	0x40(%rsp), %r9
               	callq	<addr>
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vphsubd	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r13
               	movq	%rbx, %rdi
               	movq	%r12, %rsi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	movl	$0x1, %r8d
               	leaq	0x40(%rsp), %r9
               	callq	<addr>
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vphaddsw	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	xorl	%ecx, %ecx
               	movq	%rcx, %r14
               	orq	%rax, %r14
               	movq	%rbx, %rdi
               	movq	%r12, %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	movl	$0x1, %r8d
               	leaq	0x40(%rsp), %r9
               	callq	<addr>
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vphsubsw	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x50(%rsp)
               	leaq	0x50(%rsp), %rdi
               	leaq	0x40(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	movl	$0x4, %eax
               	xorl	%ecx, %ecx
               	testq	%r13, %r13
               	cmoveq	%rcx, %rax
               	movl	$0x8, %ecx
               	xorl	%edx, %edx
               	testq	%r14, %r14
               	cmoveq	%rdx, %rcx
               	orl	%ecx, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	addq	$0x48, %rsp
               	retq

<check_mulhrs>:
               	subq	$0x28, %rsp
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	nopw	(%rax,%rax)
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmoveq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rsi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmovneq	%rdx, %rcx
               	imulq	%rcx, %r9
               	sarq	$0xe, %r9
               	leaq	0x1(%r9), %rdx
               	sarq	%rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmoveq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rsi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmovneq	%rdx, %rcx
               	imulq	%rcx, %r9
               	sarq	$0xe, %r9
               	leaq	0x1(%r9), %rdx
               	sarq	%rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, 0x2(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmoveq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rsi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmovneq	%rdx, %rcx
               	imulq	%rcx, %r9
               	sarq	$0xe, %r9
               	leaq	0x1(%r9), %rdx
               	sarq	%rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, 0x4(%rsp,%rax)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmoveq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rsi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmovneq	%rdx, %rcx
               	imulq	%rcx, %r9
               	sarq	$0xe, %r9
               	leaq	0x1(%r9), %rdx
               	sarq	%rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, 0x6(%rsp,%rax)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmoveq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rsi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmovneq	%rdx, %rcx
               	imulq	%rcx, %r9
               	sarq	$0xe, %r9
               	leaq	0x1(%r9), %rdx
               	sarq	%rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, 0x8(%rsp,%rax)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmoveq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rsi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmovneq	%rdx, %rcx
               	imulq	%rcx, %r9
               	sarq	$0xe, %r9
               	leaq	0x1(%r9), %rdx
               	sarq	%rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, 0xa(%rsp,%rax)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmoveq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rsi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmovneq	%rdx, %rcx
               	imulq	%rcx, %r9
               	sarq	$0xe, %r9
               	leaq	0x1(%r9), %rdx
               	sarq	%rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, 0xc(%rsp,%rax)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmoveq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rsi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmovneq	%rdx, %rcx
               	imulq	%rcx, %r9
               	sarq	$0xe, %r9
               	leaq	0x1(%r9), %rdx
               	sarq	%rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, 0xe(%rsp,%rax)
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpmulhrsw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0x10(%rsp)
               	leaq	0x10(%rsp), %rdi
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	xorl	%ecx, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	addq	$0x28, %rsp
               	retq

<check_alignr>:
               	subq	$0x30, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rsi, %r12
               	xorl	%eax, %eax
               	movzbq	(%r12,%rax), %rdx
               	movb	%dl, 0x20(%rsp,%rax)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x0, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %r13
               	cmovneq	%rcx, %r13
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x20(%rsp,%rax)
               	movq	%rdx, %rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x1(%rax), %rdx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0x1(%r12,%rax), %rcx
               	nop
               	jmp	<addr>
               	movzbq	(%rbx), %rcx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x1, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],xmm0[0]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r13
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x5(%rax), %rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movzbq	0x5(%r12,%rax), %rcx
               	nopl	(%rax)
               	jmp	<addr>
               	movzbq	-0x10(%rbx,%rcx), %rcx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x5, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[5,6,7,8,9,10,11,12,13,14,15],xmm0[0,1,2,3,4]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r13
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x8(%rax), %rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movzbq	0x8(%r12,%rax), %rcx
               	nop
               	jmp	<addr>
               	movzbq	-0x10(%rbx,%rcx), %rcx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x8, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[8,9,10,11,12,13,14,15],xmm0[0,1,2,3,4,5,6,7]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r13
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0xf(%rax), %rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movzbq	0xf(%r12), %rcx
               	nop
               	jmp	<addr>
               	movzbq	-0x10(%rbx,%rcx), %rcx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0xf, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[15],xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r13
               	xorl	%eax, %eax
               	leaq	0x10(%rax), %rdx
               	movzbq	-0x10(%rbx,%rdx), %rdx
               	movb	%dl, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r13
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x20(%rsp,%rax)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x11(%rax), %rdx
               	cmpl	$0x20, %edx
               	jge	<addr>
               	movzbq	-0x10(%rbx,%rdx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x11, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,0]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r13
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x20(%rsp,%rax)
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x18(%rax), %rdx
               	cmpl	$0x20, %edx
               	jge	<addr>
               	movzbq	-0x10(%rbx,%rdx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x18, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[8,9,10,11,12,13,14,15,0,1,2,3,4,5,6,7]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r13
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x20(%rsp,%rax)
               	incq	%rax
               	nop
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0x1f(%rax), %edx
               	cmpl	$0x20, %edx
               	jge	<addr>
               	movzbq	0xf(%rbx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x1f, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[15,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r13
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movb	%cl, 0x20(%rsp,%rax)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r13
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	movb	%cl, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movups	(%rbx), %xmm0
               	movups	(%r12), %xmm1
               	vpalignr	$0x28, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[8,9,10,11,12,13,14,15,0,1,2,3,4,5,6,7]
               	movups	%xmm0, 0x30(%rsp)
               	leaq	0x30(%rsp), %rdi
               	leaq	0x20(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmoveq	%r13, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x30, %rsp
               	retq

<main>:
               	subq	$0x78, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r10d, %r10d
               	movq	%r10, 0x38(%rsp)
               	movq	0x38(%rsp), %rbp
               	jmp	<addr>
               	orl	%eax, %ebp
               	leaq	0x40(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %ebp
               	leaq	0x40(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %ebp
               	leaq	0x40(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %ebp
               	leaq	0x40(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	nopl	(%rax)
               	callq	<addr>
               	orl	%eax, %ebp
               	addl	$0x1, 0x38(%rsp)
               	movq	0x38(%rsp), %rax
               	cmpl	$0x190, %eax            # imm = 0x190
               	jge	<addr>
               	xorl	%ecx, %ecx
               	nop
               	jmp	<addr>
               	movb	%al, 0x40(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x50(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	xorl	%r14d, %r14d
               	movl	$0x1, %eax
               	shlxq	%r14, %rax, %rsi
               	leal	-0x1(%rsi), %r8d
               	movl	%esi, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r12
               	movslq	%eax, %rax
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %r15
               	movq	%r14, %r13
               	shlq	$0x4, %r13
               	xorl	%ebx, %ebx
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %ebx
               	jge	<addr>
               	xorl	%eax, %eax
               	movl	%esi, %edx
               	imull	%ebx, %edx
               	movq	%r8, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%rdx,%rcx), %r9d
               	movslq	%r9d, %r9
               	movzbq	0x40(%rsp,%r9), %r9
               	orq	%r9, %rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	shrxq	%r12, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	orq	%r15, %rax
               	leaq	0x70(%rsp), %rcx
               	leaq	(%rcx,%r13), %r9
               	movq	%rax, %r10
               	negq	%r10
               	testq	%rax, %rax
               	cmovgeq	%rax, %r10
               	movl	%esi, %edx
               	imull	%ebx, %edx
               	xorl	%eax, %eax
               	nopl	(%rax,%rax)
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %r11
               	movl	%eax, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %r10, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, (%r9,%r11)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	incl	%ebx
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %ebx
               	jl	<addr>
               	incq	%r14
               	nopl	(%rax)
               	cmpl	$0x3, %r14d
               	jl	<addr>
               	movups	0x40(%rsp), %xmm0
               	pabsb	%xmm0, %xmm0
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x60(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x40(%rsp), %xmm0
               	pabsw	%xmm0, %xmm0
               	leaq	0x70(%rsp), %rax
               	leaq	0x10(%rax), %rsi
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x60(%rsp), %rdi
               	movl	$0x10, %edx
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movups	0x40(%rsp), %xmm0
               	pabsd	%xmm0, %xmm0
               	leaq	0x70(%rsp), %rax
               	leaq	0x20(%rax), %rsi
               	movups	%xmm0, 0x60(%rsp)
               	leaq	0x60(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	nopw	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbp, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x78, %rsp
               	retq
