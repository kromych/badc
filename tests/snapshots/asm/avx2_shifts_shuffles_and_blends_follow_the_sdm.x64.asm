
avx2_shifts_shuffles_and_blends_follow_the_sdm.x64:	file format elf64-x86-64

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

<lane>:
               	xorl	%eax, %eax
               	leal	-0x1(%rsi), %r8d
               	imull	%esi, %edx
               	testl	%r8d, %r8d
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%rdx,%r8), %r9d
               	movslq	%r9d, %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rax
               	decl	%r8d
               	testl	%r8d, %r8d
               	jge	<addr>
               	testl	%ecx, %ecx
               	je	<addr>
               	cmpl	$0x8, %esi
               	jge	<addr>
               	shll	$0x3, %esi
               	leal	-0x1(%rsi), %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	movslq	%esi, %rdx
               	shlxq	%rdx, %rcx, %rcx
               	orq	%rcx, %rax
               	retq

<set_lane>:
               	xorl	%eax, %eax
               	imull	%esi, %edx
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	(%rdx,%rax), %r8d
               	movslq	%r8d, %r8
               	movl	%eax, %r9d
               	shll	$0x3, %r9d
               	movslq	%r9d, %r9
               	shrxq	%r9, %rcx, %r9
               	movb	%r9b, (%rdi,%r8)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	retq

<shift>:
               	movl	%esi, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %r8
               	cmpl	$0x8, %esi
               	jne	<addr>
               	movq	$-0x1, %rax
               	andq	%rdi, %rax
               	testl	%edx, %edx
               	jne	<addr>
               	xorl	%edx, %edx
               	shlxq	%rcx, %rax, %rax
               	cmpq	%r8, %rcx
               	cmovaeq	%rdx, %rax
               	retq
               	cmpl	$0x1, %edx
               	jne	<addr>
               	xorl	%edx, %edx
               	shrxq	%rcx, %rax, %rax
               	cmpq	%r8, %rcx
               	cmovaeq	%rdx, %rax
               	retq
               	leal	-0x1(%r8), %eax
               	movslq	%eax, %rax
               	movslq	%ecx, %rdx
               	cmpq	%r8, %rcx
               	cmovbq	%rdx, %rax
               	sarxq	%rax, %rdi, %rax
               	retq
               	movl	$0x1, %eax
               	shlxq	%r8, %rax, %rax
               	decq	%rax
               	jmp	<addr>

<model_shift>:
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x20, %r13d
               	movq	%rdx, %r11
               	movq	%rcx, %r14
               	xorl	%ebp, %ebp
               	leal	-0x1(%r11), %ebx
               	movl	%r11d, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r12
               	movslq	%eax, %r15
               	movl	%r13d, %eax
               	cltd
               	idivl	%r11d
               	cmpl	%eax, %ebp
               	jge	<addr>
               	cmpl	$0x2, %r14d
               	sete	%cl
               	movzbq	%cl, %rcx
               	xorl	%esi, %esi
               	movl	%r11d, %edx
               	imull	%ebp, %edx
               	movq	%rbx, %r10
               	testl	%r10d, %r10d
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdx,%r10), %eax
               	movslq	%eax, %rax
               	movzbq	(%rdi,%rax), %rax
               	orq	%rax, %rsi
               	decl	%r10d
               	testl	%r10d, %r10d
               	jge	<addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	cmpl	$0x8, %r11d
               	jge	<addr>
               	shrxq	%r12, %rsi, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%r15, %rax, %rax
               	orq	%rax, %rsi
               	cmpl	$0x8, %r11d
               	jne	<addr>
               	movq	$-0x1, %rdx
               	andq	%rsi, %rdx
               	testl	%r14d, %r14d
               	jne	<addr>
               	xorl	%eax, %eax
               	shlxq	%r8, %rdx, %rdx
               	cmpq	%r15, %r8
               	cmovaeq	%rax, %rdx
               	movl	%r11d, %r10d
               	imull	%ebp, %r10d
               	xorl	%esi, %esi
               	cmpl	%r11d, %esi
               	jge	<addr>
               	leal	(%r10,%rsi), %eax
               	movslq	%eax, %rax
               	movl	%esi, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	movb	%cl, (%r9,%rax)
               	incl	%esi
               	cmpl	%r11d, %esi
               	jl	<addr>
               	jmp	<addr>
               	cmpl	$0x1, %r14d
               	jne	<addr>
               	xorl	%eax, %eax
               	shrxq	%r8, %rdx, %rdx
               	cmpq	%r15, %r8
               	cmovaeq	%rax, %rdx
               	jmp	<addr>
               	leal	-0x1(%r15), %eax
               	movslq	%eax, %rax
               	movslq	%r8d, %rcx
               	cmpq	%r15, %r8
               	cmovbq	%rcx, %rax
               	sarxq	%rax, %rsi, %rdx
               	jmp	<addr>
               	movl	$0x1, %eax
               	shlxq	%r15, %rax, %rax
               	leaq	-0x1(%rax), %rdx
               	jmp	<addr>
               	incl	%ebp
               	movl	%r13d, %eax
               	cltd
               	idivl	%r11d
               	cmpl	%eax, %ebp
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	retq

<check_variable_shifts>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xf8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	subq	$0x40, %rsp
               	andq	$-0x20, %rsp
               	movq	%rdi, %rbx
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movl	%ecx, %eax
               	movb	%al, -0x60(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x5f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x5e(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x5d(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movl	%ecx, %eax
               	movb	%al, -0x5c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x5b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x5a(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x59(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movl	%ecx, %eax
               	movb	%al, -0x58(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x57(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x56(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x55(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movl	%ecx, %eax
               	movb	%al, -0x54(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x53(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x52(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x51(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movl	%ecx, %eax
               	movb	%al, -0x50(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x4f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x4e(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x4d(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movl	%ecx, %eax
               	movb	%al, -0x4c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x4b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x4a(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x49(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movl	%ecx, %eax
               	movb	%al, -0x48(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x47(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x46(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x45(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movl	%ecx, %eax
               	movb	%al, -0x44(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x43(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x42(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x41(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movb	%cl, -0x40(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	movb	%al, -0x3f(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	movb	%al, -0x3e(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x3d(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	movb	%al, -0x3c(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	movb	%al, -0x3b(%rbp)
               	shrq	$0x30, %rcx
               	andl	$0xff, %ecx
               	xorl	%esi, %esi
               	movw	%cx, -0x3a(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movb	%cl, -0x38(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	movb	%al, -0x37(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	movb	%al, -0x36(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x35(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	movb	%al, -0x34(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	movb	%al, -0x33(%rbp)
               	shrq	$0x30, %rcx
               	andl	$0xff, %ecx
               	movw	%cx, -0x32(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movb	%cl, -0x30(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	movb	%al, -0x2f(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	movb	%al, -0x2e(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x2d(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	movb	%al, -0x2c(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	movb	%al, -0x2b(%rbp)
               	shrq	$0x30, %rcx
               	andl	$0xff, %ecx
               	movw	%cx, -0x2a(%rbp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %rcx # imm = 0x2545F4914F6CDD1D
               	imulq	%rax, %rcx
               	movq	%rcx, %rax
               	shrq	$0x3d, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	shrq	$0x8, %rcx
               	movb	%cl, -0x28(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	movb	%al, -0x27(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	movb	%al, -0x26(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	movb	%al, -0x25(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	movb	%al, -0x24(%rbp)
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	movb	%al, -0x23(%rbp)
               	shrq	$0x30, %rcx
               	andl	$0xff, %ecx
               	movw	%cx, -0x22(%rbp)
               	vmovups	(%rbx), %ymm1
               	vmovups	-0x60(%rbp), %ymm0
               	vmovups	-0x40(%rbp), %ymm2
               	movups	(%rbx), %xmm14
               	movups	%xmm14, -0x70(%rbp)
               	vmovdqa	%xmm0, %xmm14
               	movups	%xmm14, -0xa0(%rbp)
               	vmovdqa	%xmm2, %xmm14
               	movups	%xmm14, -0xb0(%rbp)
               	vpsllvd	%ymm0, %ymm1, %ymm3
               	vmovups	%ymm3, (%rsp)
               	movzbq	0x3(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x5d(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5e(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5f(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x60(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	vmovaps	%ymm1, %ymm14
               	vmovups	%ymm14, -0x90(%rbp)
               	vmovaps	%ymm0, %ymm14
               	vmovups	%ymm14, -0xd0(%rbp)
               	vmovaps	%ymm2, %ymm14
               	vmovups	%ymm14, -0xf0(%rbp)
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x20(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1e(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x1d(%rbp)
               	movzbq	0x7(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x59(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5a(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5b(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5c(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x1c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1a(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x19(%rbp)
               	movzbq	0xb(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x55(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x56(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x57(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x58(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x18(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x17(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x16(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x15(%rbp)
               	movzbq	0xf(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xd(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x51(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x52(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x53(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x54(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x14(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x13(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x12(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x11(%rbp)
               	movzbq	0x13(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x12(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x11(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x4d(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4e(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4f(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x50(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x10(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0xf(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0xe(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0xd(%rbp)
               	movzbq	0x17(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x16(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x15(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x49(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4a(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4b(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4c(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0xc(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0xb(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0xa(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x9(%rbp)
               	movzbq	0x1b(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1a(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x19(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x45(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x46(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x47(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x48(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x8(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x7(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x6(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x5(%rbp)
               	movzbq	0x1f(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1e(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1d(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x41(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x42(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x43(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x44(%rbp), %rdx
               	orq	%rdx, %rax
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rsi, %rax
               	movb	%al, -0x4(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x3(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x2(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x1(%rbp)
               	leaq	(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %r14
               	cmovneq	%rcx, %r14
               	vmovups	-0x90(%rbp), %ymm14
               	vmovups	-0xd0(%rbp), %ymm15
               	vpsrlvd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movzbq	0x3(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x5d(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5e(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5f(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x60(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x20(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1e(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x1d(%rbp)
               	movzbq	0x7(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x59(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5a(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5b(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5c(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x1c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1a(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x19(%rbp)
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x5, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x5, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x5, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x6, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x6, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x6, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x7, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x7, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x7, %edx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	vmovups	-0x90(%rbp), %ymm14
               	vmovups	-0xd0(%rbp), %ymm15
               	vpsravd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movzbq	-0x5d(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5e(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5f(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x60(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, -0x20(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1e(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x1d(%rbp)
               	movzbq	0x7(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rbx), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movzbq	-0x59(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5a(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5b(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5c(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, -0x1c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1a(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x19(%rbp)
               	movzbq	0xb(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rbx), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movzbq	-0x55(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x56(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x57(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x58(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, -0x18(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x17(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x16(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x15(%rbp)
               	movzbq	0xf(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rbx), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movzbq	-0x51(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x52(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x53(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x54(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, -0x14(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x13(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x12(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x11(%rbp)
               	movzbq	0x13(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x12(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x11(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10(%rbx), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movzbq	-0x4d(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4e(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4f(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x50(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, -0x10(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0xf(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0xe(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0xd(%rbp)
               	movzbq	0x17(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x16(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x15(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x14(%rbx), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movzbq	-0x49(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4a(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4b(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x4c(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, -0xc(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0xb(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0xa(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x9(%rbp)
               	movzbq	0x1b(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x1a(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x19(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x18(%rbx), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movzbq	-0x45(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x46(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x47(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x48(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, -0x8(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x7(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x6(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x5(%rbp)
               	movzbq	0x1f(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x1e(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1d(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1c(%rbx), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movzbq	-0x41(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x42(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x43(%rbp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x44(%rbp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, -0x4(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x3(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x2(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x1(%rbp)
               	leaq	(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	vmovups	-0x90(%rbp), %ymm14
               	vmovups	-0xf0(%rbp), %ymm15
               	vpsllvq	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movzbq	0x7(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x3(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x39(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3a(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3b(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3c(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3d(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3e(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3f(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x40(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x20(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1e(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x1d(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x1c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x1b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x1a(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x19(%rbp)
               	movzbq	0xf(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xd(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xb(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x31(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x32(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x33(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x34(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x35(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x36(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x37(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x38(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x18(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x17(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x16(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x15(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x14(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x13(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x12(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x11(%rbp)
               	movzbq	0x17(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x16(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x15(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x13(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x12(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x11(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x29(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2a(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2b(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2c(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2d(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2e(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2f(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x30(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x10(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0xf(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0xe(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0xd(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0xc(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0xb(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0xa(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x9(%rbp)
               	movzbq	0x1f(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1e(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1d(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1b(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1a(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x19(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x21(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x22(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x23(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x24(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x25(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x26(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x27(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x28(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x8(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x7(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x6(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x5(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x4(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x3(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x2(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x1(%rbp)
               	leaq	(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	vmovups	-0x90(%rbp), %ymm14
               	vmovups	-0xf0(%rbp), %ymm15
               	vpsrlvq	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	movzbq	0x7(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x3(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x39(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3a(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3b(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3c(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3d(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3e(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x3f(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x40(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x20(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1e(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x1d(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x1c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x1b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x1a(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x19(%rbp)
               	movzbq	0xf(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xd(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xb(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x31(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x32(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x33(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x34(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x35(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x36(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x37(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x38(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x18(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x17(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x16(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x15(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x14(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x13(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x12(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x11(%rbp)
               	movzbq	0x17(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x16(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x15(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x13(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x12(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x11(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x29(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2a(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2b(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2c(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2d(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2e(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x2f(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x30(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x10(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0xf(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0xe(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0xd(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0xc(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0xb(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0xa(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x9(%rbp)
               	movzbq	0x1f(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1e(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1d(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1b(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1a(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x19(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x21(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x22(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x23(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x24(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x25(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x26(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x27(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x28(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x8(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x7(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x6(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x5(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x4(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x3(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x2(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x1(%rbp)
               	leaq	(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	movups	-0x70(%rbp), %xmm14
               	movups	-0xa0(%rbp), %xmm15
               	vpsllvd	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	movzbq	0x3(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x5d(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5e(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5f(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x60(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x20(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1e(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x1d(%rbp)
               	movzbq	0x7(%rbx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5(%rbx), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rbx), %rax
               	orq	%rax, %rcx
               	movzbq	-0x59(%rbp), %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5a(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5b(%rbp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	-0x5c(%rbp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, -0x1c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x1b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x1a(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x19(%rbp)
               	movzbq	0xb(%rbx), %rdi
               	shlq	$0x8, %rdi
               	movzbq	0xa(%rbx), %rax
               	orq	%rax, %rdi
               	shlq	$0x8, %rdi
               	movzbq	0x9(%rbx), %rax
               	orq	%rax, %rdi
               	shlq	$0x8, %rdi
               	movzbq	0x8(%rbx), %rax
               	orq	%rax, %rdi
               	movzbq	-0x55(%rbp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	-0x56(%rbp), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	-0x57(%rbp), %rax
               	orq	%rax, %rcx
               	shlq	$0x8, %rcx
               	movzbq	-0x58(%rbp), %rax
               	orq	%rax, %rcx
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movb	%al, -0x18(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x17(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x16(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x15(%rbp)
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	movq	%r14, %r15
               	cmovneq	%rcx, %r15
               	movups	-0x70(%rbp), %xmm14
               	movups	-0xa0(%rbp), %xmm15
               	vpsrlvd	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	movq	%r15, %r14
               	cmovneq	%rcx, %r14
               	movups	-0x70(%rbp), %xmm14
               	movups	-0xa0(%rbp), %xmm15
               	vpsravd	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x60(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	movups	-0x70(%rbp), %xmm14
               	movups	-0xb0(%rbp), %xmm15
               	vpsllvq	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x40(%rbp), %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x40(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r14
               	movups	-0x70(%rbp), %xmm14
               	movups	-0xb0(%rbp), %xmm15
               	vpsrlvq	%xmm15, %xmm14, %xmm0
               	movups	%xmm0, 0x20(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r15
               	leaq	-0x40(%rbp), %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r15, %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	-0x40(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rbx, %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x20(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmoveq	%r14, %rcx
               	movq	%rcx, %rax
               	leaq	-0x110(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rdi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rdi
               	imulq	$0x46, %rdx, %rax
               	subq	%rax, %rcx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rdi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rdi
               	imulq	$0x46, %rdx, %rax
               	subq	%rax, %rcx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rdi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rdi
               	imulq	$0x46, %rdx, %rax
               	subq	%rax, %rcx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rsi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rsi
               	imulq	$0x46, %rdx, %rax
               	subq	%rax, %rcx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rsi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rsi
               	imull	$0x46, %edx, %eax
               	subl	%eax, %ecx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rsi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rsi
               	imull	$0x46, %edx, %eax
               	subl	%eax, %ecx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rsi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rsi
               	imull	$0x46, %edx, %eax
               	subl	%eax, %ecx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rsi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rsi
               	imull	$0x46, %edx, %eax
               	subl	%eax, %ecx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rsi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rsi
               	imull	$0x46, %edx, %eax
               	subl	%eax, %ecx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rsi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rsi
               	imull	$0x46, %edx, %eax
               	subl	%eax, %ecx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rsi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rsi
               	imull	$0x46, %edx, %eax
               	subl	%eax, %ecx
               	jmp	<addr>
               	shrq	$0x8, %rcx
               	movabsq	$0x3a83a83a83a83a9, %rsi # imm = 0x3A83A83A83A83A9
               	movq	%rcx, %rax
               	mulq	%rsi
               	imull	$0x46, %edx, %eax
               	subl	%eax, %ecx
               	jmp	<addr>

<check_shuffles>:
               	subq	$0x90, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	vmovups	(%rbx), %ymm0
               	vmovups	(%rbp), %ymm14
               	vmovups	%ymm14, 0x20(%rsp)
               	movzbq	0xf(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x60(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x61(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x62(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x63(%rsp)
               	movzbq	0xb(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x64(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x65(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x66(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x67(%rsp)
               	movzbq	0x7(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x68(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x69(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x6a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x6b(%rsp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x6c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x6d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x6e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x6f(%rsp)
               	movzbq	0x1f(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x1e(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1d(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1c(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x70(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x71(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x72(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x73(%rsp)
               	movzbq	0x1b(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x1a(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x19(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x18(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x74(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x75(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x76(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x77(%rsp)
               	movzbq	0x17(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x16(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x15(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x14(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x78(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x79(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x7a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x7b(%rsp)
               	movzbq	0x13(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x12(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x11(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x7c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x7d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x7e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x7f(%rsp)
               	vpshufd	$0x1b, %ymm0, %ymm1     # ymm1 = ymm0[3,2,1,0,7,6,5,4]
               	vmovups	%ymm1, 0x80(%rsp)
               	vmovaps	%ymm0, %ymm14
               	vmovups	%ymm14, 0x40(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r14b
               	movzbq	%r14b, %r14
               	xorl	%eax, %eax
               	jmp	<addr>
               	shlq	%rdx
               	movzbq	0x1(%rbx,%rdx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbx,%rdx), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	%rdx
               	movb	%cl, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	movq	%rax, %rsi
               	andq	$0x8, %rsi
               	movq	%rax, %rcx
               	andq	$0x7, %rcx
               	cmpl	$0x4, %ecx
               	jge	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	leaq	0x4(%rsi), %rdx
               	movl	$0x1b, %esi
               	subq	$0x4, %rcx
               	shlq	%rcx
               	sarxq	%rcx, %rsi, %rcx
               	andq	$0x3, %rcx
               	addq	%rcx, %rdx
               	jmp	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshufhw	$0x1b, %ymm14, %ymm0    # ymm0 = ymm14[0,1,2,3,7,6,5,4,8,9,10,11,15,14,13,12]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%eax, %eax
               	jmp	<addr>
               	shlq	%rdx
               	movzbq	0x1(%rbx,%rdx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbx,%rdx), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	%rdx
               	movb	%cl, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	movq	%rax, %rsi
               	andq	$0x8, %rsi
               	movq	%rax, %rcx
               	andq	$0x7, %rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	movl	$0x1b, %edx
               	shlq	%rcx
               	sarxq	%rcx, %rdx, %rcx
               	andq	$0x3, %rcx
               	leaq	(%rsi,%rcx), %rdx
               	jmp	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshuflw	$0x1b, %ymm14, %ymm0    # ymm0 = ymm14[3,2,1,0,4,5,6,7,11,10,9,8,12,13,14,15]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x60(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x61(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x62(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x63(%rsp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x64(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x65(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x66(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x67(%rsp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x68(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x69(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x6a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x6b(%rsp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x6c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x6d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x6e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x6f(%rsp)
               	movzbq	0x13(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x12(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x11(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x70(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x71(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x72(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x73(%rsp)
               	movzbq	0x13(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x12(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x11(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x74(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x75(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x76(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x77(%rsp)
               	movzbq	0x13(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x12(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x11(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x78(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x79(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x7a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x7b(%rsp)
               	movzbq	0x13(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x12(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x11(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x7c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x7d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x7e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x7f(%rsp)
               	vmovups	0x40(%rsp), %ymm14
               	vpshufd	$0x0, %ymm14, %ymm0     # ymm0 = ymm14[0,0,0,0,4,4,4,4]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%edi, %edi
               	movq	%rdi, %rax
               	jmp	<addr>
               	shlq	%rdx
               	movzbq	0x1(%rbx,%rdx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbx,%rdx), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	%rdx
               	movb	%cl, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	movq	%rax, %rsi
               	andq	$0x8, %rsi
               	movq	%rax, %rcx
               	andq	$0x7, %rcx
               	cmpl	$0x4, %ecx
               	jge	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	leaq	0x4(%rsi), %rdx
               	subq	$0x4, %rcx
               	shlq	%rcx
               	sarxq	%rcx, %rdi, %rcx
               	andq	$0x3, %rcx
               	addq	%rcx, %rdx
               	jmp	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshufhw	$0x0, %ymm14, %ymm0     # ymm0 = ymm14[0,1,2,3,4,4,4,4,8,9,10,11,12,12,12,12]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%edi, %edi
               	movq	%rdi, %rax
               	jmp	<addr>
               	shlq	%rdx
               	movzbq	0x1(%rbx,%rdx), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rbx,%rdx), %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	%rdx
               	movb	%cl, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	movq	%rax, %rsi
               	andq	$0x8, %rsi
               	movq	%rax, %rcx
               	andq	$0x7, %rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	movq	%rax, %rdx
               	jmp	<addr>
               	shlq	%rcx
               	sarxq	%rcx, %rdi, %rcx
               	andq	$0x3, %rcx
               	leaq	(%rsi,%rcx), %rdx
               	jmp	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshuflw	$0x0, %ymm14, %ymm0     # ymm0 = ymm14[0,0,0,0,4,5,6,7,8,8,8,8,12,13,14,15]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x60(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x61(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x62(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x63(%rsp)
               	movzbq	0x7(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x64(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x65(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x66(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x67(%rsp)
               	movzbq	0xb(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x68(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x69(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x6a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x6b(%rsp)
               	movzbq	0xf(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x6c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x6d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x6e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x6f(%rsp)
               	movzbq	0x13(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x12(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x11(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, 0x70(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x71(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x72(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x73(%rsp)
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x74(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x78(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x7c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshufd	$0xe4, %ymm14, %ymm0    # ymm0 = ymm14[0,1,2,3,4,5,6,7]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%r9d, %r9d
               	movq	%r9, %rdx
               	andq	$0x8, %rdx
               	movq	%r9, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%r9, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %rdi
               	movzbq	(%rbx,%rdi), %rdi
               	orq	%rdi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r9, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rdi
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x60(%rsp,%rdi)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	leaq	%cs:0x4(%rdx), %rcx
               	movl	$0xe4, %edx
               	subq	$0x4, %rax
               	shlq	%rax
               	sarxq	%rax, %rdx, %rax
               	andq	$0x3, %rax
               	leaq	(%rcx,%rax), %rdx
               	jmp	<addr>
               	incq	%r9
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshufhw	$0xe4, %ymm14, %ymm0    # ymm0 = ymm14[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%r9d, %r9d
               	movq	%r9, %rdx
               	andq	$0x8, %rdx
               	movq	%r9, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%r9, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %rdi
               	movzbq	(%rbx,%rdi), %rdi
               	orq	%rdi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r9, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rdi
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x60(%rsp,%rdi)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	movl	$0xe4, %ecx
               	shlq	%rax
               	sarxq	%rax, %rcx, %rax
               	andq	$0x3, %rax
               	addq	%rax, %rdx
               	jmp	<addr>
               	incq	%r9
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshuflw	$0xe4, %ymm14, %ymm0    # ymm0 = ymm14[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x60(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x64(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x68(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x6c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x70(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x74(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x78(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x7c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshufd	$0x93, %ymm14, %ymm0    # ymm0 = ymm14[3,0,1,2,7,4,5,6]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%r9d, %r9d
               	movq	%r9, %rdx
               	andq	$0x8, %rdx
               	movq	%r9, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%r9, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %rdi
               	movzbq	(%rbx,%rdi), %rdi
               	orq	%rdi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r9, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rdi
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x60(%rsp,%rdi)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	leaq	0x4(%rdx), %rcx
               	movl	$0x93, %edx
               	subq	$0x4, %rax
               	shlq	%rax
               	sarxq	%rax, %rdx, %rax
               	andq	$0x3, %rax
               	leaq	(%rcx,%rax), %rdx
               	jmp	<addr>
               	incq	%r9
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshufhw	$0x93, %ymm14, %ymm0    # ymm0 = ymm14[0,1,2,3,7,4,5,6,8,9,10,11,15,12,13,14]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%r9d, %r9d
               	movq	%r9, %rdx
               	andq	$0x8, %rdx
               	movq	%r9, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%r9, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %rdi
               	movzbq	(%rbx,%rdi), %rdi
               	orq	%rdi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r9, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rdi
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x60(%rsp,%rdi)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	movl	$0x93, %ecx
               	shlq	%rax
               	sarxq	%rax, %rcx, %rax
               	andq	$0x3, %rax
               	addq	%rax, %rdx
               	jmp	<addr>
               	incq	%r9
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshuflw	$0x93, %ymm14, %ymm0    # ymm0 = ymm14[3,0,1,2,4,5,6,7,11,8,9,10,12,13,14,15]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x60(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x64(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x68(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x6c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x70(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x74(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x78(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rbx,%rax), %rsi
               	orq	%rsi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	shrxq	%rsi, %rcx, %rsi
               	movb	%sil, 0x7c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshufd	$0x4e, %ymm14, %ymm0    # ymm0 = ymm14[2,3,0,1,6,7,4,5]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%r9d, %r9d
               	movq	%r9, %rdx
               	andq	$0x8, %rdx
               	movq	%r9, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%r9, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %rdi
               	movzbq	(%rbx,%rdi), %rdi
               	orq	%rdi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r9, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rdi
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x60(%rsp,%rdi)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	leaq	0x4(%rdx), %rcx
               	movl	$0x4e, %edx
               	subq	$0x4, %rax
               	shlq	%rax
               	sarxq	%rax, %rdx, %rax
               	andq	$0x3, %rax
               	leaq	(%rcx,%rax), %rdx
               	jmp	<addr>
               	incq	%r9
               	nopl	(%rax)
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshufhw	$0x4e, %ymm14, %ymm0    # ymm0 = ymm14[0,1,2,3,6,7,4,5,8,9,10,11,14,15,12,13]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%r9d, %r9d
               	movq	%r9, %rdx
               	andq	$0x8, %rdx
               	movq	%r9, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%r9, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %rdi
               	movzbq	(%rbx,%rdi), %rdi
               	orq	%rdi, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r9, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %rdi
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x60(%rsp,%rdi)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	movl	$0x4e, %ecx
               	shlq	%rax
               	sarxq	%rax, %rcx, %rax
               	andq	$0x3, %rax
               	addq	%rax, %rdx
               	jmp	<addr>
               	incq	%r9
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpshuflw	$0x4e, %ymm14, %ymm0    # ymm0 = ymm14[2,3,0,1,4,5,6,7,10,11,8,9,12,13,14,15]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	movzbq	(%rbp), %rax
               	movb	%al, 0x60(%rsp)
               	movzbq	0x1(%rbp), %rax
               	movb	%al, 0x61(%rsp)
               	movzbq	0x2(%rbp), %rax
               	movb	%al, 0x62(%rsp)
               	movzbq	0x3(%rbp), %rax
               	movb	%al, 0x63(%rsp)
               	movzbq	0x4(%rbp), %rax
               	movb	%al, 0x64(%rsp)
               	movzbq	0x5(%rbp), %rax
               	movb	%al, 0x65(%rsp)
               	movzbq	0x6(%rbp), %rax
               	movb	%al, 0x66(%rsp)
               	movzbq	0x7(%rbp), %rax
               	movb	%al, 0x67(%rsp)
               	movzbq	0x8(%rbp), %rax
               	movb	%al, 0x68(%rsp)
               	movzbq	0x9(%rbp), %rax
               	movb	%al, 0x69(%rsp)
               	movzbq	0xa(%rbp), %rax
               	movb	%al, 0x6a(%rsp)
               	movzbq	0xb(%rbp), %rax
               	movb	%al, 0x6b(%rsp)
               	movzbq	0xc(%rbp), %rax
               	movb	%al, 0x6c(%rsp)
               	movzbq	0xd(%rbp), %rax
               	movb	%al, 0x6d(%rsp)
               	movzbq	0xe(%rbp), %rax
               	movb	%al, 0x6e(%rsp)
               	movzbq	0xf(%rbp), %rax
               	movb	%al, 0x6f(%rsp)
               	movzbq	0x10(%rbp), %rax
               	movb	%al, 0x70(%rsp)
               	movzbq	0x11(%rbp), %rax
               	movb	%al, 0x71(%rsp)
               	movzbq	0x12(%rbp), %rax
               	movb	%al, 0x72(%rsp)
               	movzbq	0x13(%rbp), %rax
               	movb	%al, 0x73(%rsp)
               	movzbq	0x14(%rbp), %rax
               	movb	%al, 0x74(%rsp)
               	movzbq	0x15(%rbp), %rax
               	movb	%al, 0x75(%rsp)
               	movzbq	0x16(%rbp), %rax
               	movb	%al, 0x76(%rsp)
               	movzbq	0x17(%rbp), %rax
               	movb	%al, 0x77(%rsp)
               	movzbq	0x18(%rbp), %rax
               	movb	%al, 0x78(%rsp)
               	movzbq	0x19(%rbp), %rax
               	movb	%al, 0x79(%rsp)
               	movzbq	0x1a(%rbp), %rax
               	movb	%al, 0x7a(%rsp)
               	movzbq	0x1b(%rbp), %rax
               	movb	%al, 0x7b(%rsp)
               	movzbq	0x1c(%rbp), %rax
               	movb	%al, 0x7c(%rsp)
               	movzbq	0x1d(%rbp), %rax
               	movb	%al, 0x7d(%rsp)
               	movzbq	0x1e(%rbp), %rax
               	movb	%al, 0x7e(%rsp)
               	movzbq	0x1f(%rbp), %rax
               	movb	%al, 0x7f(%rsp)
               	vmovups	0x40(%rsp), %ymm14
               	vmovups	0x20(%rsp), %ymm15
               	vpalignr	$0x0, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%edx, %edx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%al, 0x60(%rsp,%rdi)
               	movq	%rcx, %rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x1(%rax), %rcx
               	leaq	(%rdx,%rax), %rdi
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	leaq	(%rdx,%rcx), %rax
               	movzbq	(%rbp,%rax), %rax
               	jmp	<addr>
               	leaq	(%rdx,%rcx), %rax
               	movzbq	-0x10(%rbx,%rax), %rax
               	jmp	<addr>
               	addq	$0x10, %rdx
               	cmpl	$0x20, %edx
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vmovups	0x20(%rsp), %ymm15
               	vpalignr	$0x1, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],ymm14[0],ymm15[17,18,19,20,21,22,23,24,25,26,27,28,29,30,31],ymm14[16]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%edx, %edx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x60(%rsp,%rdi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x7(%rax), %rcx
               	leaq	(%rdx,%rax), %rdi
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	addq	%rdx, %rcx
               	movzbq	(%rbp,%rcx), %rcx
               	jmp	<addr>
               	addq	%rdx, %rcx
               	movzbq	-0x10(%rbx,%rcx), %rcx
               	jmp	<addr>
               	addq	$0x10, %rdx
               	cmpl	$0x20, %edx
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vmovups	0x20(%rsp), %ymm15
               	vpalignr	$0x7, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[7,8,9,10,11,12,13,14,15],ymm14[0,1,2,3,4,5,6],ymm15[23,24,25,26,27,28,29,30,31],ymm14[16,17,18,19,20,21,22]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	xorl	%edx, %edx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x60(%rsp,%rdi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0xf(%rax), %rcx
               	leaq	(%rdx,%rax), %rdi
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	addq	%rdx, %rcx
               	movzbq	(%rbp,%rcx), %rcx
               	jmp	<addr>
               	addq	%rdx, %rcx
               	movzbq	-0x10(%rbx,%rcx), %rcx
               	jmp	<addr>
               	addq	$0x10, %rdx
               	cmpl	$0x20, %edx
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vmovups	0x20(%rsp), %ymm15
               	vpalignr	$0xf, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[15],ymm14[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14],ymm15[31],ymm14[16,17,18,19,20,21,22,23,24,25,26,27,28,29,30]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bpl
               	movzbq	%bpl, %rbp
               	orq	%r14, %rbp
               	movzbq	(%rbx), %rax
               	movb	%al, 0x60(%rsp)
               	movzbq	0x1(%rbx), %rax
               	movb	%al, 0x61(%rsp)
               	movzbq	0x2(%rbx), %rax
               	movb	%al, 0x62(%rsp)
               	movzbq	0x3(%rbx), %rax
               	movb	%al, 0x63(%rsp)
               	movzbq	0x4(%rbx), %rax
               	movb	%al, 0x64(%rsp)
               	movzbq	0x5(%rbx), %rax
               	movb	%al, 0x65(%rsp)
               	movzbq	0x6(%rbx), %rax
               	movb	%al, 0x66(%rsp)
               	movzbq	0x7(%rbx), %rax
               	movb	%al, 0x67(%rsp)
               	movzbq	0x8(%rbx), %rax
               	movb	%al, 0x68(%rsp)
               	movzbq	0x9(%rbx), %rax
               	movb	%al, 0x69(%rsp)
               	movzbq	0xa(%rbx), %rax
               	movb	%al, 0x6a(%rsp)
               	movzbq	0xb(%rbx), %rax
               	movb	%al, 0x6b(%rsp)
               	movzbq	0xc(%rbx), %rax
               	movb	%al, 0x6c(%rsp)
               	movzbq	0xd(%rbx), %rax
               	movb	%al, 0x6d(%rsp)
               	movzbq	0xe(%rbx), %rax
               	movb	%al, 0x6e(%rsp)
               	movzbq	0xf(%rbx), %rax
               	movb	%al, 0x6f(%rsp)
               	movzbq	0x10(%rbx), %rax
               	movb	%al, 0x70(%rsp)
               	movzbq	0x11(%rbx), %rax
               	movb	%al, 0x71(%rsp)
               	movzbq	0x12(%rbx), %rax
               	movb	%al, 0x72(%rsp)
               	movzbq	0x13(%rbx), %rax
               	movb	%al, 0x73(%rsp)
               	movzbq	0x14(%rbx), %rax
               	movb	%al, 0x74(%rsp)
               	movzbq	0x15(%rbx), %rax
               	movb	%al, 0x75(%rsp)
               	movzbq	0x16(%rbx), %rax
               	movb	%al, 0x76(%rsp)
               	movzbq	0x17(%rbx), %rax
               	movb	%al, 0x77(%rsp)
               	movzbq	0x18(%rbx), %rax
               	movb	%al, 0x78(%rsp)
               	movzbq	0x19(%rbx), %rax
               	movb	%al, 0x79(%rsp)
               	movzbq	0x1a(%rbx), %rax
               	movb	%al, 0x7a(%rsp)
               	movzbq	0x1b(%rbx), %rax
               	movb	%al, 0x7b(%rsp)
               	movzbq	0x1c(%rbx), %rax
               	movb	%al, 0x7c(%rsp)
               	movzbq	0x1d(%rbx), %rax
               	movb	%al, 0x7d(%rsp)
               	movzbq	0x1e(%rbx), %rax
               	movb	%al, 0x7e(%rsp)
               	movzbq	0x1f(%rbx), %rax
               	movb	%al, 0x7f(%rsp)
               	vmovups	0x40(%rsp), %ymm14
               	vmovups	0x20(%rsp), %ymm15
               	vpalignr	$0x10, %ymm15, %ymm14, %ymm0 # ymm0 = ymm14[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%esi, %esi
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x60(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x11(%rax), %rdx
               	leaq	(%rsi,%rax), %r8
               	cmpl	$0x20, %edx
               	jge	<addr>
               	addq	%rsi, %rdx
               	movzbq	-0x10(%rbx,%rdx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %rsi
               	cmpl	$0x20, %esi
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vmovups	0x20(%rsp), %ymm15
               	vpalignr	$0x11, %ymm15, %ymm14, %ymm0 # ymm0 = ymm14[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,0]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%esi, %esi
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, %cs:0x60(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x1f(%rax), %rdx
               	leaq	(%rsi,%rax), %r8
               	cmpl	$0x20, %edx
               	jge	<addr>
               	addq	%rsi, %rdx
               	movzbq	-0x10(%rbx,%rdx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %rsi
               	cmpl	$0x20, %esi
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vmovups	0x20(%rsp), %ymm15
               	vpalignr	$0x1f, %ymm15, %ymm14, %ymm0 # ymm0 = ymm14[15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	movl	$0x0, 0x60(%rsp)
               	movl	$0x0, 0x64(%rsp)
               	movl	$0x0, 0x68(%rsp)
               	movl	$0x0, 0x6c(%rsp)
               	movl	$0x0, 0x70(%rsp)
               	movl	$0x0, 0x74(%rsp)
               	movl	$0x0, 0x78(%rsp)
               	movl	$0x0, 0x7c(%rsp)
               	vmovups	0x40(%rsp), %ymm14
               	vmovups	0x20(%rsp), %ymm15
               	vpalignr	$0x20, %ymm15, %ymm14, %ymm0 # ymm0 = ymm14[16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	movzbq	(%rbx), %rax
               	movb	%al, 0x60(%rsp)
               	movzbq	0x1(%rbx), %rax
               	movb	%al, 0x61(%rsp)
               	movzbq	0x2(%rbx), %rax
               	movb	%al, 0x62(%rsp)
               	movzbq	0x3(%rbx), %rax
               	movb	%al, 0x63(%rsp)
               	movzbq	0x4(%rbx), %rax
               	movb	%al, 0x64(%rsp)
               	movzbq	0x5(%rbx), %rax
               	movb	%al, 0x65(%rsp)
               	movzbq	0x6(%rbx), %rax
               	movb	%al, 0x66(%rsp)
               	movzbq	0x7(%rbx), %rax
               	movb	%al, 0x67(%rsp)
               	movzbq	0x8(%rbx), %rax
               	movb	%al, 0x68(%rsp)
               	movzbq	0x9(%rbx), %rax
               	movb	%al, 0x69(%rsp)
               	movzbq	0xa(%rbx), %rax
               	movb	%al, 0x6a(%rsp)
               	movzbq	0xb(%rbx), %rax
               	movb	%al, 0x6b(%rsp)
               	movzbq	0xc(%rbx), %rax
               	movb	%al, 0x6c(%rsp)
               	movzbq	0xd(%rbx), %rax
               	movb	%al, 0x6d(%rsp)
               	movzbq	0xe(%rbx), %rax
               	movb	%al, 0x6e(%rsp)
               	movzbq	0xf(%rbx), %rax
               	movb	%al, 0x6f(%rsp)
               	movzbq	0x10(%rbx), %rax
               	movb	%al, 0x70(%rsp)
               	movzbq	0x11(%rbx), %rax
               	movb	%al, 0x71(%rsp)
               	movzbq	0x12(%rbx), %rax
               	movb	%al, 0x72(%rsp)
               	movzbq	0x13(%rbx), %rax
               	movb	%al, 0x73(%rsp)
               	movzbq	0x14(%rbx), %rax
               	movb	%al, 0x74(%rsp)
               	movzbq	0x15(%rbx), %rax
               	movb	%al, 0x75(%rsp)
               	movzbq	0x16(%rbx), %rax
               	movb	%al, 0x76(%rsp)
               	movzbq	0x17(%rbx), %rax
               	movb	%al, 0x77(%rsp)
               	movzbq	0x18(%rbx), %rax
               	movb	%al, 0x78(%rsp)
               	movzbq	0x19(%rbx), %rax
               	movb	%al, 0x79(%rsp)
               	movzbq	0x1a(%rbx), %rax
               	movb	%al, 0x7a(%rsp)
               	movzbq	0x1b(%rbx), %rax
               	movb	%al, 0x7b(%rsp)
               	movzbq	0x1c(%rbx), %rax
               	movb	%al, 0x7c(%rsp)
               	movzbq	0x1d(%rbx), %rax
               	movb	%al, 0x7d(%rsp)
               	movzbq	0x1e(%rbx), %rax
               	movb	%al, 0x7e(%rsp)
               	movzbq	0x1f(%rbx), %rax
               	movb	%al, 0x7f(%rsp)
               	vmovups	0x40(%rsp), %ymm14
               	vpslldq	$0x0, %ymm14, %ymm0     # ymm0 = ymm14[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	movzbq	(%rbx), %rax
               	movb	%al, 0x60(%rsp)
               	movzbq	0x1(%rbx), %rax
               	movb	%al, 0x61(%rsp)
               	movzbq	0x2(%rbx), %rax
               	movb	%al, 0x62(%rsp)
               	movzbq	0x3(%rbx), %rax
               	movb	%al, 0x63(%rsp)
               	movzbq	0x4(%rbx), %rax
               	movb	%al, 0x64(%rsp)
               	movzbq	0x5(%rbx), %rax
               	movb	%al, 0x65(%rsp)
               	movzbq	0x6(%rbx), %rax
               	movb	%al, 0x66(%rsp)
               	movzbq	0x7(%rbx), %rax
               	movb	%al, 0x67(%rsp)
               	movzbq	0x8(%rbx), %rax
               	movb	%al, 0x68(%rsp)
               	movzbq	0x9(%rbx), %rax
               	movb	%al, 0x69(%rsp)
               	movzbq	0xa(%rbx), %rax
               	movb	%al, 0x6a(%rsp)
               	movzbq	0xb(%rbx), %rax
               	movb	%al, 0x6b(%rsp)
               	movzbq	0xc(%rbx), %rax
               	movb	%al, 0x6c(%rsp)
               	movzbq	0xd(%rbx), %rax
               	movb	%al, 0x6d(%rsp)
               	movzbq	0xe(%rbx), %rax
               	movb	%al, 0x6e(%rsp)
               	movzbq	0xf(%rbx), %rax
               	movb	%al, 0x6f(%rsp)
               	movzbq	0x10(%rbx), %rax
               	movb	%al, 0x70(%rsp)
               	movzbq	0x11(%rbx), %rax
               	movb	%al, 0x71(%rsp)
               	movzbq	0x12(%rbx), %rax
               	movb	%al, 0x72(%rsp)
               	movzbq	0x13(%rbx), %rax
               	movb	%al, 0x73(%rsp)
               	movzbq	0x14(%rbx), %rax
               	movb	%al, 0x74(%rsp)
               	movzbq	0x15(%rbx), %rax
               	movb	%al, 0x75(%rsp)
               	movzbq	0x16(%rbx), %rax
               	movb	%al, 0x76(%rsp)
               	movzbq	0x17(%rbx), %rax
               	movb	%al, 0x77(%rsp)
               	movzbq	0x18(%rbx), %rax
               	movb	%al, 0x78(%rsp)
               	movzbq	0x19(%rbx), %rax
               	movb	%al, 0x79(%rsp)
               	movzbq	0x1a(%rbx), %rax
               	movb	%al, 0x7a(%rsp)
               	movzbq	0x1b(%rbx), %rax
               	movb	%al, 0x7b(%rsp)
               	movzbq	0x1c(%rbx), %rax
               	movb	%al, 0x7c(%rsp)
               	movzbq	0x1d(%rbx), %rax
               	movb	%al, 0x7d(%rsp)
               	movzbq	0x1e(%rbx), %rax
               	movb	%al, 0x7e(%rsp)
               	movzbq	0x1f(%rbx), %rax
               	movb	%al, 0x7f(%rsp)
               	vmovups	0x40(%rsp), %ymm14
               	vpsrldq	$0x0, %ymm14, %ymm0     # ymm0 = ymm14[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%edi, %edi
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x60(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	(%rdi,%rax), %rsi
               	cmpl	$0x3, %eax
               	jl	<addr>
               	movzbq	-0x3(%rbx,%rsi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %rdi
               	cmpl	$0x20, %edi
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpslldq	$0x3, %ymm14, %ymm0     # ymm0 = zero,zero,zero,ymm14[0,1,2,3,4,5,6,7,8,9,10,11,12],zero,zero,zero,ymm14[16,17,18,19,20,21,22,23,24,25,26,27,28]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%edi, %edi
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x60(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	(%rdi,%rax), %rsi
               	leal	0x3(%rax), %edx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0x3(%rbx,%rsi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %rdi
               	cmpl	$0x20, %edi
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpsrldq	$0x3, %ymm14, %ymm0     # ymm0 = ymm14[3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,ymm14[19,20,21,22,23,24,25,26,27,28,29,30,31],zero,zero,zero
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%edi, %edi
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x60(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	(%rdi,%rax), %rsi
               	cmpl	$0xf, %eax
               	jl	<addr>
               	movzbq	-0xf(%rbx,%rsi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %rdi
               	cmpl	$0x20, %edi
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpslldq	$0xf, %ymm14, %ymm0     # ymm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,ymm14[0],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,ymm14[16]
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%edi, %edi
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, %cs:0x60(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	(%rdi,%rax), %rsi
               	leal	0xf(%rax), %edx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0xf(%rbx,%rsi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %rdi
               	cmpl	$0x20, %edi
               	jl	<addr>
               	vmovups	0x40(%rsp), %ymm14
               	vpsrldq	$0xf, %ymm14, %ymm0     # ymm0 = ymm14[15],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,ymm14[31],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bl
               	movzbq	%bl, %rbx
               	orq	%rbp, %rbx
               	movl	$0x0, 0x60(%rsp)
               	movl	$0x0, 0x64(%rsp)
               	movl	$0x0, 0x68(%rsp)
               	movl	$0x0, 0x6c(%rsp)
               	movl	$0x0, 0x70(%rsp)
               	movl	$0x0, 0x74(%rsp)
               	movl	$0x0, 0x78(%rsp)
               	movl	$0x0, 0x7c(%rsp)
               	vmovups	0x40(%rsp), %ymm14
               	vpslldq	$0x10, %ymm14, %ymm0    # ymm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovups	%ymm0, 0x80(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	movl	$0x0, 0x60(%rsp)
               	movl	$0x0, 0x64(%rsp)
               	movl	$0x0, 0x68(%rsp)
               	movl	$0x0, 0x6c(%rsp)
               	movl	$0x0, 0x70(%rsp)
               	movl	$0x0, 0x74(%rsp)
               	movl	$0x0, 0x78(%rsp)
               	movl	$0x0, 0x7c(%rsp)
               	vmovups	0x40(%rsp), %ymm14
               	vpsrldq	$0x10, %ymm14, %ymm0    # ymm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovups	%ymm0, 0x80(%rsp)
               	vzeroupper
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rbx, %rax
               	movl	$0x8, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x90, %rsp
               	retq

<check_blends>:
               	subq	$0xa8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rdx, %r14
               	movq	%rsi, %rbp
               	vmovups	(%rbx), %ymm14
               	vmovups	%ymm14, 0x60(%rsp)
               	vmovups	(%rbp), %ymm14
               	vmovups	%ymm14, 0x40(%rsp)
               	movups	(%rbx), %xmm14
               	movups	%xmm14, 0x30(%rsp)
               	movups	(%rbp), %xmm14
               	movups	%xmm14, 0x20(%rsp)
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	movq	%rax, %rdx
               	andq	$0x7, %rdx
               	sarxq	%rdx, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x80(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x81(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm14
               	vmovups	0x40(%rsp), %ymm15
               	vpblendw	$0x0, %ymm15, %ymm14, %ymm0 # ymm0 = ymm14[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r15b
               	movzbq	%r15b, %r15
               	xorl	%esi, %esi
               	xorl	%eax, %eax
               	sarxq	%rsi, %rax, %rax
               	testb	$0x1, %al
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rsi, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r8,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x80(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x81(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x82(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x83(%rsp,%rcx)
               	incq	%rsi
               	cmpl	$0x8, %esi
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	0x40(%rsp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vblendps	$0x0, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0,1,2,3]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vblendps	$0x0, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2,3]
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm1
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vblendps	$0x0, %xmm15, %xmm14, %xmm0 # xmm0 = xmm14[0,1,2,3]
               	movups	%xmm0, 0xb0(%rsp)
               	leaq	0xb0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%eax, %eax
               	movl	$0xff, %ecx
               	movq	%rax, %rdx
               	andq	$0x7, %rdx
               	sarxq	%rdx, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x80(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x81(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm14
               	vmovups	0x40(%rsp), %ymm15
               	vpblendw	$0xff, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%esi, %esi
               	movl	$0xff, %eax
               	sarxq	%rsi, %rax, %rax
               	testb	$0x1, %al
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rsi, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r8,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x80(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x81(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x82(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x83(%rsp,%rcx)
               	incq	%rsi
               	cmpl	$0x8, %esi
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	0x40(%rsp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vblendps	$0xf, %xmm3, %xmm2, %xmm2 # xmm2 = xmm3[0,1,2,3]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vblendps	$0xf, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0,1,2,3]
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm1
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vblendps	$0xf, %xmm15, %xmm14, %xmm0 # xmm0 = xmm15[0,1,2,3]
               	movups	%xmm0, 0xb0(%rsp)
               	leaq	0xb0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%eax, %eax
               	movl	$0xa5, %ecx
               	movq	%rax, %rdx
               	andq	$0x7, %rdx
               	sarxq	%rdx, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x80(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x81(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm14
               	vmovups	0x40(%rsp), %ymm15
               	vpblendw	$0xa5, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[0],ymm14[1],ymm15[2],ymm14[3,4],ymm15[5],ymm14[6],ymm15[7,8],ymm14[9],ymm15[10],ymm14[11,12],ymm15[13],ymm14[14],ymm15[15]
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%esi, %esi
               	movl	$0xa5, %eax
               	sarxq	%rsi, %rax, %rax
               	testb	$0x1, %al
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rsi, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r8,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x80(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x81(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x82(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x83(%rsp,%rcx)
               	incq	%rsi
               	cmpl	$0x8, %esi
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	0x40(%rsp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vblendps	$0x5, %xmm3, %xmm2, %xmm2 # xmm2 = xmm3[0],xmm2[1],xmm3[2],xmm2[3]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vblendps	$0xa, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[1],xmm0[2],xmm1[3]
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm1
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vblendps	$0x5, %xmm15, %xmm14, %xmm0 # xmm0 = xmm15[0],xmm14[1],xmm15[2],xmm14[3]
               	movups	%xmm0, 0xb0(%rsp)
               	leaq	0xb0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%eax, %eax
               	movl	$0x5a, %ecx
               	movq	%rax, %rdx
               	andq	$0x7, %rdx
               	sarxq	%rdx, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x80(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x81(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm14
               	vmovups	0x40(%rsp), %ymm15
               	vpblendw	$0x5a, %ymm15, %ymm14, %ymm0 # ymm0 = ymm14[0],ymm15[1],ymm14[2],ymm15[3,4],ymm14[5],ymm15[6],ymm14[7,8],ymm15[9],ymm14[10],ymm15[11,12],ymm14[13],ymm15[14],ymm14[15]
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%esi, %esi
               	movl	$0x5a, %eax
               	sarxq	%rsi, %rax, %rax
               	testb	$0x1, %al
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rsi, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r8,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x80(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x81(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x82(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x83(%rsp,%rcx)
               	incq	%rsi
               	cmpl	$0x8, %esi
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	0x40(%rsp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vblendps	$0xa, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0],xmm3[1],xmm2[2],xmm3[3]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vblendps	$0x5, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0],xmm0[1],xmm1[2],xmm0[3]
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm1
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vblendps	$0xa, %xmm15, %xmm14, %xmm0 # xmm0 = xmm14[0],xmm15[1],xmm14[2],xmm15[3]
               	movups	%xmm0, 0xb0(%rsp)
               	leaq	0xb0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%eax, %eax
               	movl	$0x81, %ecx
               	movq	%rax, %rdx
               	andq	$0x7, %rdx
               	sarxq	%rdx, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x80(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x81(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm14
               	vmovups	0x40(%rsp), %ymm15
               	vpblendw	$0x81, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[0],ymm14[1,2,3,4,5,6],ymm15[7,8],ymm14[9,10,11,12,13,14],ymm15[15]
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%esi, %esi
               	movl	$0x81, %eax
               	sarxq	%rsi, %rax, %rax
               	testb	$0x1, %al
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rsi, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r8,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x80(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x81(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x82(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x83(%rsp,%rcx)
               	incq	%rsi
               	cmpl	$0x8, %esi
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	0x40(%rsp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vblendps	$0x1, %xmm3, %xmm2, %xmm2 # xmm2 = xmm3[0],xmm2[1,2,3]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vblendps	$0x8, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[3]
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm1
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vblendps	$0x1, %xmm15, %xmm14, %xmm0 # xmm0 = xmm15[0],xmm14[1,2,3]
               	movups	%xmm0, 0xb0(%rsp)
               	leaq	0xb0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%eax, %eax
               	movl	$0xf, %ecx
               	movq	%rax, %rdx
               	andq	$0x7, %rdx
               	sarxq	%rdx, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rax, %rsi
               	shlq	%rsi
               	movzbq	0x1(%r8,%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r8,%rsi), %rdx
               	orq	%rdx, %rcx
               	movb	%cl, 0x80(%rsp,%rsi)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x81(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm14
               	vmovups	0x40(%rsp), %ymm15
               	vpblendw	$0xf, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[0,1,2,3],ymm14[4,5,6,7],ymm15[8,9,10,11],ymm14[12,13,14,15]
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%esi, %esi
               	movl	$0xf, %eax
               	sarxq	%rsi, %rax, %rax
               	testb	$0x1, %al
               	movq	%rbx, %r8
               	cmovneq	%rbp, %r8
               	movq	%rsi, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r8,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r8,%rcx), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x80(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x81(%rsp,%rcx)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x82(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x83(%rsp,%rcx)
               	incq	%rsi
               	cmpl	$0x8, %esi
               	jl	<addr>
               	vmovups	0x60(%rsp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	0x40(%rsp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vblendps	$0xf, %xmm3, %xmm2, %xmm2 # xmm2 = xmm3[0,1,2,3]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vblendps	$0x0, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2,3]
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm1
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	movups	0x30(%rsp), %xmm14
               	movups	0x20(%rsp), %xmm15
               	vblendps	$0xf, %xmm15, %xmm14, %xmm0 # xmm0 = xmm15[0,1,2,3]
               	movups	%xmm0, 0xb0(%rsp)
               	leaq	0xb0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x80(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x20, %eax
               	jge	<addr>
               	testb	$-0x80, (%r14,%rax)
               	je	<addr>
               	movzbq	(%rbp,%rax), %rcx
               	jmp	<addr>
               	movzbq	%cs:(%rbx,%rax), %rcx
               	jmp	<addr>
               	vmovups	(%r14), %ymm0
               	vmovups	0x60(%rsp), %ymm14
               	vpblendvb	%ymm0, 0x40(%rsp), %ymm14, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	vzeroupper
               	leaq	0xa0(%rsp), %rdi
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%r15, %rax
               	movl	$0x10, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0xa8, %rsp
               	retq

<check_mpsadbw>:
               	subq	$0x88, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movq	%rsi, %rbp
               	vmovups	(%rbx), %ymm0
               	vmovups	(%rbp), %ymm1
               	xorl	%r14d, %r14d
               	xorl	%eax, %eax
               	leaq	(%r14,%r14,2), %rcx
               	sarxq	%rcx, %rax, %rcx
               	movq	%r14, %rsi
               	shlq	$0x4, %rsi
               	movslq	%ecx, %rcx
               	movq	%rcx, %rdx
               	sarq	$0x2, %rdx
               	andq	$0x1, %rdx
               	shlq	$0x2, %rdx
               	leaq	(%rsi,%rdx), %r8
               	andq	$0x3, %rcx
               	shlq	$0x2, %rcx
               	addq	%rsi, %rcx
               	movq	%r14, %r9
               	shlq	$0x3, %r9
               	leaq	(%r8,%rax), %rdx
               	movzbq	(%rbx,%rdx), %rsi
               	movzbq	(%rbp,%rcx), %rdi
               	subq	%rdi, %rsi
               	movq	%rsi, %rdi
               	negq	%rdi
               	testl	%esi, %esi
               	cmovgeq	%rsi, %rdi
               	movzbq	0x1(%rbx,%rdx), %rsi
               	movzbq	0x1(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rsi, %rdi
               	movzbq	0x2(%rbx,%rdx), %rsi
               	movzbq	0x2(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rdi, %rsi
               	movzbq	0x3(%rbx,%rdx), %rdx
               	movzbq	0x3(%rbp,%rcx), %rdi
               	subq	%rdi, %rdx
               	movq	%rdx, %rdi
               	negq	%rdi
               	testl	%edx, %edx
               	cmovlq	%rdi, %rdx
               	addq	%rdx, %rsi
               	leaq	(%r9,%rax), %rdx
               	shlq	%rdx
               	movb	%sil, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rsi
               	movb	%sil, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	incq	%r14
               	cmpl	$0x2, %r14d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vmovdqa	%xmm1, %xmm3
               	vmpsadbw	$0x0, %xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm3
               	vextracti128	$0x1, %ymm1, %xmm4
               	vmpsadbw	$0x0, %xmm4, %xmm3, %xmm3
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm4, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vmovq	%xmm3, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm3, %rax
               	movapd	%xmm4, %xmm3
               	vpinsrq	$0x1, %rax, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm2, %ymm2
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x40(%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	0x20(%rsp), %ymm1
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r15b
               	movzbq	%r15b, %r15
               	xorl	%r14d, %r14d
               	movl	$0x5, %eax
               	leaq	(%r14,%r14,2), %rcx
               	sarxq	%rcx, %rax, %rax
               	movq	%r14, %rdx
               	shlq	$0x4, %rdx
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	sarq	$0x2, %rcx
               	andq	$0x1, %rcx
               	shlq	$0x2, %rcx
               	leaq	(%rdx,%rcx), %r8
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r9
               	shlq	$0x3, %r9
               	leaq	(%r8,%rax), %rdx
               	movzbq	(%rbx,%rdx), %rsi
               	movzbq	(%rbp,%rcx), %rdi
               	subq	%rdi, %rsi
               	movq	%rsi, %rdi
               	negq	%rdi
               	testl	%esi, %esi
               	cmovgeq	%rsi, %rdi
               	movzbq	0x1(%rbx,%rdx), %rsi
               	movzbq	0x1(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rsi, %rdi
               	movzbq	0x2(%rbx,%rdx), %rsi
               	movzbq	0x2(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rdi, %rsi
               	movzbq	0x3(%rbx,%rdx), %rdx
               	movzbq	0x3(%rbp,%rcx), %rdi
               	subq	%rdi, %rdx
               	movq	%rdx, %rdi
               	negq	%rdi
               	testl	%edx, %edx
               	cmovlq	%rdi, %rdx
               	addq	%rdx, %rsi
               	leaq	(%r9,%rax), %rdx
               	shlq	%rdx
               	movb	%sil, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rsi
               	movb	%sil, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	incq	%r14
               	cmpl	$0x2, %r14d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vmovdqa	%xmm1, %xmm3
               	vmpsadbw	$0x5, %xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm3
               	vextracti128	$0x1, %ymm1, %xmm4
               	vmpsadbw	$0x0, %xmm4, %xmm3, %xmm3
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm4, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vmovq	%xmm3, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm3, %rax
               	movapd	%xmm4, %xmm3
               	vpinsrq	$0x1, %rax, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm2, %ymm2
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x40(%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	0x20(%rsp), %ymm1
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%r14d, %r14d
               	movl	$0x2d, %eax
               	leaq	(%r14,%r14,2), %rcx
               	sarxq	%rcx, %rax, %rax
               	movq	%r14, %rdx
               	shlq	$0x4, %rdx
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	sarq	$0x2, %rcx
               	andq	$0x1, %rcx
               	shlq	$0x2, %rcx
               	leaq	(%rdx,%rcx), %r8
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r9
               	shlq	$0x3, %r9
               	leaq	(%r8,%rax), %rdx
               	movzbq	(%rbx,%rdx), %rsi
               	movzbq	(%rbp,%rcx), %rdi
               	subq	%rdi, %rsi
               	movq	%rsi, %rdi
               	negq	%rdi
               	testl	%esi, %esi
               	cmovgeq	%rsi, %rdi
               	movzbq	0x1(%rbx,%rdx), %rsi
               	movzbq	0x1(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rsi, %rdi
               	movzbq	0x2(%rbx,%rdx), %rsi
               	movzbq	0x2(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rdi, %rsi
               	movzbq	0x3(%rbx,%rdx), %rdx
               	movzbq	0x3(%rbp,%rcx), %rdi
               	subq	%rdi, %rdx
               	movq	%rdx, %rdi
               	negq	%rdi
               	testl	%edx, %edx
               	cmovlq	%rdi, %rdx
               	addq	%rdx, %rsi
               	leaq	(%r9,%rax), %rdx
               	shlq	%rdx
               	movb	%sil, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rsi
               	movb	%sil, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	incq	%r14
               	cmpl	$0x2, %r14d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vmovdqa	%xmm1, %xmm3
               	vmpsadbw	$0x2d, %xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm3
               	vextracti128	$0x1, %ymm1, %xmm4
               	vmpsadbw	$0x5, %xmm4, %xmm3, %xmm3
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm4, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vmovq	%xmm3, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm3, %rax
               	movapd	%xmm4, %xmm3
               	vpinsrq	$0x1, %rax, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm2, %ymm2
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x40(%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	0x20(%rsp), %ymm1
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%r14d, %r14d
               	movl	$0x3f, %eax
               	leaq	(%r14,%r14,2), %rcx
               	sarxq	%rcx, %rax, %rax
               	movq	%r14, %rdx
               	shlq	$0x4, %rdx
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	sarq	$0x2, %rcx
               	andq	$0x1, %rcx
               	shlq	$0x2, %rcx
               	leaq	(%rdx,%rcx), %r8
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r9
               	shlq	$0x3, %r9
               	leaq	(%r8,%rax), %rdx
               	movzbq	(%rbx,%rdx), %rsi
               	movzbq	(%rbp,%rcx), %rdi
               	subq	%rdi, %rsi
               	movq	%rsi, %rdi
               	negq	%rdi
               	testl	%esi, %esi
               	cmovgeq	%rsi, %rdi
               	movzbq	0x1(%rbx,%rdx), %rsi
               	movzbq	0x1(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rsi, %rdi
               	movzbq	0x2(%rbx,%rdx), %rsi
               	movzbq	0x2(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rdi, %rsi
               	movzbq	0x3(%rbx,%rdx), %rdx
               	movzbq	0x3(%rbp,%rcx), %rdi
               	subq	%rdi, %rdx
               	movq	%rdx, %rdi
               	negq	%rdi
               	testl	%edx, %edx
               	cmovlq	%rdi, %rdx
               	addq	%rdx, %rsi
               	leaq	(%r9,%rax), %rdx
               	shlq	%rdx
               	movb	%sil, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rsi
               	movb	%sil, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	incq	%r14
               	cmpl	$0x2, %r14d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vmovdqa	%xmm1, %xmm3
               	vmpsadbw	$0x3f, %xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm3
               	vextracti128	$0x1, %ymm1, %xmm4
               	vmpsadbw	$0x7, %xmm4, %xmm3, %xmm3
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm4, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vmovq	%xmm3, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm3, %rax
               	movapd	%xmm4, %xmm3
               	vpinsrq	$0x1, %rax, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm2, %ymm2
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x40(%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	0x20(%rsp), %ymm1
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%r14d, %r14d
               	movl	$0x12, %eax
               	leaq	(%r14,%r14,2), %rcx
               	sarxq	%rcx, %rax, %rax
               	movq	%r14, %rdx
               	shlq	$0x4, %rdx
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	sarq	$0x2, %rcx
               	andq	$0x1, %rcx
               	shlq	$0x2, %rcx
               	leaq	(%rdx,%rcx), %r8
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r9
               	shlq	$0x3, %r9
               	leaq	(%r8,%rax), %rdx
               	movzbq	(%rbx,%rdx), %rsi
               	movzbq	(%rbp,%rcx), %rdi
               	subq	%rdi, %rsi
               	movq	%rsi, %rdi
               	negq	%rdi
               	testl	%esi, %esi
               	cmovgeq	%rsi, %rdi
               	movzbq	0x1(%rbx,%rdx), %rsi
               	movzbq	0x1(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rsi, %rdi
               	movzbq	0x2(%rbx,%rdx), %rsi
               	movzbq	0x2(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rdi, %rsi
               	movzbq	0x3(%rbx,%rdx), %rdx
               	movzbq	0x3(%rbp,%rcx), %rdi
               	subq	%rdi, %rdx
               	movq	%rdx, %rdi
               	negq	%rdi
               	testl	%edx, %edx
               	cmovlq	%rdi, %rdx
               	addq	%rdx, %rsi
               	leaq	(%r9,%rax), %rdx
               	shlq	%rdx
               	movb	%sil, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rsi
               	movb	%sil, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	incq	%r14
               	cmpl	$0x2, %r14d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vmovdqa	%xmm1, %xmm3
               	vmpsadbw	$0x12, %xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm3
               	vextracti128	$0x1, %ymm1, %xmm4
               	vmpsadbw	$0x2, %xmm4, %xmm3, %xmm3
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm4, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vmovq	%xmm3, %rax
               	vmovq	%rax, %xmm4
               	vpextrq	$0x1, %xmm3, %rax
               	movapd	%xmm4, %xmm3
               	vpinsrq	$0x1, %rax, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm2, %ymm2
               	vmovups	%ymm2, 0x80(%rsp)
               	vmovups	%ymm0, 0x40(%rsp)
               	vmovups	%ymm1, 0x20(%rsp)
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	vmovups	0x40(%rsp), %ymm0
               	vmovups	0x20(%rsp), %ymm1
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	xorl	%r14d, %r14d
               	movl	$0x38, %eax
               	leaq	(%r14,%r14,2), %rcx
               	sarxq	%rcx, %rax, %rax
               	movq	%r14, %rdx
               	shlq	$0x4, %rdx
               	movslq	%eax, %rax
               	movq	%rax, %rcx
               	sarq	$0x2, %rcx
               	andq	$0x1, %rcx
               	shlq	$0x2, %rcx
               	leaq	(%rdx,%rcx), %r8
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r9
               	shlq	$0x3, %r9
               	leaq	(%r8,%rax), %rdx
               	movzbq	(%rbx,%rdx), %rsi
               	movzbq	(%rbp,%rcx), %rdi
               	subq	%rdi, %rsi
               	movq	%rsi, %rdi
               	negq	%rdi
               	testl	%esi, %esi
               	cmovgeq	%rsi, %rdi
               	movzbq	0x1(%rbx,%rdx), %rsi
               	movzbq	0x1(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rsi, %rdi
               	movzbq	0x2(%rbx,%rdx), %rsi
               	movzbq	0x2(%rbp,%rcx), %r10
               	subq	%r10, %rsi
               	movq	%rsi, %r10
               	negq	%r10
               	testl	%esi, %esi
               	cmovlq	%r10, %rsi
               	addq	%rdi, %rsi
               	movzbq	0x3(%rbx,%rdx), %rdx
               	movzbq	0x3(%rbp,%rcx), %rdi
               	subq	%rdi, %rdx
               	movq	%rdx, %rdi
               	negq	%rdi
               	testl	%edx, %edx
               	cmovlq	%rdi, %rdx
               	addq	%rdx, %rsi
               	leaq	(%r9,%rax), %rdx
               	shlq	%rdx
               	movb	%sil, 0x60(%rsp,%rdx)
               	shrq	$0x8, %rsi
               	movb	%sil, 0x61(%rsp,%rdx)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	incq	%r14
               	cmpl	$0x2, %r14d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm2
               	vmovdqa	%xmm1, %xmm3
               	vmpsadbw	$0x38, %xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vmpsadbw	$0x7, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm1
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0x80(%rsp)
               	vzeroupper
               	leaq	0x80(%rsp), %rdi
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%r15, %rax
               	movl	$0x40, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x88, %rsp
               	retq

<check_broadcasts>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x58, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	subq	$0x60, %rsp
               	andq	$-0x20, %rsp
               	movq	%rdi, %rbx
               	movups	(%rbx), %xmm14
               	movups	%xmm14, -0x50(%rbp)
               	xorl	%r14d, %r14d
               	movq	%r14, %r15
               	jmp	<addr>
               	movups	(%rax), %xmm0
               	movups	%xmm0, -0x10(%rbp)
               	leaq	%cs:-0x10(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	incq	%r14
               	cmpl	$0x4, %r14d
               	jge	<addr>
               	movl	$0x1, %eax
               	shlxq	%r14, %rax, %rax
               	movslq	%eax, %rsi
               	xorl	%r11d, %r11d
               	leaq	-0x1(%rsi), %rdi
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %r11d
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movq	%rdi, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rcx
               	movzbq	(%rbx,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movl	%esi, %r8d
               	imull	%r11d, %r8d
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	(%r8,%rax), %r9d
               	movslq	%r9d, %r9
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rcx, %r10
               	movb	%r10b, -0x40(%rbp,%r9)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	incl	%r11d
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %r11d
               	jl	<addr>
               	testl	%r14d, %r14d
               	jne	<addr>
               	movups	-0x50(%rbp), %xmm14
               	vpextrb	$0x0, %xmm14, %eax
               	movsbq	%al, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastb	%xmm0, %xmm0
               	leaq	0x40(%rsp), %rax
               	movups	%xmm0, 0x40(%rsp)
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x1, %r14d
               	jne	<addr>
               	movups	-0x50(%rbp), %xmm14
               	vpextrw	$0x0, %xmm14, %eax
               	movswq	%ax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastw	%xmm0, %xmm0
               	leaq	0x50(%rsp), %rax
               	movups	%xmm0, 0x50(%rsp)
               	jmp	<addr>
               	cmpl	$0x2, %r14d
               	jne	<addr>
               	movups	-0x50(%rbp), %xmm14
               	vmovd	%xmm14, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastd	%xmm0, %xmm0
               	leaq	(%rsp), %rax
               	movups	%xmm0, (%rsp)
               	jmp	<addr>
               	movups	-0x50(%rbp), %xmm14
               	vmovq	%xmm14, %rax
               	vmovq	%rax, %xmm0
               	vpbroadcastq	%xmm0, %xmm0
               	leaq	0x20(%rsp), %rax
               	movups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x40(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x3f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x3e(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x3d(%rbp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x3c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x3b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x3a(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x39(%rbp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x38(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x37(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x36(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x35(%rbp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x34(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x33(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x32(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x31(%rbp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x30(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x2f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x2e(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x2d(%rbp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x2c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x2b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x2a(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x29(%rbp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x28(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x27(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x26(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x25(%rbp)
               	movzbq	0x3(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x24(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x23(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x22(%rbp)
               	shrq	$0x18, %rax
               	movb	%al, -0x21(%rbp)
               	movups	(%rbx), %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm1
               	vpbroadcastd	%xmm1, %xmm1
               	movups	%xmm1, 0x40(%rsp)
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vzeroupper
               	leaq	0x40(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	movq	%r15, %r14
               	orq	%rcx, %r14
               	movzbq	0x7(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x40(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x3f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x3e(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x3d(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x3c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x3b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x3a(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x39(%rbp)
               	movzbq	0x7(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x38(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x37(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x36(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x35(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x34(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x33(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x32(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x31(%rbp)
               	movzbq	0x7(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x30(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x2f(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x2e(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x2d(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x2c(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x2b(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x2a(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x29(%rbp)
               	movzbq	0x7(%rbx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rbx), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rbx), %rcx
               	orq	%rcx, %rax
               	movb	%al, -0x28(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, -0x27(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, -0x26(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, -0x25(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, -0x24(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, -0x23(%rbp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, -0x22(%rbp)
               	shrq	$0x38, %rax
               	movb	%al, -0x21(%rbp)
               	movups	(%rbx), %xmm0
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm1
               	vpbroadcastq	%xmm1, %xmm1
               	movups	%xmm1, 0x50(%rsp)
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	vzeroupper
               	leaq	0x50(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x20(%rsp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %r14
               	leaq	-0x40(%rbp), %rsi
               	vmovups	(%rbx), %xmm14
               	vmovups	%xmm14, (%rsi)
               	leaq	0x10(%rsi), %rax
               	vmovups	(%rbx), %xmm14
               	vmovups	%xmm14, (%rax)
               	movups	-0x50(%rbp), %xmm0
               	vmovdqa	%xmm0, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	vzeroupper
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%r14, %rax
               	movl	$0x80, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	movq	%rcx, %rax
               	leaq	-0x70(%rbp), %rsp
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1d8, %rsp            # imm = 0x1D8
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x180, %rsp            # imm = 0x180
               	andq	$-0x20, %rsp
               	xorl	%r10d, %r10d
               	movq	%r10, -0x1c8(%rbp)
               	movq	-0x1c8(%rbp), %r13
               	jmp	<addr>
               	movq	%r13, %r10
               	movq	-0xa8(%rbp), %r13
               	orl	%r10d, %r13d
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	orl	%eax, %r13d
               	leaq	-0xa0(%rbp), %rdi
               	callq	<addr>
               	orl	%eax, %r13d
               	addl	$0x1, -0x1c8(%rbp)
               	movq	-0x1c8(%rbp), %rax
               	cmpl	$0xc8, %eax
               	jge	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, -0xa0(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x20, %ecx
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
               	movb	%al, -0x80(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x20, %ecx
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
               	movb	%al, -0x60(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x20, %ecx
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
               	vmovups	-0xa0(%rbp), %ymm14
               	vmovups	%ymm14, -0xc0(%rbp)
               	xorl	%r14d, %r14d
               	movq	%r14, %r15
               	leaq	<rip>, %rax # <addr>
               	movslq	(%rax,%r14,4), %rbx
               	movq	%rbx, %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0xc0(%rbp), %ymm14
               	vmovq	%rbx, %xmm15
               	vpsllw	%xmm15, %ymm14, %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	movq	%rbx, %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0xc0(%rbp), %ymm14
               	vmovq	%rbx, %xmm15
               	vpsrlw	%xmm15, %ymm14, %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	movq	%rbx, %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	movl	$0x2, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0xc0(%rbp), %ymm14
               	vmovq	%rbx, %xmm15
               	vpsraw	%xmm15, %ymm14, %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	leaq	%cs:-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	movq	%rbx, %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x4, %edx
               	movl	$0x2, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0xc0(%rbp), %ymm14
               	vmovq	%rbx, %xmm15
               	vpsrad	%xmm15, %ymm14, %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r15
               	incq	%r14
               	cmpl	$0xb, %r14d
               	jb	<addr>
               	vzeroupper
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	testq	%r15, %r15
               	cmoveq	%rcx, %rax
               	orl	%eax, %r13d
               	leaq	-0x80(%rbp), %r15
               	vmovups	-0xa0(%rbp), %ymm14
               	vmovups	%ymm14, -0xc0(%rbp)
               	xorl	%ebx, %ebx
               	movq	%rbx, %r14
               	leaq	-0x8(%rbp), %rax
               	movq	(%r15), %r10
               	movq	%r10, (%rax)
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rax
               	vmovdqu	-0xc0(%rbp), %xmm0
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsllw	%xmm14, %xmm0, %xmm0
               	vmovdqu	-0xb0(%rbp), %xmm1
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsllw	%xmm14, %xmm1, %xmm1
               	vmovq	%xmm0, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm0, %rcx
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rcx, %xmm0, %xmm0
               	vmovq	%xmm1, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm1, %rcx
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rcx, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm14
               	vmovups	%ymm14, -0xe0(%rbp)
               	vmovdqu	-0xc0(%rbp), %xmm0
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpslld	%xmm14, %xmm0, %xmm0
               	vmovdqu	-0xb0(%rbp), %xmm1
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpslld	%xmm14, %xmm1, %xmm1
               	vmovq	%xmm0, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm0, %rcx
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rcx, %xmm0, %xmm0
               	vmovq	%xmm1, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm1, %rcx
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rcx, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm14
               	vmovups	%ymm14, -0x100(%rbp)
               	vmovdqu	-0xc0(%rbp), %xmm0
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsllq	%xmm14, %xmm0, %xmm0
               	vmovdqu	-0xb0(%rbp), %xmm1
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsllq	%xmm14, %xmm1, %xmm1
               	vmovq	%xmm0, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm0, %rcx
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rcx, %xmm0, %xmm0
               	vmovq	%xmm1, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm1, %rcx
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rcx, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm14
               	vmovups	%ymm14, -0x120(%rbp)
               	vmovdqu	-0xc0(%rbp), %xmm0
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrlw	%xmm14, %xmm0, %xmm0
               	vmovdqu	-0xb0(%rbp), %xmm1
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrlw	%xmm14, %xmm1, %xmm1
               	vmovq	%xmm0, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm0, %rcx
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rcx, %xmm0, %xmm0
               	vmovq	%xmm1, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm1, %rcx
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rcx, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm14
               	vmovups	%ymm14, -0x140(%rbp)
               	vmovdqu	-0xc0(%rbp), %xmm0
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	movslq	%ecx, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrld	%xmm14, %xmm0, %xmm0
               	vmovdqu	-0xb0(%rbp), %xmm1
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	movslq	%ecx, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrld	%xmm14, %xmm1, %xmm1
               	vmovq	%xmm0, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm0, %rcx
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rcx, %xmm0, %xmm0
               	vmovq	%xmm1, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm1, %rcx
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rcx, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm14
               	vmovups	%ymm14, -0x160(%rbp)
               	vmovdqu	-0xc0(%rbp), %xmm0
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	movslq	%ecx, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrlq	%xmm14, %xmm0, %xmm0
               	vmovdqu	-0xb0(%rbp), %xmm1
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	movslq	%ecx, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrlq	%xmm14, %xmm1, %xmm1
               	vmovq	%xmm0, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm0, %rcx
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rcx, %xmm0, %xmm0
               	vmovq	%xmm1, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm1, %rcx
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rcx, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm14
               	vmovups	%ymm14, -0x180(%rbp)
               	vmovdqu	-0xc0(%rbp), %xmm0
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	movslq	%ecx, %rcx
               	vmovq	%rcx, %xmm14
               	vpsraw	%xmm14, %xmm0, %xmm0
               	vmovdqu	-0xb0(%rbp), %xmm1
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	movslq	%ecx, %rcx
               	vmovq	%rcx, %xmm14
               	vpsraw	%xmm14, %xmm1, %xmm1
               	vmovq	%xmm0, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm0, %rcx
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rcx, %xmm0, %xmm0
               	vmovq	%xmm1, %rcx
               	vmovq	%rcx, %xmm2
               	vpextrq	$0x1, %xmm1, %rcx
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rcx, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm14
               	vmovups	%ymm14, -0x1a0(%rbp)
               	vmovdqu	-0xc0(%rbp), %xmm0
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovbeq	%rax, %rcx
               	movslq	%ecx, %rcx
               	vmovq	%rcx, %xmm14
               	vpsrad	%xmm14, %xmm0, %xmm0
               	vmovdqu	-0xb0(%rbp), %xmm1
               	movl	$0x40, %ecx
               	cmpq	$0x40, %rax
               	cmovaq	%rcx, %rax
               	movslq	%eax, %rax
               	vmovq	%rax, %xmm14
               	vpsrad	%xmm14, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm14
               	vmovups	%ymm14, -0x1c0(%rbp)
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0xe0(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x100(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x8, %edx
               	xorl	%ecx, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	%cs:-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x140(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x4, %edx
               	movl	$0x1, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x160(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x8, %edx
               	movl	$0x1, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x180(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	movl	$0x2, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x1a0(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x4, %edx
               	movl	$0x2, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x1c0(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	incq	%rbx
               	cmpl	$0xc, %ebx
               	jb	<addr>
               	vzeroupper
               	movl	$0x2, %eax
               	xorl	%ecx, %ecx
               	testq	%r14, %r14
               	cmoveq	%rcx, %rax
               	movl	%r13d, %r10d
               	orl	%eax, %r10d
               	movq	%r10, -0xa8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	callq	<addr>
               	movq	-0xa8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xa8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0xa8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xa8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	leaq	-0x60(%rbp), %rdx
               	callq	<addr>
               	movq	-0xa8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xa8(%rbp)
               	movups	-0xa0(%rbp), %xmm0
               	vpmovsxbw	%xmm0, %xmm1
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovsxbw	%xmm2, %xmm2
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, (%rsp)
               	vpmovsxbd	%xmm0, %xmm1
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmovsxbd	%xmm2, %xmm2
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0x20(%rsp)
               	vpmovsxbq	%xmm0, %xmm1
               	vpsrldq	$0x2, %xmm0, %xmm2      # xmm2 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmovsxbq	%xmm2, %xmm2
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0x40(%rsp)
               	vpmovsxwd	%xmm0, %xmm1
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovsxwd	%xmm2, %xmm2
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0x60(%rsp)
               	vpmovsxwq	%xmm0, %xmm1
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmovsxwq	%xmm2, %xmm2
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0x80(%rsp)
               	vpmovsxdq	%xmm0, %xmm1
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovsxdq	%xmm2, %xmm2
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0xa0(%rsp)
               	vpmovzxbw	%xmm0, %xmm1    # xmm1 = xmm0[0],zero,xmm0[1],zero,xmm0[2],zero,xmm0[3],zero,xmm0[4],zero,xmm0[5],zero,xmm0[6],zero,xmm0[7],zero
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovzxbw	%xmm2, %xmm2    # xmm2 = xmm2[0],zero,xmm2[1],zero,xmm2[2],zero,xmm2[3],zero,xmm2[4],zero,xmm2[5],zero,xmm2[6],zero,xmm2[7],zero
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0xc0(%rsp)
               	vpmovzxbd	%xmm0, %xmm1    # xmm1 = xmm0[0],zero,zero,zero,xmm0[1],zero,zero,zero,xmm0[2],zero,zero,zero,xmm0[3],zero,zero,zero
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmovzxbd	%xmm2, %xmm2    # xmm2 = xmm2[0],zero,zero,zero,xmm2[1],zero,zero,zero,xmm2[2],zero,zero,zero,xmm2[3],zero,zero,zero
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0xe0(%rsp)
               	vpmovzxbq	%xmm0, %xmm1    # xmm1 = xmm0[0],zero,zero,zero,zero,zero,zero,zero,xmm0[1],zero,zero,zero,zero,zero,zero,zero
               	vpsrldq	$0x2, %xmm0, %xmm2      # xmm2 = xmm0[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmovzxbq	%xmm2, %xmm2    # xmm2 = xmm2[0],zero,zero,zero,zero,zero,zero,zero,xmm2[1],zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0x100(%rsp)
               	vpmovzxwd	%xmm0, %xmm1    # xmm1 = xmm0[0],zero,xmm0[1],zero,xmm0[2],zero,xmm0[3],zero
               	vpsrldq	$0x8, %xmm0, %xmm2      # xmm2 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovzxwd	%xmm2, %xmm2    # xmm2 = xmm2[0],zero,xmm2[1],zero,xmm2[2],zero,xmm2[3],zero
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0x120(%rsp)
               	vpmovzxwq	%xmm0, %xmm1    # xmm1 = xmm0[0],zero,zero,zero,xmm0[1],zero,zero,zero
               	vpsrldq	$0x4, %xmm0, %xmm2      # xmm2 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmovzxwq	%xmm2, %xmm2    # xmm2 = xmm2[0],zero,zero,zero,xmm2[1],zero,zero,zero
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm3, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm2, %rax
               	vmovq	%rax, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	movapd	%xmm3, %xmm2
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	vmovups	%ymm1, 0x140(%rsp)
               	vpmovzxdq	%xmm0, %xmm1    # xmm1 = xmm0[0],zero,xmm0[1],zero
               	vpsrldq	$0x8, %xmm0, %xmm0      # xmm0 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovzxdq	%xmm0, %xmm0    # xmm0 = xmm0[0],zero,xmm0[1],zero
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm1, %rax
               	movapd	%xmm2, %xmm1
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm0, %rax
               	movapd	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0x160(%rsp)
               	xorl	%r14d, %r14d
               	vzeroupper
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0x2aaaaaab, %r14, %rax # imm = 0x2AAAAAAB
               	shrq	$0x20, %rax
               	imulq	$0x6, %rax, %rdx
               	movq	%r14, %rax
               	subq	%rdx, %rax
               	shlq	$0x3, %rax
               	addq	%rcx, %rax
               	xorl	%r11d, %r11d
               	movl	(%rax), %r15d
               	leal	-0x1(%r15), %edi
               	movl	%r15d, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %edx
               	movslq	%edx, %r13
               	movslq	%ecx, %rcx
               	movq	$-0x1, %rdx
               	shlxq	%rcx, %rdx, %r12
               	movl	0x4(%rax), %esi
               	movl	$0x20, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %r11d
               	jge	<addr>
               	cmpl	$0x6, %r14d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	xorl	%ecx, %ecx
               	movl	%r15d, %r8d
               	imull	%r11d, %r8d
               	movq	%rdi, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%r8,%rax), %r9d
               	movslq	%r9d, %r9
               	movzbq	-0xa0(%rbp,%r9), %r9
               	orq	%r9, %rcx
               	decl	%eax
               	testl	%eax, %eax
               	jge	<addr>
               	testq	%r10, %r10
               	je	<addr>
               	nopl	(%rax)
               	cmpl	$0x8, %r15d
               	jge	<addr>
               	shrxq	%r13, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	orq	%r12, %rcx
               	movl	%esi, %r8d
               	imull	%r11d, %r8d
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	%cs:(%r8,%rax), %r9d
               	movslq	%r9d, %r9
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rcx, %r10
               	movb	%r10b, -0x40(%rbp,%r9)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	incl	%r11d
               	movl	$0x20, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %r11d
               	jl	<addr>
               	leaq	%cs:(%rsp), %rax
               	movq	%r14, %rcx
               	shlq	$0x5, %rcx
               	addq	%rcx, %rax
               	vmovups	(%rax), %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	vzeroupper
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r14
               	cmpl	$0xc, %r14d
               	jl	<addr>
               	xorl	%r13d, %r13d
               	jmp	<addr>
               	movl	$0x20, %r13d
               	jmp	<addr>
               	movq	%r13, %rax
               	leaq	-0x200(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
