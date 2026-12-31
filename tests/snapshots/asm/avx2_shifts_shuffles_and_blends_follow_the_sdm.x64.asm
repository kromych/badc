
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
               	subq	$0x120, %rsp            # imm = 0x120
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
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
               	movb	%al, 0xd0(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0xd1(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0xd2(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0xd3(%rsp)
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
               	movb	%al, 0xd4(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0xd5(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0xd6(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0xd7(%rsp)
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
               	movb	%al, 0xd8(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0xd9(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0xda(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0xdb(%rsp)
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
               	movb	%al, 0xdc(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0xdd(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0xde(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0xdf(%rsp)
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
               	movb	%al, 0xe0(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0xe1(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0xe2(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0xe3(%rsp)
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
               	movb	%al, 0xe4(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0xe5(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0xe6(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0xe7(%rsp)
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
               	movb	%al, 0xe8(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0xe9(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0xea(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0xeb(%rsp)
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
               	movb	%al, 0xec(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0xed(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0xee(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0xef(%rsp)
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
               	movb	%cl, 0xf0(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	movb	%al, 0xf1(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	movb	%al, 0xf2(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0xf3(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0xf4(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	movb	%al, 0xf5(%rsp)
               	shrq	$0x30, %rcx
               	andl	$0xff, %ecx
               	xorl	%esi, %esi
               	movw	%cx, 0xf6(%rsp)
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
               	movb	%cl, 0xf8(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	movb	%al, 0xf9(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	movb	%al, 0xfa(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0xfb(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0xfc(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	movb	%al, 0xfd(%rsp)
               	shrq	$0x30, %rcx
               	andl	$0xff, %ecx
               	movw	%cx, 0xfe(%rsp)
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
               	movb	%cl, 0x100(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	movb	%al, 0x101(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	movb	%al, 0x102(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x103(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0x104(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	movb	%al, 0x105(%rsp)
               	shrq	$0x30, %rcx
               	andl	$0xff, %ecx
               	movw	%cx, 0x106(%rsp)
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
               	movb	%cl, 0x108(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x8, %rax
               	movb	%al, 0x109(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x10, %rax
               	movb	%al, 0x10a(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x18, %rax
               	movb	%al, 0x10b(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x20, %rax
               	movb	%al, 0x10c(%rsp)
               	movq	%rcx, %rax
               	shrq	$0x28, %rax
               	movb	%al, 0x10d(%rsp)
               	shrq	$0x30, %rcx
               	andl	$0xff, %ecx
               	movw	%cx, 0x10e(%rsp)
               	vmovups	(%rbx), %ymm2
               	vmovups	0xd0(%rsp), %ymm0
               	vmovups	0xf0(%rsp), %ymm3
               	vmovups	(%rbx), %xmm14
               	vmovups	%xmm14, 0xc0(%rsp)
               	vmovdqa	%xmm0, %xmm14
               	vmovups	%xmm14, 0xb0(%rsp)
               	vmovdqa	%xmm3, %xmm14
               	vmovups	%xmm14, 0xa0(%rsp)
               	vpsllvd	%ymm0, %ymm2, %ymm1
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
               	movzbq	0xd3(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xd2(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd1(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd0(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x110(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x111(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x112(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x113(%rsp)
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
               	movzbq	0xd7(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xd6(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd5(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd4(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x114(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x115(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x116(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x117(%rsp)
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
               	movzbq	0xdb(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xda(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd9(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd8(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x118(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x119(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x11a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x11b(%rsp)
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
               	movzbq	0xdf(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xde(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xdd(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xdc(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x11c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x11e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x11f(%rsp)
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
               	movzbq	0xe3(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe2(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe1(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe0(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x120(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x121(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x122(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x123(%rsp)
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
               	movzbq	0xe7(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe6(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe5(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe4(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x124(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x125(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x126(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x127(%rsp)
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
               	movzbq	0xeb(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xea(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe9(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe8(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x128(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x129(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x12a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x12b(%rsp)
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
               	movzbq	0xef(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xee(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xed(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xec(%rsp), %rdx
               	orq	%rdx, %rax
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rsi, %rax
               	movb	%al, 0x12c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x12d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x12e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x12f(%rsp)
               	vmovq	%xmm1, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm4
               	vmovq	%xmm4, %rcx
               	xorq	0x120(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x128(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	movq	%rsi, %rbp
               	cmovneq	%rcx, %rbp
               	vpsrlvd	%ymm0, %ymm2, %ymm14
               	vmovups	%ymm14, 0x80(%rsp)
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
               	movzbq	0xd3(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xd2(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd1(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd0(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x110(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x111(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x112(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x113(%rsp)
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
               	movzbq	0xd7(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xd6(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd5(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd4(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x114(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x115(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x116(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x117(%rsp)
               	vmovaps	%ymm2, %ymm14
               	vmovups	%ymm14, 0x60(%rsp)
               	vmovaps	%ymm0, %ymm14
               	vmovups	%ymm14, 0x40(%rsp)
               	vmovaps	%ymm3, %ymm14
               	vmovups	%ymm14, 0x20(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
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
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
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
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x5, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x5, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x5, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x6, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x6, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x6, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x7, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x7, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x7, %edx
               	callq	<addr>
               	vmovups	0x80(%rsp), %ymm0
               	vmovq	%xmm0, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rcx
               	xorq	0x120(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x128(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	vmovups	0x60(%rsp), %ymm1
               	vmovups	0x40(%rsp), %ymm15
               	vpsravd	%ymm15, %ymm1, %ymm0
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
               	movzbq	0xd3(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xd2(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd1(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd0(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, 0x110(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x111(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x112(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x113(%rsp)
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
               	movzbq	0xd7(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xd6(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd5(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd4(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, 0x114(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x115(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x116(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x117(%rsp)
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
               	movzbq	0xdb(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xda(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd9(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, 0x118(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x119(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x11a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x11b(%rsp)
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
               	movzbq	0xdf(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xde(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xdd(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xdc(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, 0x11c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x11e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x11f(%rsp)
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
               	movzbq	0xe3(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe2(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe1(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe0(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, 0x120(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x121(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x122(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x123(%rsp)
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
               	movzbq	0xe7(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe6(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe5(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe4(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, 0x124(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x125(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x126(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x127(%rsp)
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
               	movzbq	0xeb(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xea(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe9(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xe8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, 0x128(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x129(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x12a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x12b(%rsp)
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
               	movzbq	0xef(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xee(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xed(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xec(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x1f, %ecx
               	cmpl	$0x20, %eax
               	cmovaeq	%rcx, %rax
               	sarxq	%rax, %rdx, %rax
               	movb	%al, 0x12c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x12d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x12e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x12f(%rsp)
               	vmovq	%xmm0, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	0x120(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x128(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	vmovups	0x20(%rsp), %ymm2
               	vpsllvq	%ymm2, %ymm1, %ymm0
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
               	movzbq	0xf7(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xf6(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf5(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf4(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf3(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf2(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf1(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf0(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x110(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x111(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x112(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x113(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x114(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x115(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x116(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x117(%rsp)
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
               	movzbq	0xff(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xfe(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xfd(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xfc(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xfb(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xfa(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf9(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf8(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x118(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x119(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x11a(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x11b(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x11c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x11d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x11e(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x11f(%rsp)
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
               	movzbq	0x107(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x106(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x105(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x104(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x103(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x102(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x101(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x100(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x120(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x121(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x122(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x123(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x124(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x125(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x126(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x127(%rsp)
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
               	movzbq	0x10f(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x10e(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10d(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10c(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10b(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10a(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x109(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x108(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x128(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x129(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x12a(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x12b(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x12c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x12d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x12e(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x12f(%rsp)
               	vmovq	%xmm0, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x120(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x128(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	vpsrlvq	%ymm2, %ymm1, %ymm0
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
               	movzbq	0xf7(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xf6(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf5(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf4(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf3(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf2(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf1(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf0(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x110(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x111(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x112(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x113(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x114(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x115(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x116(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x117(%rsp)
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
               	movzbq	0xff(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xfe(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xfd(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xfc(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xfb(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xfa(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf9(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xf8(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x118(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x119(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x11a(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x11b(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x11c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x11d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x11e(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x11f(%rsp)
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
               	movzbq	0x107(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x106(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x105(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x104(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x103(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x102(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x101(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x100(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x120(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x121(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x122(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x123(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x124(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x125(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x126(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x127(%rsp)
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
               	movzbq	0x10f(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x10e(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10d(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10c(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10b(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10a(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x109(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x108(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shrxq	%rax, %rcx, %rcx
               	cmpq	$0x40, %rax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x128(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x129(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x12a(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x18, %rcx
               	movb	%cl, 0x12b(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	movb	%cl, 0x12c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x28, %rcx
               	movb	%cl, 0x12d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x30, %rcx
               	movb	%cl, 0x12e(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x12f(%rsp)
               	vmovq	%xmm0, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rcx
               	xorq	0x120(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x128(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	vmovups	0xc0(%rsp), %xmm14
               	vmovups	0xb0(%rsp), %xmm15
               	vpsllvd	%xmm15, %xmm14, %xmm14
               	vmovups	%xmm14, 0x90(%rsp)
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
               	movzbq	0xd3(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xd2(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd1(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd0(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x110(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x111(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x112(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x113(%rsp)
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
               	movzbq	0xd7(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0xd6(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd5(%rsp), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd4(%rsp), %rdx
               	orq	%rdx, %rax
               	xorl	%edx, %edx
               	shlxq	%rax, %rcx, %rcx
               	cmpl	$0x20, %eax
               	movq	%rcx, %rax
               	cmovaeq	%rdx, %rax
               	movb	%al, 0x114(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x115(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x116(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x117(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movb	%al, 0x118(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x119(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x11a(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x11b(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movb	%al, 0x11c(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11d(%rsp)
               	movq	%rax, %rcx
               	shrq	$0x10, %rcx
               	movb	%cl, 0x11e(%rsp)
               	shrq	$0x18, %rax
               	movb	%al, 0x11f(%rsp)
               	vmovups	0x90(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	movq	%rbp, %r14
               	cmovneq	%rcx, %r14
               	vmovups	0xc0(%rsp), %xmm14
               	vmovups	0xb0(%rsp), %xmm15
               	vpsrlvd	%xmm15, %xmm14, %xmm14
               	vmovups	%xmm14, 0x90(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rbp
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rbp, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rbp
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rbp, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rbp
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rbp, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rbp
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rbp, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	vmovups	0x90(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	movq	%r14, %rbp
               	cmovneq	%rcx, %rbp
               	vmovups	0xc0(%rsp), %xmm14
               	vmovups	0xb0(%rsp), %xmm15
               	vpsravd	%xmm15, %xmm14, %xmm14
               	vmovups	%xmm14, 0xb0(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x4, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x3, %edx
               	callq	<addr>
               	vmovups	0xb0(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	vmovups	0xc0(%rsp), %xmm14
               	vmovups	0xa0(%rsp), %xmm15
               	vpsllvq	%xmm15, %xmm14, %xmm14
               	vmovups	%xmm14, 0xb0(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xf0(%rsp), %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xf0(%rsp), %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	vmovups	0xb0(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	vmovups	0xc0(%rsp), %xmm14
               	vmovups	0xa0(%rsp), %xmm15
               	vpsrlvq	%xmm15, %xmm14, %xmm14
               	vmovups	%xmm14, 0xc0(%rsp)
               	movq	%rbx, %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %r14
               	leaq	0xf0(%rsp), %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %rcx
               	leaq	0x110(%rsp), %rdi
               	movl	$0x8, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movq	%rax, %rbx
               	leaq	0xf0(%rsp), %rdi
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
               	leaq	0x110(%rsp), %rdi
               	movl	$0x8, %esi
               	movl	$0x1, %edx
               	callq	<addr>
               	vmovups	0xc0(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x110(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x118(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x4, %ecx
               	testq	%rax, %rax
               	cmoveq	%rbp, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x120, %rsp            # imm = 0x120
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
               	subq	$0x30, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	vmovups	(%rdi), %ymm0
               	vmovups	(%rsi), %ymm1
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x24(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x28(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x2c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x30(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x34(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x38(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x3c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vpshufd	$0x1b, %ymm0, %ymm2     # ymm2 = ymm0[3,2,1,0,7,6,5,4]
               	vmovq	%xmm2, %rax
               	xorq	%cs:0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bpl
               	movzbq	%bpl, %rbp
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	leaq	0x4(%rdx), %rcx
               	movl	$0x1b, %edx
               	subq	$0x4, %rax
               	shlq	%rax
               	sarxq	%rax, %rdx, %rax
               	andq	$0x3, %rax
               	leaq	(%rcx,%rax), %rdx
               	jmp	<addr>
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshufhw	$0x1b, %ymm0, %ymm2     # ymm2 = ymm0[0,1,2,3,7,6,5,4,8,9,10,11,15,14,13,12]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r14b
               	movzbq	%r14b, %r14
               	orq	%rbp, %r14
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	movl	$0x1b, %ecx
               	shlq	%rax
               	sarxq	%rax, %rcx, %rax
               	andq	$0x3, %rax
               	addq	%rax, %rdx
               	jmp	<addr>
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshuflw	$0x1b, %ymm0, %ymm2     # ymm2 = ymm0[3,2,1,0,4,5,6,7,11,10,9,8,12,13,14,15]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bpl
               	movzbq	%bpl, %rbp
               	orq	%r14, %rbp
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x24(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x28(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x2c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x30(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x34(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x38(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x3c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vpshufd	$0x0, %ymm0, %ymm2      # ymm2 = ymm0[0,0,0,0,4,4,4,4]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	leaq	0x4(%rdx), %rcx
               	xorl	%edx, %edx
               	subq	$0x4, %rax
               	shlq	%rax
               	sarxq	%rax, %rdx, %rax
               	andq	$0x3, %rax
               	leaq	(%rcx,%rax), %rdx
               	jmp	<addr>
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshufhw	$0x0, %ymm0, %ymm2      # ymm2 = ymm0[0,1,2,3,4,4,4,4,8,9,10,11,12,12,12,12]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r14b
               	movzbq	%r14b, %r14
               	orq	%rbp, %r14
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	shlq	%rax
               	sarxq	%rax, %rcx, %rax
               	andq	$0x3, %rax
               	addq	%rax, %rdx
               	jmp	<addr>
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshuflw	$0x0, %ymm0, %ymm2      # ymm2 = ymm0[0,0,0,0,4,5,6,7,8,8,8,8,12,13,14,15]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bpl
               	movzbq	%bpl, %rbp
               	orq	%r14, %rbp
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x24(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x28(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x2c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x30(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x34(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x38(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x3c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vpshufd	$0xe4, %ymm0, %ymm2     # ymm2 = ymm0[0,1,2,3,4,5,6,7]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	jmp	<addr>
               	leaq	0x4(%rdx), %rcx
               	movl	$0xe4, %edx
               	subq	$0x4, %rax
               	shlq	%rax
               	sarxq	%rax, %rdx, %rax
               	andq	$0x3, %rax
               	leaq	(%rcx,%rax), %rdx
               	jmp	<addr>
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshufhw	$0xe4, %ymm0, %ymm2     # ymm2 = ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm2, %rax
               	xorq	%cs:0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r14b
               	movzbq	%r14b, %r14
               	orq	%rbp, %r14
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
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
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshuflw	$0xe4, %ymm0, %ymm2     # ymm2 = ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bpl
               	movzbq	%bpl, %rbp
               	orq	%r14, %rbp
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x24(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x28(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x2c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x30(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x34(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x38(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x3c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vpshufd	$0x93, %ymm0, %ymm2     # ymm2 = ymm0[3,0,1,2,7,4,5,6]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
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
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshufhw	$0x93, %ymm0, %ymm2     # ymm2 = ymm0[0,1,2,3,7,4,5,6,8,9,10,11,15,12,13,14]
               	vmovq	%xmm2, %rax
               	xorq	%cs:0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r14b
               	movzbq	%r14b, %r14
               	orq	%rbp, %r14
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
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
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshuflw	$0x93, %ymm0, %ymm2     # ymm2 = ymm0[3,0,1,2,4,5,6,7,11,8,9,10,12,13,14,15]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bpl
               	movzbq	%bpl, %rbp
               	orq	%r14, %rbp
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x20(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x24(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x28(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x2c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x30(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x1c(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x34(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x38(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x14(%rdi,%rax), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	shrxq	%r8, %rcx, %r8
               	movb	%r8b, 0x3c(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	vpshufd	$0x4e, %ymm0, %ymm2     # ymm2 = ymm0[2,3,0,1,6,7,4,5]
               	vmovq	%xmm2, %rax
               	xorq	%cs:0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbp
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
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
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshufhw	$0x4e, %ymm0, %ymm2     # ymm2 = ymm0[0,1,2,3,6,7,4,5,8,9,10,11,14,15,12,13]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r14b
               	movzbq	%r14b, %r14
               	orq	%rbp, %r14
               	xorl	%r11d, %r11d
               	movq	%r11, %rdx
               	andq	$0x8, %rdx
               	movq	%r11, %rax
               	andq	$0x7, %rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%r11, %rdx
               	xorl	%ecx, %ecx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r9
               	movzbq	(%rdi,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%r11, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	shrxq	%r10, %rcx, %rbx
               	movb	%bl, 0x20(%rsp,%r9)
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
               	incq	%r11
               	cmpl	$0x10, %r11d
               	jl	<addr>
               	vpshuflw	$0x4e, %ymm0, %ymm2     # ymm2 = ymm0[2,3,0,1,4,5,6,7,10,11,8,9,12,13,14,15]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r10b
               	movzbq	%r10b, %r10
               	orq	%r14, %r10
               	movzbq	(%rsi), %rax
               	movb	%al, 0x20(%rsp)
               	movzbq	0x1(%rsi), %rax
               	movb	%al, 0x21(%rsp)
               	movzbq	0x2(%rsi), %rax
               	movb	%al, 0x22(%rsp)
               	movzbq	0x3(%rsi), %rax
               	movb	%al, 0x23(%rsp)
               	movzbq	0x4(%rsi), %rax
               	movb	%al, 0x24(%rsp)
               	movzbq	0x5(%rsi), %rax
               	movb	%al, 0x25(%rsp)
               	movzbq	0x6(%rsi), %rax
               	movb	%al, 0x26(%rsp)
               	movzbq	0x7(%rsi), %rax
               	movb	%al, 0x27(%rsp)
               	movzbq	0x8(%rsi), %rax
               	movb	%al, 0x28(%rsp)
               	movzbq	0x9(%rsi), %rax
               	movb	%al, 0x29(%rsp)
               	movzbq	0xa(%rsi), %rax
               	movb	%al, 0x2a(%rsp)
               	movzbq	0xb(%rsi), %rax
               	movb	%al, 0x2b(%rsp)
               	movzbq	0xc(%rsi), %rax
               	movb	%al, 0x2c(%rsp)
               	movzbq	0xd(%rsi), %rax
               	movb	%al, 0x2d(%rsp)
               	movzbq	0xe(%rsi), %rax
               	movb	%al, 0x2e(%rsp)
               	movzbq	0xf(%rsi), %rax
               	movb	%al, 0x2f(%rsp)
               	movzbq	0x10(%rsi), %rax
               	movb	%al, 0x30(%rsp)
               	movzbq	0x11(%rsi), %rax
               	movb	%al, 0x31(%rsp)
               	movzbq	0x12(%rsi), %rax
               	movb	%al, 0x32(%rsp)
               	movzbq	0x13(%rsi), %rax
               	movb	%al, 0x33(%rsp)
               	movzbq	0x14(%rsi), %rax
               	movb	%al, 0x34(%rsp)
               	movzbq	0x15(%rsi), %rax
               	movb	%al, 0x35(%rsp)
               	movzbq	0x16(%rsi), %rax
               	movb	%al, 0x36(%rsp)
               	movzbq	0x17(%rsi), %rax
               	movb	%al, 0x37(%rsp)
               	movzbq	0x18(%rsi), %rax
               	movb	%al, 0x38(%rsp)
               	movzbq	0x19(%rsi), %rax
               	movb	%al, 0x39(%rsp)
               	movzbq	0x1a(%rsi), %rax
               	movb	%al, 0x3a(%rsp)
               	movzbq	0x1b(%rsi), %rax
               	movb	%al, 0x3b(%rsp)
               	movzbq	0x1c(%rsi), %rax
               	movb	%al, 0x3c(%rsp)
               	movzbq	0x1d(%rsi), %rax
               	movb	%al, 0x3d(%rsp)
               	movzbq	0x1e(%rsi), %rax
               	movb	%al, 0x3e(%rsp)
               	movzbq	0x1f(%rsi), %rax
               	movb	%al, 0x3f(%rsp)
               	vpalignr	$0x0, %ymm1, %ymm0, %ymm2 # ymm2 = ymm1[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r10
               	xorl	%edx, %edx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%al, %cs:0x20(%rsp,%r9)
               	movq	%rcx, %rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x1(%rax), %rcx
               	leaq	(%rdx,%rax), %r9
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	leaq	(%rdx,%rcx), %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	leaq	(%rdx,%rcx), %rax
               	movzbq	-0x10(%rdi,%rax), %rax
               	jmp	<addr>
               	addq	$0x10, %rdx
               	cmpl	$0x20, %edx
               	jl	<addr>
               	vpalignr	$0x1, %ymm1, %ymm0, %ymm2 # ymm2 = ymm1[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],ymm0[0],ymm1[17,18,19,20,21,22,23,24,25,26,27,28,29,30,31],ymm0[16]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	orq	%r10, %r11
               	xorl	%edx, %edx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x20(%rsp,%r9)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x7(%rax), %rcx
               	leaq	(%rdx,%rax), %r9
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	addq	%rdx, %rcx
               	movzbq	(%rsi,%rcx), %rcx
               	jmp	<addr>
               	addq	%rdx, %rcx
               	movzbq	-0x10(%rdi,%rcx), %rcx
               	jmp	<addr>
               	addq	$0x10, %rdx
               	cmpl	$0x20, %edx
               	jl	<addr>
               	vpalignr	$0x7, %ymm1, %ymm0, %ymm2 # ymm2 = ymm1[7,8,9,10,11,12,13,14,15],ymm0[0,1,2,3,4,5,6],ymm1[23,24,25,26,27,28,29,30,31],ymm0[16,17,18,19,20,21,22]
               	vmovq	%xmm2, %rax
               	xorq	%cs:0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bl
               	movzbq	%bl, %rbx
               	orq	%r11, %rbx
               	xorl	%edx, %edx
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x20(%rsp,%r9)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0xf(%rax), %rcx
               	leaq	(%rdx,%rax), %r9
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	addq	%rdx, %rcx
               	movzbq	(%rsi,%rcx), %rcx
               	jmp	<addr>
               	addq	%rdx, %rcx
               	movzbq	-0x10(%rdi,%rcx), %rcx
               	jmp	<addr>
               	addq	$0x10, %rdx
               	cmpl	$0x20, %edx
               	jl	<addr>
               	vpalignr	$0xf, %ymm1, %ymm0, %ymm2 # ymm2 = ymm1[15],ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14],ymm1[31],ymm0[16,17,18,19,20,21,22,23,24,25,26,27,28,29,30]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	orq	%rbx, %r11
               	movzbq	(%rdi), %rax
               	movb	%al, 0x20(%rsp)
               	movzbq	0x1(%rdi), %rax
               	movb	%al, 0x21(%rsp)
               	movzbq	0x2(%rdi), %rax
               	movb	%al, 0x22(%rsp)
               	movzbq	0x3(%rdi), %rax
               	movb	%al, 0x23(%rsp)
               	movzbq	0x4(%rdi), %rax
               	movb	%al, 0x24(%rsp)
               	movzbq	0x5(%rdi), %rax
               	movb	%al, 0x25(%rsp)
               	movzbq	0x6(%rdi), %rax
               	movb	%al, 0x26(%rsp)
               	movzbq	0x7(%rdi), %rax
               	movb	%al, 0x27(%rsp)
               	movzbq	0x8(%rdi), %rax
               	movb	%al, 0x28(%rsp)
               	movzbq	0x9(%rdi), %rax
               	movb	%al, 0x29(%rsp)
               	movzbq	0xa(%rdi), %rax
               	movb	%al, 0x2a(%rsp)
               	movzbq	0xb(%rdi), %rax
               	movb	%al, 0x2b(%rsp)
               	movzbq	0xc(%rdi), %rax
               	movb	%al, 0x2c(%rsp)
               	movzbq	0xd(%rdi), %rax
               	movb	%al, 0x2d(%rsp)
               	movzbq	0xe(%rdi), %rax
               	movb	%al, 0x2e(%rsp)
               	movzbq	0xf(%rdi), %rax
               	movb	%al, 0x2f(%rsp)
               	movzbq	0x10(%rdi), %rax
               	movb	%al, 0x30(%rsp)
               	movzbq	0x11(%rdi), %rax
               	movb	%al, 0x31(%rsp)
               	movzbq	0x12(%rdi), %rax
               	movb	%al, 0x32(%rsp)
               	movzbq	0x13(%rdi), %rax
               	movb	%al, 0x33(%rsp)
               	movzbq	0x14(%rdi), %rax
               	movb	%al, 0x34(%rsp)
               	movzbq	0x15(%rdi), %rax
               	movb	%al, 0x35(%rsp)
               	movzbq	0x16(%rdi), %rax
               	movb	%al, 0x36(%rsp)
               	movzbq	0x17(%rdi), %rax
               	movb	%al, 0x37(%rsp)
               	movzbq	0x18(%rdi), %rax
               	movb	%al, 0x38(%rsp)
               	movzbq	0x19(%rdi), %rax
               	movb	%al, 0x39(%rsp)
               	movzbq	0x1a(%rdi), %rax
               	movb	%al, 0x3a(%rsp)
               	movzbq	0x1b(%rdi), %rax
               	movb	%al, 0x3b(%rsp)
               	movzbq	0x1c(%rdi), %rax
               	movb	%al, 0x3c(%rsp)
               	movzbq	0x1d(%rdi), %rax
               	movb	%al, 0x3d(%rsp)
               	movzbq	0x1e(%rdi), %rax
               	movb	%al, 0x3e(%rsp)
               	movzbq	0x1f(%rdi), %rax
               	movb	%al, 0x3f(%rsp)
               	vpalignr	$0x10, %ymm1, %ymm0, %ymm2 # ymm2 = ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r11
               	xorl	%esi, %esi
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x20(%rsp,%r9)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x11(%rax), %rdx
               	leaq	(%rsi,%rax), %r9
               	cmpl	$0x20, %edx
               	jge	<addr>
               	addq	%rsi, %rdx
               	movzbq	-0x10(%rdi,%rdx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %rsi
               	cmpl	$0x20, %esi
               	jl	<addr>
               	vpalignr	$0x11, %ymm1, %ymm0, %ymm2 # ymm2 = ymm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,0]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bl
               	movzbq	%bl, %rbx
               	orq	%r11, %rbx
               	xorl	%esi, %esi
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, 0x20(%rsp,%r9)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x1f(%rax), %rdx
               	leaq	(%rsi,%rax), %r9
               	cmpl	$0x20, %edx
               	jge	<addr>
               	addq	%rsi, %rdx
               	movzbq	-0x10(%rdi,%rdx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %rsi
               	cmpl	$0x20, %esi
               	jl	<addr>
               	vpalignr	$0x1f, %ymm1, %ymm0, %ymm2 # ymm2 = ymm0[15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14]
               	vmovq	%xmm2, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm2, %xmm2
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r10b
               	movzbq	%r10b, %r10
               	orq	%rbx, %r10
               	movl	$0x0, 0x20(%rsp)
               	movl	$0x0, 0x24(%rsp)
               	movl	$0x0, 0x28(%rsp)
               	movl	$0x0, 0x2c(%rsp)
               	movl	$0x0, 0x30(%rsp)
               	movl	$0x0, 0x34(%rsp)
               	movl	$0x0, 0x38(%rsp)
               	movl	$0x0, 0x3c(%rsp)
               	vpalignr	$0x20, %ymm1, %ymm0, %ymm1 # ymm1 = ymm0[16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm1, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r10
               	movzbq	(%rdi), %rax
               	movb	%al, 0x20(%rsp)
               	movzbq	0x1(%rdi), %rax
               	movb	%al, 0x21(%rsp)
               	movzbq	0x2(%rdi), %rax
               	movb	%al, 0x22(%rsp)
               	movzbq	0x3(%rdi), %rax
               	movb	%al, 0x23(%rsp)
               	movzbq	0x4(%rdi), %rax
               	movb	%al, 0x24(%rsp)
               	movzbq	0x5(%rdi), %rax
               	movb	%al, 0x25(%rsp)
               	movzbq	0x6(%rdi), %rax
               	movb	%al, 0x26(%rsp)
               	movzbq	0x7(%rdi), %rax
               	movb	%al, 0x27(%rsp)
               	movzbq	0x8(%rdi), %rax
               	movb	%al, 0x28(%rsp)
               	movzbq	0x9(%rdi), %rax
               	movb	%al, 0x29(%rsp)
               	movzbq	0xa(%rdi), %rax
               	movb	%al, 0x2a(%rsp)
               	movzbq	0xb(%rdi), %rax
               	movb	%al, 0x2b(%rsp)
               	movzbq	0xc(%rdi), %rax
               	movb	%al, 0x2c(%rsp)
               	movzbq	0xd(%rdi), %rax
               	movb	%al, 0x2d(%rsp)
               	movzbq	0xe(%rdi), %rax
               	movb	%al, 0x2e(%rsp)
               	movzbq	0xf(%rdi), %rax
               	movb	%al, 0x2f(%rsp)
               	movzbq	0x10(%rdi), %rax
               	movb	%al, 0x30(%rsp)
               	movzbq	0x11(%rdi), %rax
               	movb	%al, 0x31(%rsp)
               	movzbq	0x12(%rdi), %rax
               	movb	%al, 0x32(%rsp)
               	movzbq	0x13(%rdi), %rax
               	movb	%al, 0x33(%rsp)
               	movzbq	0x14(%rdi), %rax
               	movb	%al, 0x34(%rsp)
               	movzbq	0x15(%rdi), %rax
               	movb	%al, 0x35(%rsp)
               	movzbq	0x16(%rdi), %rax
               	movb	%al, 0x36(%rsp)
               	movzbq	0x17(%rdi), %rax
               	movb	%al, 0x37(%rsp)
               	movzbq	0x18(%rdi), %rax
               	movb	%al, 0x38(%rsp)
               	movzbq	0x19(%rdi), %rax
               	movb	%al, 0x39(%rsp)
               	movzbq	0x1a(%rdi), %rax
               	movb	%al, 0x3a(%rsp)
               	movzbq	0x1b(%rdi), %rax
               	movb	%al, 0x3b(%rsp)
               	movzbq	0x1c(%rdi), %rax
               	movb	%al, 0x3c(%rsp)
               	movzbq	0x1d(%rdi), %rax
               	movb	%al, 0x3d(%rsp)
               	movzbq	0x1e(%rdi), %rax
               	movb	%al, 0x3e(%rsp)
               	movzbq	0x1f(%rdi), %rax
               	movb	%al, 0x3f(%rsp)
               	vpslldq	$0x0, %ymm0, %ymm1      # ymm1 = ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]
               	vmovq	%xmm1, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r10
               	movzbq	(%rdi), %rax
               	movb	%al, 0x20(%rsp)
               	movzbq	0x1(%rdi), %rax
               	movb	%al, 0x21(%rsp)
               	movzbq	0x2(%rdi), %rax
               	movb	%al, 0x22(%rsp)
               	movzbq	0x3(%rdi), %rax
               	movb	%al, 0x23(%rsp)
               	movzbq	0x4(%rdi), %rax
               	movb	%al, 0x24(%rsp)
               	movzbq	0x5(%rdi), %rax
               	movb	%al, 0x25(%rsp)
               	movzbq	0x6(%rdi), %rax
               	movb	%al, 0x26(%rsp)
               	movzbq	0x7(%rdi), %rax
               	movb	%al, 0x27(%rsp)
               	movzbq	0x8(%rdi), %rax
               	movb	%al, 0x28(%rsp)
               	movzbq	0x9(%rdi), %rax
               	movb	%al, 0x29(%rsp)
               	movzbq	0xa(%rdi), %rax
               	movb	%al, 0x2a(%rsp)
               	movzbq	0xb(%rdi), %rax
               	movb	%al, 0x2b(%rsp)
               	movzbq	0xc(%rdi), %rax
               	movb	%al, 0x2c(%rsp)
               	movzbq	0xd(%rdi), %rax
               	movb	%al, 0x2d(%rsp)
               	movzbq	0xe(%rdi), %rax
               	movb	%al, 0x2e(%rsp)
               	movzbq	0xf(%rdi), %rax
               	movb	%al, 0x2f(%rsp)
               	movzbq	0x10(%rdi), %rax
               	movb	%al, 0x30(%rsp)
               	movzbq	0x11(%rdi), %rax
               	movb	%al, 0x31(%rsp)
               	movzbq	0x12(%rdi), %rax
               	movb	%al, 0x32(%rsp)
               	movzbq	0x13(%rdi), %rax
               	movb	%al, 0x33(%rsp)
               	movzbq	0x14(%rdi), %rax
               	movb	%al, 0x34(%rsp)
               	movzbq	0x15(%rdi), %rax
               	movb	%al, 0x35(%rsp)
               	movzbq	0x16(%rdi), %rax
               	movb	%al, 0x36(%rsp)
               	movzbq	0x17(%rdi), %rax
               	movb	%al, 0x37(%rsp)
               	movzbq	0x18(%rdi), %rax
               	movb	%al, 0x38(%rsp)
               	movzbq	0x19(%rdi), %rax
               	movb	%al, 0x39(%rsp)
               	movzbq	0x1a(%rdi), %rax
               	movb	%al, 0x3a(%rsp)
               	movzbq	0x1b(%rdi), %rax
               	movb	%al, 0x3b(%rsp)
               	movzbq	0x1c(%rdi), %rax
               	movb	%al, 0x3c(%rsp)
               	movzbq	0x1d(%rdi), %rax
               	movb	%al, 0x3d(%rsp)
               	movzbq	0x1e(%rdi), %rax
               	movb	%al, 0x3e(%rsp)
               	movzbq	0x1f(%rdi), %rax
               	movb	%al, 0x3f(%rsp)
               	vpsrldq	$0x0, %ymm0, %ymm1      # ymm1 = ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]
               	vmovq	%xmm1, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r10
               	xorl	%r8d, %r8d
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, %cs:0x20(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	(%r8,%rax), %rsi
               	cmpl	$0x3, %eax
               	jl	<addr>
               	movzbq	-0x3(%rdi,%rsi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %r8
               	cmpl	$0x20, %r8d
               	jl	<addr>
               	vpslldq	$0x3, %ymm0, %ymm1      # ymm1 = zero,zero,zero,ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12],zero,zero,zero,ymm0[16,17,18,19,20,21,22,23,24,25,26,27,28]
               	vmovq	%xmm1, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	orq	%r10, %r11
               	xorl	%r8d, %r8d
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, %cs:0x20(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	(%r8,%rax), %rsi
               	leal	0x3(%rax), %edx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0x3(%rdi,%rsi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %r8
               	cmpl	$0x20, %r8d
               	jl	<addr>
               	vpsrldq	$0x3, %ymm0, %ymm1      # ymm1 = ymm0[3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,ymm0[19,20,21,22,23,24,25,26,27,28,29,30,31],zero,zero,zero
               	vmovq	%xmm1, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r10b
               	movzbq	%r10b, %r10
               	orq	%r11, %r10
               	xorl	%r8d, %r8d
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, %cs:0x20(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	(%r8,%rax), %rsi
               	cmpl	$0xf, %eax
               	jl	<addr>
               	movzbq	-0xf(%rdi,%rsi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %r8
               	cmpl	$0x20, %r8d
               	jl	<addr>
               	vpslldq	$0xf, %ymm0, %ymm1      # ymm1 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,ymm0[0],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,ymm0[16]
               	vmovq	%xmm1, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	orq	%r10, %r11
               	xorl	%r8d, %r8d
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, %cs:0x20(%rsp,%rsi)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	(%r8,%rax), %rsi
               	leal	0xf(%rax), %edx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0xf(%rdi,%rsi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	addq	$0x10, %r8
               	cmpl	$0x20, %r8d
               	jl	<addr>
               	vpsrldq	$0xf, %ymm0, %ymm1      # ymm1 = ymm0[15],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,ymm0[31],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm1, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%dil
               	movzbq	%dil, %rdi
               	orq	%r11, %rdi
               	xorl	%ecx, %ecx
               	movl	$0x0, 0x20(%rsp)
               	movl	$0x0, 0x24(%rsp)
               	movl	$0x0, 0x28(%rsp)
               	movl	$0x0, 0x2c(%rsp)
               	movl	$0x0, 0x30(%rsp)
               	movl	$0x0, 0x34(%rsp)
               	movl	$0x0, 0x38(%rsp)
               	movl	$0x0, 0x3c(%rsp)
               	vpslldq	$0x10, %ymm0, %ymm1     # ymm1 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm1, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rsi
               	xorq	0x28(%rsp), %rsi
               	orq	%rsi, %rax
               	vextracti128	$0x1, %ymm1, %xmm2
               	vmovq	%xmm2, %rsi
               	xorq	0x30(%rsp), %rsi
               	orq	%rsi, %rax
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm1, %rsi
               	xorq	0x38(%rsp), %rsi
               	orq	%rsi, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rdi
               	movq	%rcx, %rax
               	movb	%cl, 0x20(%rsp,%rax)
               	movb	%cl, 0x21(%rsp,%rax)
               	movb	%cl, 0x22(%rsp,%rax)
               	movb	%cl, 0x23(%rsp,%rax)
               	movb	%cl, 0x24(%rsp,%rax)
               	movb	%cl, 0x25(%rsp,%rax)
               	movb	%cl, 0x26(%rsp,%rax)
               	movb	%cl, 0x27(%rsp,%rax)
               	movb	%cl, 0x28(%rsp,%rax)
               	movb	%cl, 0x29(%rsp,%rax)
               	movb	%cl, 0x2a(%rsp,%rax)
               	movb	%cl, 0x2b(%rsp,%rax)
               	movb	%cl, 0x2c(%rsp,%rax)
               	movb	%cl, 0x2d(%rsp,%rax)
               	movb	%cl, 0x2e(%rsp,%rax)
               	movb	%cl, 0x2f(%rsp,%rax)
               	addq	$0x10, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vpsrldq	$0x10, %ymm0, %ymm0     # ymm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm0, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rdi
               	movl	$0x8, %eax
               	xorl	%ecx, %ecx
               	testq	%rdi, %rdi
               	cmoveq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq

<check_blends>:
               	subq	$0x30, %rsp
               	pushq	%rbx
               	vmovups	(%rdi), %ymm0
               	vmovups	(%rsi), %ymm1
               	vmovups	(%rdi), %xmm2
               	vmovups	(%rsi), %xmm3
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	movq	%rax, %r8
               	andq	$0x7, %r8
               	sarxq	%r8, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vpblendw	$0x0, %ymm1, %ymm0, %ymm4 # ymm4 = ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm4, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm5
               	vmovq	%xmm5, %rcx
               	xorq	0x20(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm4
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bl
               	movzbq	%bl, %rbx
               	xorl	%r8d, %r8d
               	xorl	%eax, %eax
               	sarxq	%r8, %rax, %rax
               	testb	$0x1, %al
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%r8, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r10,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r10,%rcx), %r10
               	orq	%r10, %rax
               	movb	%al, 0x10(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x8, %r10
               	movb	%r10b, 0x11(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x10, %r10
               	movb	%r10b, 0x12(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x13(%rsp,%rcx)
               	incq	%r8
               	cmpl	$0x8, %r8d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm4
               	vmovdqa	%xmm1, %xmm5
               	vblendps	$0x0, %xmm5, %xmm4, %xmm4 # xmm4 = xmm4[0,1,2,3]
               	vextracti128	$0x1, %ymm0, %xmm5
               	vextracti128	$0x1, %ymm1, %xmm6
               	vblendps	$0x0, %xmm6, %xmm5, %xmm5 # xmm5 = xmm5[0,1,2,3]
               	vmovq	%xmm4, %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	vmovq	%xmm5, %r8
               	vpextrq	$0x1, %xmm5, %r9
               	xorq	0x10(%rsp), %rax
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x20(%rsp), %r8
               	orq	%r8, %rax
               	xorq	0x28(%rsp), %r9
               	orq	%r9, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	orq	%rbx, %r11
               	vblendps	$0x0, %xmm3, %xmm2, %xmm4 # xmm4 = xmm2[0,1,2,3]
               	vmovq	%xmm4, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r11
               	xorl	%eax, %eax
               	movl	$0xff, %ecx
               	movq	%rax, %r8
               	andq	$0x7, %r8
               	sarxq	%r8, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vpblendw	$0xff, %ymm1, %ymm0, %ymm4 # ymm4 = ymm1[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm4, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm5
               	vmovq	%xmm5, %rcx
               	xorq	0x20(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm4
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bl
               	movzbq	%bl, %rbx
               	orq	%r11, %rbx
               	xorl	%r8d, %r8d
               	movl	$0xff, %eax
               	sarxq	%r8, %rax, %rax
               	testb	$0x1, %al
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%r8, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r10,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r10,%rcx), %r10
               	orq	%r10, %rax
               	movb	%al, 0x10(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x8, %r10
               	movb	%r10b, 0x11(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x10, %r10
               	movb	%r10b, 0x12(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x13(%rsp,%rcx)
               	incq	%r8
               	cmpl	$0x8, %r8d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm4
               	vmovdqa	%xmm1, %xmm5
               	vblendps	$0xf, %xmm5, %xmm4, %xmm4 # xmm4 = xmm5[0,1,2,3]
               	vextracti128	$0x1, %ymm0, %xmm5
               	vextracti128	$0x1, %ymm1, %xmm6
               	vblendps	$0xf, %xmm6, %xmm5, %xmm5 # xmm5 = xmm6[0,1,2,3]
               	vmovq	%xmm4, %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	vmovq	%xmm5, %r8
               	vpextrq	$0x1, %xmm5, %r9
               	xorq	0x10(%rsp), %rax
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x20(%rsp), %r8
               	orq	%r8, %rax
               	xorq	0x28(%rsp), %r9
               	orq	%r9, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	orq	%rbx, %r11
               	vblendps	$0xf, %xmm3, %xmm2, %xmm4 # xmm4 = xmm3[0,1,2,3]
               	vmovq	%xmm4, %rax
               	xorq	%cs:0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r11
               	xorl	%eax, %eax
               	movl	$0xa5, %ecx
               	movq	%rax, %r8
               	andq	$0x7, %r8
               	sarxq	%r8, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vpblendw	$0xa5, %ymm1, %ymm0, %ymm4 # ymm4 = ymm1[0],ymm0[1],ymm1[2],ymm0[3,4],ymm1[5],ymm0[6],ymm1[7,8],ymm0[9],ymm1[10],ymm0[11,12],ymm1[13],ymm0[14],ymm1[15]
               	vmovq	%xmm4, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm5
               	vmovq	%xmm5, %rcx
               	xorq	0x20(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm4
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bl
               	movzbq	%bl, %rbx
               	orq	%r11, %rbx
               	xorl	%r8d, %r8d
               	movl	$0xa5, %eax
               	sarxq	%r8, %rax, %rax
               	testb	$0x1, %al
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%r8, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r10,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r10,%rcx), %r10
               	orq	%r10, %rax
               	movb	%al, 0x10(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x8, %r10
               	movb	%r10b, 0x11(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x10, %r10
               	movb	%r10b, 0x12(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x13(%rsp,%rcx)
               	incq	%r8
               	cmpl	$0x8, %r8d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm4
               	vmovdqa	%xmm1, %xmm5
               	vblendps	$0x5, %xmm5, %xmm4, %xmm4 # xmm4 = xmm5[0],xmm4[1],xmm5[2],xmm4[3]
               	vextracti128	$0x1, %ymm0, %xmm5
               	vextracti128	$0x1, %ymm1, %xmm6
               	vblendps	$0xa, %xmm6, %xmm5, %xmm5 # xmm5 = xmm5[0],xmm6[1],xmm5[2],xmm6[3]
               	vmovq	%xmm4, %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	vmovq	%xmm5, %r8
               	vpextrq	$0x1, %xmm5, %r9
               	xorq	0x10(%rsp), %rax
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x20(%rsp), %r8
               	orq	%r8, %rax
               	xorq	0x28(%rsp), %r9
               	orq	%r9, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	orq	%rbx, %r11
               	vblendps	$0x5, %xmm3, %xmm2, %xmm4 # xmm4 = xmm3[0],xmm2[1],xmm3[2],xmm2[3]
               	vmovq	%xmm4, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r11
               	xorl	%eax, %eax
               	movl	$0x5a, %ecx
               	movq	%rax, %r8
               	andq	$0x7, %r8
               	sarxq	%r8, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vpblendw	$0x5a, %ymm1, %ymm0, %ymm4 # ymm4 = ymm0[0],ymm1[1],ymm0[2],ymm1[3,4],ymm0[5],ymm1[6],ymm0[7,8],ymm1[9],ymm0[10],ymm1[11,12],ymm0[13],ymm1[14],ymm0[15]
               	vmovq	%xmm4, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm5
               	vmovq	%xmm5, %rcx
               	xorq	0x20(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm4
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bl
               	movzbq	%bl, %rbx
               	orq	%r11, %rbx
               	xorl	%r8d, %r8d
               	movl	$0x5a, %eax
               	sarxq	%r8, %rax, %rax
               	testb	$0x1, %al
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%r8, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r10,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r10,%rcx), %r10
               	orq	%r10, %rax
               	movb	%al, 0x10(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x8, %r10
               	movb	%r10b, 0x11(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x10, %r10
               	movb	%r10b, 0x12(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x13(%rsp,%rcx)
               	incq	%r8
               	cmpl	$0x8, %r8d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm4
               	vmovdqa	%xmm1, %xmm5
               	vblendps	$0xa, %xmm5, %xmm4, %xmm4 # xmm4 = xmm4[0],xmm5[1],xmm4[2],xmm5[3]
               	vextracti128	$0x1, %ymm0, %xmm5
               	vextracti128	$0x1, %ymm1, %xmm6
               	vblendps	$0x5, %xmm6, %xmm5, %xmm5 # xmm5 = xmm6[0],xmm5[1],xmm6[2],xmm5[3]
               	vmovq	%xmm4, %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	vmovq	%xmm5, %r8
               	vpextrq	$0x1, %xmm5, %r9
               	xorq	0x10(%rsp), %rax
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x20(%rsp), %r8
               	orq	%r8, %rax
               	xorq	0x28(%rsp), %r9
               	orq	%r9, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	orq	%rbx, %r11
               	vblendps	$0xa, %xmm3, %xmm2, %xmm4 # xmm4 = xmm2[0],xmm3[1],xmm2[2],xmm3[3]
               	vmovq	%xmm4, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r11
               	xorl	%eax, %eax
               	movl	$0x81, %ecx
               	movq	%rax, %r8
               	andq	$0x7, %r8
               	sarxq	%r8, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vpblendw	$0x81, %ymm1, %ymm0, %ymm4 # ymm4 = ymm1[0],ymm0[1,2,3,4,5,6],ymm1[7,8],ymm0[9,10,11,12,13,14],ymm1[15]
               	vmovq	%xmm4, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm5
               	vmovq	%xmm5, %rcx
               	xorq	0x20(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm4
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bl
               	movzbq	%bl, %rbx
               	orq	%r11, %rbx
               	xorl	%r8d, %r8d
               	movl	$0x81, %eax
               	sarxq	%r8, %rax, %rax
               	testb	$0x1, %al
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%r8, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r10,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r10,%rcx), %r10
               	orq	%r10, %rax
               	movb	%al, 0x10(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x8, %r10
               	movb	%r10b, 0x11(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x10, %r10
               	movb	%r10b, 0x12(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x13(%rsp,%rcx)
               	incq	%r8
               	cmpl	$0x8, %r8d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm4
               	vmovdqa	%xmm1, %xmm5
               	vblendps	$0x1, %xmm5, %xmm4, %xmm4 # xmm4 = xmm5[0],xmm4[1,2,3]
               	vextracti128	$0x1, %ymm0, %xmm5
               	vextracti128	$0x1, %ymm1, %xmm6
               	vblendps	$0x8, %xmm6, %xmm5, %xmm5 # xmm5 = xmm5[0,1,2],xmm6[3]
               	vmovq	%xmm4, %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	vmovq	%xmm5, %r8
               	vpextrq	$0x1, %xmm5, %r9
               	xorq	0x10(%rsp), %rax
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x20(%rsp), %r8
               	orq	%r8, %rax
               	xorq	0x28(%rsp), %r9
               	orq	%r9, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	orq	%rbx, %r11
               	vblendps	$0x1, %xmm3, %xmm2, %xmm4 # xmm4 = xmm3[0],xmm2[1,2,3]
               	vmovq	%xmm4, %rax
               	xorq	%cs:0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r11
               	xorl	%eax, %eax
               	movl	$0xf, %ecx
               	movq	%rax, %r8
               	andq	$0x7, %r8
               	sarxq	%r8, %rcx, %rcx
               	testb	$0x1, %cl
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%rax, %r8
               	shlq	%r8
               	movzbq	0x1(%r10,%r8), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%r10,%r8), %r10
               	orq	%r10, %rcx
               	movb	%cl, 0x10(%rsp,%r8)
               	shrq	$0x8, %rcx
               	movb	%cl, 0x11(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	vpblendw	$0xf, %ymm1, %ymm0, %ymm4 # ymm4 = ymm1[0,1,2,3],ymm0[4,5,6,7],ymm1[8,9,10,11],ymm0[12,13,14,15]
               	vmovq	%xmm4, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm5
               	vmovq	%xmm5, %rcx
               	xorq	0x20(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm4, %xmm4
               	vpextrq	$0x1, %xmm4, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%bl
               	movzbq	%bl, %rbx
               	orq	%r11, %rbx
               	xorl	%r8d, %r8d
               	movl	$0xf, %eax
               	sarxq	%r8, %rax, %rax
               	testb	$0x1, %al
               	movq	%rdi, %r10
               	cmovneq	%rsi, %r10
               	movq	%r8, %rcx
               	shlq	$0x2, %rcx
               	movzbq	0x3(%r10,%rcx), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%r10,%rcx), %r11
               	orq	%r11, %rax
               	shlq	$0x8, %rax
               	movzbq	(%r10,%rcx), %r10
               	orq	%r10, %rax
               	movb	%al, 0x10(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x8, %r10
               	movb	%r10b, 0x11(%rsp,%rcx)
               	movq	%rax, %r10
               	shrq	$0x10, %r10
               	movb	%r10b, 0x12(%rsp,%rcx)
               	shrq	$0x18, %rax
               	movb	%al, 0x13(%rsp,%rcx)
               	incq	%r8
               	cmpl	$0x8, %r8d
               	jl	<addr>
               	vmovdqa	%xmm0, %xmm4
               	vmovdqa	%xmm1, %xmm5
               	vblendps	$0xf, %xmm5, %xmm4, %xmm4 # xmm4 = xmm5[0,1,2,3]
               	vextracti128	$0x1, %ymm0, %xmm5
               	vextracti128	$0x1, %ymm1, %xmm6
               	vblendps	$0x0, %xmm6, %xmm5, %xmm5 # xmm5 = xmm5[0,1,2,3]
               	vmovq	%xmm4, %rax
               	vpextrq	$0x1, %xmm4, %rcx
               	vmovq	%xmm5, %r8
               	vpextrq	$0x1, %xmm5, %r9
               	xorq	0x10(%rsp), %rax
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x20(%rsp), %r8
               	orq	%r8, %rax
               	xorq	0x28(%rsp), %r9
               	orq	%r9, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r9b
               	movzbq	%r9b, %r9
               	orq	%rbx, %r9
               	vblendps	$0xf, %xmm3, %xmm2, %xmm2 # xmm2 = xmm3[0,1,2,3]
               	vmovq	%xmm2, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r9
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, 0x10(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x20, %eax
               	jge	<addr>
               	nop
               	testb	$-0x80, (%rdx,%rax)
               	je	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	jmp	<addr>
               	movzbq	(%rdi,%rax), %rcx
               	jmp	<addr>
               	vmovups	(%rdx), %ymm2
               	vpblendvb	%ymm2, %ymm1, %ymm0, %ymm0
               	vmovq	%xmm0, %rax
               	xorq	0x10(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x18(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rcx
               	xorq	0x20(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%r9, %rax
               	movl	$0x10, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq

<check_mpsadbw>:
               	subq	$0x30, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	vmovups	(%rdi), %ymm0
               	vmovups	(%rsi), %ymm1
               	xorl	%r14d, %r14d
               	xorl	%eax, %eax
               	leaq	(%r14,%r14,2), %rcx
               	sarxq	%rcx, %rax, %rcx
               	movq	%r14, %r8
               	shlq	$0x4, %r8
               	movslq	%ecx, %rcx
               	movq	%rcx, %rdx
               	sarq	$0x2, %rdx
               	andq	$0x1, %rdx
               	shlq	$0x2, %rdx
               	leaq	(%r8,%rdx), %r10
               	andq	$0x3, %rcx
               	shlq	$0x2, %rcx
               	addq	%r8, %rcx
               	movq	%r14, %r11
               	shlq	$0x3, %r11
               	leaq	(%r10,%rax), %rdx
               	movzbq	(%rdi,%rdx), %r8
               	movzbq	(%rsi,%rcx), %r9
               	subq	%r9, %r8
               	movq	%r8, %r9
               	negq	%r9
               	testl	%r8d, %r8d
               	cmovgeq	%r8, %r9
               	movzbq	0x1(%rdi,%rdx), %r8
               	movzbq	0x1(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r8, %r9
               	movzbq	0x2(%rdi,%rdx), %r8
               	movzbq	0x2(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r9, %r8
               	movzbq	0x3(%rdi,%rdx), %rdx
               	movzbq	0x3(%rsi,%rcx), %r9
               	subq	%r9, %rdx
               	movq	%rdx, %r9
               	negq	%r9
               	testl	%edx, %edx
               	cmovlq	%r9, %rdx
               	addq	%rdx, %r8
               	leaq	(%r11,%rax), %rdx
               	shlq	%rdx
               	movb	%r8b, 0x30(%rsp,%rdx)
               	shrq	$0x8, %r8
               	movb	%r8b, 0x31(%rsp,%rdx)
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
               	vpextrq	$0x1, %xmm2, %rcx
               	vmovq	%xmm3, %rdx
               	vpextrq	$0x1, %xmm3, %r8
               	xorq	%cs:0x30(%rsp), %rax
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x40(%rsp), %rdx
               	orq	%rdx, %rax
               	xorq	0x48(%rsp), %r8
               	orq	%r8, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r13b
               	movzbq	%r13b, %r13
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
               	leaq	(%rdx,%rcx), %r10
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r11
               	shlq	$0x3, %r11
               	leaq	(%r10,%rax), %rdx
               	movzbq	(%rdi,%rdx), %r8
               	movzbq	(%rsi,%rcx), %r9
               	subq	%r9, %r8
               	movq	%r8, %r9
               	negq	%r9
               	testl	%r8d, %r8d
               	cmovgeq	%r8, %r9
               	movzbq	0x1(%rdi,%rdx), %r8
               	movzbq	0x1(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r8, %r9
               	movzbq	0x2(%rdi,%rdx), %r8
               	movzbq	0x2(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r9, %r8
               	movzbq	0x3(%rdi,%rdx), %rdx
               	movzbq	0x3(%rsi,%rcx), %r9
               	subq	%r9, %rdx
               	movq	%rdx, %r9
               	negq	%r9
               	testl	%edx, %edx
               	cmovlq	%r9, %rdx
               	addq	%rdx, %r8
               	leaq	(%r11,%rax), %rdx
               	shlq	%rdx
               	movb	%r8b, 0x30(%rsp,%rdx)
               	shrq	$0x8, %r8
               	movb	%r8b, 0x31(%rsp,%rdx)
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
               	vpextrq	$0x1, %xmm2, %rcx
               	vmovq	%xmm3, %rdx
               	vpextrq	$0x1, %xmm3, %r8
               	xorq	%cs:0x30(%rsp), %rax
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x40(%rsp), %rdx
               	orq	%rdx, %rax
               	xorq	0x48(%rsp), %r8
               	orq	%r8, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r15b
               	movzbq	%r15b, %r15
               	orq	%r13, %r15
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
               	leaq	(%rdx,%rcx), %r10
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r11
               	shlq	$0x3, %r11
               	leaq	(%r10,%rax), %rdx
               	movzbq	(%rdi,%rdx), %r8
               	movzbq	(%rsi,%rcx), %r9
               	subq	%r9, %r8
               	movq	%r8, %r9
               	negq	%r9
               	testl	%r8d, %r8d
               	cmovgeq	%r8, %r9
               	movzbq	0x1(%rdi,%rdx), %r8
               	movzbq	0x1(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r8, %r9
               	movzbq	0x2(%rdi,%rdx), %r8
               	movzbq	0x2(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r9, %r8
               	movzbq	0x3(%rdi,%rdx), %rdx
               	movzbq	0x3(%rsi,%rcx), %r9
               	subq	%r9, %rdx
               	movq	%rdx, %r9
               	negq	%r9
               	testl	%edx, %edx
               	cmovlq	%r9, %rdx
               	addq	%rdx, %r8
               	leaq	(%r11,%rax), %rdx
               	shlq	%rdx
               	movb	%r8b, 0x30(%rsp,%rdx)
               	shrq	$0x8, %r8
               	movb	%r8b, 0x31(%rsp,%rdx)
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
               	vpextrq	$0x1, %xmm2, %rcx
               	vmovq	%xmm3, %rdx
               	vpextrq	$0x1, %xmm3, %r8
               	xorq	%cs:0x30(%rsp), %rax
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x40(%rsp), %rdx
               	orq	%rdx, %rax
               	xorq	0x48(%rsp), %r8
               	orq	%r8, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r13b
               	movzbq	%r13b, %r13
               	orq	%r15, %r13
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
               	leaq	(%rdx,%rcx), %r10
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r11
               	shlq	$0x3, %r11
               	leaq	(%r10,%rax), %rdx
               	movzbq	(%rdi,%rdx), %r8
               	movzbq	(%rsi,%rcx), %r9
               	subq	%r9, %r8
               	movq	%r8, %r9
               	negq	%r9
               	testl	%r8d, %r8d
               	cmovgeq	%r8, %r9
               	movzbq	0x1(%rdi,%rdx), %r8
               	movzbq	0x1(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r8, %r9
               	movzbq	0x2(%rdi,%rdx), %r8
               	movzbq	0x2(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r9, %r8
               	movzbq	0x3(%rdi,%rdx), %rdx
               	movzbq	0x3(%rsi,%rcx), %r9
               	subq	%r9, %rdx
               	movq	%rdx, %r9
               	negq	%r9
               	testl	%edx, %edx
               	cmovlq	%r9, %rdx
               	addq	%rdx, %r8
               	leaq	(%r11,%rax), %rdx
               	shlq	%rdx
               	movb	%r8b, 0x30(%rsp,%rdx)
               	shrq	$0x8, %r8
               	movb	%r8b, 0x31(%rsp,%rdx)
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
               	vpextrq	$0x1, %xmm2, %rcx
               	vmovq	%xmm3, %rdx
               	vpextrq	$0x1, %xmm3, %r8
               	xorq	%cs:0x30(%rsp), %rax
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x40(%rsp), %rdx
               	orq	%rdx, %rax
               	xorq	0x48(%rsp), %r8
               	orq	%r8, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r15b
               	movzbq	%r15b, %r15
               	orq	%r13, %r15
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
               	leaq	(%rdx,%rcx), %r10
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r11
               	shlq	$0x3, %r11
               	leaq	(%r10,%rax), %rdx
               	movzbq	(%rdi,%rdx), %r8
               	movzbq	(%rsi,%rcx), %r9
               	subq	%r9, %r8
               	movq	%r8, %r9
               	negq	%r9
               	testl	%r8d, %r8d
               	cmovgeq	%r8, %r9
               	movzbq	0x1(%rdi,%rdx), %r8
               	movzbq	0x1(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r8, %r9
               	movzbq	0x2(%rdi,%rdx), %r8
               	movzbq	0x2(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r9, %r8
               	movzbq	0x3(%rdi,%rdx), %rdx
               	movzbq	0x3(%rsi,%rcx), %r9
               	subq	%r9, %rdx
               	movq	%rdx, %r9
               	negq	%r9
               	testl	%edx, %edx
               	cmovlq	%r9, %rdx
               	addq	%rdx, %r8
               	leaq	(%r11,%rax), %rdx
               	shlq	%rdx
               	movb	%r8b, 0x30(%rsp,%rdx)
               	shrq	$0x8, %r8
               	movb	%r8b, 0x31(%rsp,%rdx)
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
               	vpextrq	$0x1, %xmm2, %rcx
               	vmovq	%xmm3, %rdx
               	vpextrq	$0x1, %xmm3, %r8
               	xorq	%cs:0x30(%rsp), %rax
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x40(%rsp), %rdx
               	orq	%rdx, %rax
               	xorq	0x48(%rsp), %r8
               	orq	%r8, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%r13b
               	movzbq	%r13b, %r13
               	orq	%r15, %r13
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
               	leaq	(%rdx,%rcx), %r10
               	andq	$0x3, %rax
               	shlq	$0x2, %rax
               	leaq	(%rdx,%rax), %rcx
               	xorl	%eax, %eax
               	movq	%r14, %r11
               	shlq	$0x3, %r11
               	leaq	(%r10,%rax), %rdx
               	movzbq	(%rdi,%rdx), %r8
               	movzbq	(%rsi,%rcx), %r9
               	subq	%r9, %r8
               	movq	%r8, %r9
               	negq	%r9
               	testl	%r8d, %r8d
               	cmovgeq	%r8, %r9
               	movzbq	0x1(%rdi,%rdx), %r8
               	movzbq	0x1(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r8, %r9
               	movzbq	0x2(%rdi,%rdx), %r8
               	movzbq	0x2(%rsi,%rcx), %rbx
               	subq	%rbx, %r8
               	movq	%r8, %rbx
               	negq	%rbx
               	testl	%r8d, %r8d
               	cmovlq	%rbx, %r8
               	addq	%r9, %r8
               	movzbq	0x3(%rdi,%rdx), %rdx
               	movzbq	0x3(%rsi,%rcx), %r9
               	subq	%r9, %rdx
               	movq	%rdx, %r9
               	negq	%r9
               	testl	%edx, %edx
               	cmovlq	%r9, %rdx
               	addq	%rdx, %r8
               	leaq	(%r11,%rax), %rdx
               	shlq	%rdx
               	movb	%r8b, 0x30(%rsp,%rdx)
               	shrq	$0x8, %r8
               	movb	%r8b, 0x31(%rsp,%rdx)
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
               	vzeroupper
               	vmpsadbw	$0x7, %xmm1, %xmm0, %xmm0
               	vmovq	%xmm2, %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	vmovq	%xmm0, %rdx
               	vpextrq	$0x1, %xmm0, %rsi
               	xorq	0x30(%rsp), %rax
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	xorq	0x40(%rsp), %rdx
               	orq	%rdx, %rax
               	xorq	0x48(%rsp), %rsi
               	orq	%rsi, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%r13, %rax
               	movl	$0x40, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x30, %rsp
               	retq

<check_broadcasts>:
               	subq	$0x70, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	vmovups	(%rdi), %xmm1
               	xorl	%ebp, %ebp
               	movq	%rbp, %r14
               	jmp	<addr>
               	vmovups	(%rax), %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x60(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x68(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	incq	%rbp
               	cmpl	$0x4, %ebp
               	jge	<addr>
               	movl	$0x1, %eax
               	shlxq	%rbp, %rax, %rax
               	movslq	%eax, %rsi
               	xorl	%ebx, %ebx
               	leaq	-0x1(%rsi), %r8
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %ebx
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movq	%r8, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movl	%esi, %r9d
               	imull	%ebx, %r9d
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	(%r9,%rax), %r10d
               	movslq	%r10d, %r10
               	movl	%eax, %r11d
               	shll	$0x3, %r11d
               	movslq	%r11d, %r11
               	shrxq	%r11, %rcx, %r11
               	movb	%r11b, 0x60(%rsp,%r10)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	incl	%ebx
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %ebx
               	jl	<addr>
               	testl	%ebp, %ebp
               	jne	<addr>
               	vpextrb	$0x0, %xmm1, %eax
               	movsbq	%al, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastb	%xmm0, %xmm0
               	leaq	0x20(%rsp), %rax
               	vmovups	%xmm0, 0x20(%rsp)
               	jmp	<addr>
               	nopl	(%rax)
               	cmpl	$0x1, %ebp
               	jne	<addr>
               	vpextrw	$0x0, %xmm1, %eax
               	movswq	%ax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastw	%xmm0, %xmm0
               	leaq	0x30(%rsp), %rax
               	vmovups	%xmm0, 0x30(%rsp)
               	jmp	<addr>
               	cmpl	$0x2, %ebp
               	jne	<addr>
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastd	%xmm0, %xmm0
               	leaq	0x40(%rsp), %rax
               	vmovups	%xmm0, 0x40(%rsp)
               	jmp	<addr>
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm0
               	vpbroadcastq	%xmm0, %xmm0
               	leaq	0x50(%rsp), %rax
               	vmovups	%xmm0, 0x50(%rsp)
               	jmp	<addr>
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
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
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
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
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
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
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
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
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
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
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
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
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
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
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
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
               	vmovups	(%rdi), %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vpbroadcastd	%xmm2, %xmm2
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	vmovq	%xmm2, %rax
               	movq	0x60(%rsp), %rdx
               	xorq	%rdx, %rax
               	vpextrq	$0x1, %xmm2, %rcx
               	movq	0x68(%rsp), %rsi
               	xorq	%rsi, %rcx
               	orq	%rcx, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	vmovq	%xmm0, %rax
               	xorq	%rdx, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	%rsi, %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rcx
               	xorq	0x70(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x78(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	vzeroupper
               	orq	%r14, %rcx
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x60(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x61(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x62(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movb	%dl, 0x63(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movb	%dl, 0x64(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movb	%dl, 0x65(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movb	%dl, 0x66(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x67(%rsp)
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x68(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x69(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x6a(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movb	%dl, 0x6b(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movb	%dl, 0x6c(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movb	%dl, 0x6d(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movb	%dl, 0x6e(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x6f(%rsp)
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x70(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x71(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x72(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movb	%dl, 0x73(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movb	%dl, 0x74(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movb	%dl, 0x75(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movb	%dl, 0x76(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x77(%rsp)
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rdx
               	orq	%rdx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rdx
               	orq	%rdx, %rax
               	movb	%al, 0x78(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movb	%dl, 0x79(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	movb	%dl, 0x7a(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movb	%dl, 0x7b(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movb	%dl, 0x7c(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movb	%dl, 0x7d(%rsp)
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movb	%dl, 0x7e(%rsp)
               	shrq	$0x38, %rax
               	movb	%al, 0x7f(%rsp)
               	vmovups	(%rdi), %xmm0
               	vmovq	%xmm0, %rax
               	vmovq	%xmm0, %rsi
               	vmovq	%rsi, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	leaq	0x60(%rsp), %r8
               	movq	0x60(%rsp), %rdx
               	movq	%rax, %r9
               	xorq	%rdx, %r9
               	movq	0x68(%rsp), %r10
               	xorq	%r10, %rax
               	orq	%rax, %r9
               	movl	$0x1, %eax
               	testq	%r9, %r9
               	jne	<addr>
               	xorq	%rsi, %rdx
               	xorq	%r10, %rsi
               	orq	%rsi, %rdx
               	vextracti128	$0x1, %ymm0, %xmm2
               	vmovq	%xmm2, %rax
               	xorq	0x70(%rsp), %rax
               	orq	%rax, %rdx
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	0x78(%rsp), %rax
               	orq	%rax, %rdx
               	testq	%rdx, %rdx
               	setne	%al
               	movzbq	%al, %rax
               	vzeroupper
               	orq	%rcx, %rax
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%r8)
               	leaq	0x10(%r8), %rcx
               	vmovups	(%rdi), %xmm14
               	vmovups	%xmm14, (%rcx)
               	vmovdqa	%xmm1, %xmm0
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovq	%xmm0, %rcx
               	xorq	0x60(%rsp), %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	0x68(%rsp), %rdx
               	orq	%rdx, %rcx
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rdx
               	movq	(%rdi), %rsi
               	xorq	%rsi, %rdx
               	orq	%rdx, %rcx
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	0x78(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	orq	%rcx, %rax
               	movl	$0x80, %ecx
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovneq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x70, %rsp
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
               	movq	%r10, -0x1b0(%rbp)
               	movq	-0x1b0(%rbp), %r11
               	movq	%r11, -0x1a8(%rbp)
               	jmp	<addr>
               	movq	-0xb8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0x1a8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0x1a8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0x1a8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	callq	<addr>
               	movq	%cs:-0x1a8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, %cs:-0x1a8(%rbp)
               	addl	$0x1, %cs:-0x1b0(%rbp)
               	movq	-0x1b0(%rbp), %rax
               	cmpl	$0xc8, %eax
               	jge	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movb	%al, -0xa0(%rbp,%rdx)
               	incq	%rdx
               	cmpl	$0x20, %edx
               	jge	<addr>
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
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x4, %ecx
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rcx,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movb	%al, -0x80(%rbp,%rdx)
               	incq	%rdx
               	cmpl	$0x20, %edx
               	jge	<addr>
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
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x4, %ecx
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rcx,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movb	%al, -0x60(%rbp,%rdx)
               	incq	%rdx
               	cmpl	$0x20, %edx
               	jge	<addr>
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
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x4, %ecx
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rcx,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	vmovups	-0xa0(%rbp), %ymm14
               	vmovups	%ymm14, -0xd0(%rbp)
               	xorl	%r15d, %r15d
               	movq	%r15, %r14
               	leaq	<rip>, %rax # <addr>
               	movslq	(%rax,%r15,4), %rbx
               	movq	%rbx, %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0xd0(%rbp), %ymm14
               	vmovq	%rbx, %xmm15
               	vpsllw	%xmm15, %ymm14, %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x40(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x38(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x30(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x28(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	movq	%rbx, %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0xd0(%rbp), %ymm14
               	vmovq	%rbx, %xmm15
               	vpsrlw	%xmm15, %ymm14, %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x40(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x38(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x30(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x28(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	movq	%rbx, %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	movl	$0x2, %ecx
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0xd0(%rbp), %ymm14
               	vmovq	%rbx, %xmm15
               	vpsraw	%xmm15, %ymm14, %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x40(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x38(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x30(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x28(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	movq	%rbx, %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x4, %edx
               	movl	$0x2, %ecx
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0xd0(%rbp), %ymm14
               	vmovq	%rbx, %xmm15
               	vpsrad	%xmm15, %ymm14, %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	%cs:-0x40(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x38(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x30(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x28(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %r14
               	incq	%r15
               	cmpl	$0xb, %r15d
               	jb	<addr>
               	vzeroupper
               	movl	$0x1, %ecx
               	xorl	%eax, %eax
               	testq	%r14, %r14
               	cmovneq	%rcx, %rax
               	movq	-0x1a8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0x1a8(%rbp)
               	leaq	-0x80(%rbp), %r10
               	movq	%r10, -0x1a0(%rbp)
               	vmovups	-0xa0(%rbp), %ymm2
               	xorl	%r14d, %r14d
               	vmovups	%ymm2, -0x1d0(%rbp)
               	movq	%r14, %rbx
               	leaq	-0xa8(%rbp), %rax
               	movq	-0x1a0(%rbp), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rax)
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r14,8), %rcx
               	vmovdqa	%xmm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rdx
               	vmovq	%rdx, %xmm14
               	vpsllw	%xmm14, %xmm0, %xmm1
               	vextracti128	$0x1, %ymm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rdx
               	vmovq	%rdx, %xmm14
               	vpsllw	%xmm14, %xmm0, %xmm0
               	vmovq	%xmm1, %r10
               	movq	%r10, -0x180(%rbp)
               	vpextrq	$0x1, %xmm1, %r10
               	movq	%r10, -0x188(%rbp)
               	vmovq	%xmm0, %r10
               	movq	%r10, -0x190(%rbp)
               	vpextrq	$0x1, %xmm0, %r10
               	movq	%r10, -0x198(%rbp)
               	vmovdqa	%xmm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rdx
               	vmovq	%rdx, %xmm14
               	vpslld	%xmm14, %xmm0, %xmm3
               	vextracti128	$0x1, %ymm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	movq	%rcx, %rsi
               	cmovaq	%rdx, %rsi
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rdx
               	vmovq	%rsi, %xmm14
               	vpslld	%xmm14, %xmm0, %xmm1
               	vmovdqa	%xmm2, %xmm0
               	vmovq	%xmm3, %r10
               	movq	%r10, -0x160(%rbp)
               	vpextrq	$0x1, %xmm3, %r10
               	movq	%r10, -0x168(%rbp)
               	vmovq	%xmm1, %r10
               	movq	%r10, -0x170(%rbp)
               	vpextrq	$0x1, %xmm1, %r10
               	movq	%r10, -0x178(%rbp)
               	vmovq	%rdx, %xmm14
               	vpsllq	%xmm14, %xmm0, %xmm3
               	vextracti128	$0x1, %ymm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	movq	%rcx, %rsi
               	cmovaq	%rdx, %rsi
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rdx
               	vmovq	%rsi, %xmm14
               	vpsllq	%xmm14, %xmm0, %xmm1
               	vmovdqa	%xmm2, %xmm0
               	vmovq	%xmm3, %r10
               	movq	%r10, -0x140(%rbp)
               	vpextrq	$0x1, %xmm3, %r10
               	movq	%r10, -0x148(%rbp)
               	vmovq	%xmm1, %r10
               	movq	%r10, -0x150(%rbp)
               	vpextrq	$0x1, %xmm1, %r10
               	movq	%r10, -0x158(%rbp)
               	vmovq	%rdx, %xmm14
               	vpsrlw	%xmm14, %xmm0, %xmm3
               	vextracti128	$0x1, %ymm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	movq	%rcx, %rsi
               	cmovaq	%rdx, %rsi
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rdx
               	vmovq	%rsi, %xmm14
               	vpsrlw	%xmm14, %xmm0, %xmm1
               	vmovdqa	%xmm2, %xmm0
               	vmovq	%xmm3, %r10
               	movq	%r10, -0x120(%rbp)
               	vpextrq	$0x1, %xmm3, %r10
               	movq	%r10, -0x128(%rbp)
               	vmovq	%xmm1, %r10
               	movq	%r10, -0x130(%rbp)
               	vpextrq	$0x1, %xmm1, %r10
               	movq	%r10, -0x138(%rbp)
               	movslq	%edx, %rax
               	vmovq	%rax, %xmm14
               	vpsrld	%xmm14, %xmm0, %xmm3
               	vextracti128	$0x1, %ymm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	movq	%rcx, %rsi
               	cmovaq	%rdx, %rsi
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rdx
               	movslq	%esi, %rax
               	vmovq	%rax, %xmm14
               	vpsrld	%xmm14, %xmm0, %xmm1
               	vmovdqa	%xmm2, %xmm0
               	vmovq	%xmm3, %r10
               	movq	%r10, -0x100(%rbp)
               	vpextrq	$0x1, %xmm3, %r10
               	movq	%r10, -0x108(%rbp)
               	vmovq	%xmm1, %r10
               	movq	%r10, -0x110(%rbp)
               	vpextrq	$0x1, %xmm1, %r10
               	movq	%r10, -0x118(%rbp)
               	movslq	%edx, %rax
               	vmovq	%rax, %xmm14
               	vpsrlq	%xmm14, %xmm0, %xmm3
               	vextracti128	$0x1, %ymm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	movq	%rcx, %rsi
               	cmovaq	%rdx, %rsi
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rdx
               	movslq	%esi, %rax
               	vmovq	%rax, %xmm14
               	vpsrlq	%xmm14, %xmm0, %xmm1
               	vmovdqa	%xmm2, %xmm0
               	vmovq	%xmm3, %r10
               	movq	%r10, -0xe0(%rbp)
               	vpextrq	$0x1, %xmm3, %r10
               	movq	%r10, -0xe8(%rbp)
               	vmovq	%xmm1, %r10
               	movq	%r10, -0xf0(%rbp)
               	vpextrq	$0x1, %xmm1, %r10
               	movq	%r10, -0xf8(%rbp)
               	movslq	%edx, %rax
               	vmovq	%rax, %xmm14
               	vpsraw	%xmm14, %xmm0, %xmm3
               	vextracti128	$0x1, %ymm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	movq	%rcx, %rsi
               	cmovaq	%rdx, %rsi
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rdx
               	movslq	%esi, %rax
               	vmovq	%rax, %xmm14
               	vpsraw	%xmm14, %xmm0, %xmm1
               	vmovdqa	%xmm2, %xmm0
               	vmovq	%xmm3, %r15
               	vpextrq	$0x1, %xmm3, %r13
               	vmovq	%xmm1, %r12
               	vpextrq	$0x1, %xmm1, %r10
               	movq	%r10, -0xc0(%rbp)
               	movslq	%edx, %rax
               	vmovq	%rax, %xmm14
               	vpsrad	%xmm14, %xmm0, %xmm1
               	vextracti128	$0x1, %ymm2, %xmm0
               	movl	$0x40, %edx
               	cmpq	$0x40, %rcx
               	cmovaq	%rdx, %rcx
               	movslq	%ecx, %rax
               	vmovq	%rax, %xmm14
               	vpsrad	%xmm14, %xmm0, %xmm0
               	vmovq	%xmm1, %r10
               	movq	%r10, -0xb8(%rbp)
               	vpextrq	$0x1, %xmm1, %r10
               	movq	%r10, -0xc8(%rbp)
               	vmovq	%xmm0, %r10
               	movq	%r10, -0xd0(%rbp)
               	vpextrq	$0x1, %xmm0, %r10
               	movq	%r10, -0xd8(%rbp)
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r14,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x1d0(%rbp), %ymm2
               	movq	-0x180(%rbp), %rax
               	xorq	-0x40(%rbp), %rax
               	movq	-0x188(%rbp), %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x190(%rbp), %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x198(%rbp), %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r14,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x1d0(%rbp), %ymm2
               	movq	%cs:-0x160(%rbp), %rax
               	xorq	-0x40(%rbp), %rax
               	movq	-0x168(%rbp), %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x170(%rbp), %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x178(%rbp), %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r14,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x8, %edx
               	xorl	%ecx, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x1d0(%rbp), %ymm2
               	movq	-0x140(%rbp), %rax
               	xorq	-0x40(%rbp), %rax
               	movq	-0x148(%rbp), %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x150(%rbp), %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x158(%rbp), %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r14,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x1d0(%rbp), %ymm2
               	movq	-0x120(%rbp), %rax
               	xorq	-0x40(%rbp), %rax
               	movq	-0x128(%rbp), %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x130(%rbp), %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x138(%rbp), %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r14,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x4, %edx
               	movl	$0x1, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x1d0(%rbp), %ymm2
               	movq	-0x100(%rbp), %rax
               	xorq	-0x40(%rbp), %rax
               	movq	-0x108(%rbp), %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x110(%rbp), %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0x118(%rbp), %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r14,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x8, %edx
               	movl	$0x1, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x1d0(%rbp), %ymm2
               	movq	-0xe0(%rbp), %rax
               	xorq	-0x40(%rbp), %rax
               	movq	-0xe8(%rbp), %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0xf0(%rbp), %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0xf8(%rbp), %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r14,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x2, %edx
               	movl	$0x2, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x1d0(%rbp), %ymm2
               	movq	%r15, %rax
               	xorq	-0x40(%rbp), %rax
               	movq	%r13, %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	%r12, %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0xc0(%rbp), %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%r14,8), %r8
               	leaq	-0xa0(%rbp), %rdi
               	movl	$0x20, %esi
               	movl	$0x4, %edx
               	movl	$0x2, %ecx
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	vmovups	-0x1d0(%rbp), %ymm2
               	movq	%cs:-0xb8(%rbp), %rax
               	xorq	%cs:-0x40(%rbp), %rax
               	movq	%cs:-0xc8(%rbp), %rcx
               	xorq	-0x38(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0xd0(%rbp), %rcx
               	xorq	-0x30(%rbp), %rcx
               	orq	%rcx, %rax
               	movq	-0xd8(%rbp), %rcx
               	xorq	-0x28(%rbp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	orq	%rax, %rbx
               	incq	%r14
               	cmpl	$0xc, %r14d
               	jb	<addr>
               	vzeroupper
               	movl	$0x2, %ecx
               	xorl	%eax, %eax
               	testq	%rbx, %rbx
               	cmovneq	%rcx, %rax
               	movq	-0x1a8(%rbp), %rbx
               	orl	%eax, %ebx
               	leaq	-0xa0(%rbp), %rdi
               	callq	<addr>
               	orl	%eax, %ebx
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	orl	%eax, %ebx
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	leaq	-0x60(%rbp), %rdx
               	callq	<addr>
               	movl	%ebx, %r10d
               	orl	%eax, %r10d
               	movq	%r10, -0xb8(%rbp)
               	vmovups	-0xa0(%rbp), %xmm1
               	vpmovsxbw	%xmm1, %xmm2
               	vpsrldq	$0x8, %xmm1, %xmm0      # xmm0 = xmm1[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovsxbw	%xmm0, %xmm3
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vpmovsxbd	%xmm1, %xmm2
               	vpsrldq	$0x4, %xmm1, %xmm0      # xmm0 = xmm1[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmovsxbd	%xmm0, %xmm3
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	vpmovsxbq	%xmm1, %xmm2
               	vpsrldq	$0x2, %xmm1, %xmm0      # xmm0 = xmm1[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmovsxbq	%xmm0, %xmm3
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vpmovsxwd	%xmm1, %xmm2
               	vpsrldq	$0x8, %xmm1, %xmm0      # xmm0 = xmm1[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovsxwd	%xmm0, %xmm3
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vpmovsxwq	%xmm1, %xmm2
               	vpsrldq	$0x4, %xmm1, %xmm0      # xmm0 = xmm1[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmovsxwq	%xmm0, %xmm3
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0x80(%rsp)
               	vpmovsxdq	%xmm1, %xmm2
               	vpsrldq	$0x8, %xmm1, %xmm0      # xmm0 = xmm1[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovsxdq	%xmm0, %xmm3
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	vpmovzxbw	%xmm1, %xmm2    # xmm2 = xmm1[0],zero,xmm1[1],zero,xmm1[2],zero,xmm1[3],zero,xmm1[4],zero,xmm1[5],zero,xmm1[6],zero,xmm1[7],zero
               	vpsrldq	$0x8, %xmm1, %xmm0      # xmm0 = xmm1[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovzxbw	%xmm0, %xmm3    # xmm3 = xmm0[0],zero,xmm0[1],zero,xmm0[2],zero,xmm0[3],zero,xmm0[4],zero,xmm0[5],zero,xmm0[6],zero,xmm0[7],zero
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0xc0(%rsp)
               	vpmovzxbd	%xmm1, %xmm2    # xmm2 = xmm1[0],zero,zero,zero,xmm1[1],zero,zero,zero,xmm1[2],zero,zero,zero,xmm1[3],zero,zero,zero
               	vpsrldq	$0x4, %xmm1, %xmm0      # xmm0 = xmm1[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmovzxbd	%xmm0, %xmm3    # xmm3 = xmm0[0],zero,zero,zero,xmm0[1],zero,zero,zero,xmm0[2],zero,zero,zero,xmm0[3],zero,zero,zero
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0xe0(%rsp)
               	vpmovzxbq	%xmm1, %xmm2    # xmm2 = xmm1[0],zero,zero,zero,zero,zero,zero,zero,xmm1[1],zero,zero,zero,zero,zero,zero,zero
               	vpsrldq	$0x2, %xmm1, %xmm0      # xmm0 = xmm1[2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,zero
               	vpmovzxbq	%xmm0, %xmm3    # xmm3 = xmm0[0],zero,zero,zero,zero,zero,zero,zero,xmm0[1],zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0x100(%rsp)
               	vpmovzxwd	%xmm1, %xmm2    # xmm2 = xmm1[0],zero,xmm1[1],zero,xmm1[2],zero,xmm1[3],zero
               	vpsrldq	$0x8, %xmm1, %xmm0      # xmm0 = xmm1[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovzxwd	%xmm0, %xmm3    # xmm3 = xmm0[0],zero,xmm0[1],zero,xmm0[2],zero,xmm0[3],zero
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0x120(%rsp)
               	vpmovzxwq	%xmm1, %xmm2    # xmm2 = xmm1[0],zero,zero,zero,xmm1[1],zero,zero,zero
               	vpsrldq	$0x4, %xmm1, %xmm0      # xmm0 = xmm1[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpmovzxwq	%xmm0, %xmm3    # xmm3 = xmm0[0],zero,zero,zero,xmm0[1],zero,zero,zero
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm3, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0x140(%rsp)
               	vpmovzxdq	%xmm1, %xmm2    # xmm2 = xmm1[0],zero,xmm1[1],zero
               	vpsrldq	$0x8, %xmm1, %xmm0      # xmm0 = xmm1[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpmovzxdq	%xmm0, %xmm1    # xmm1 = xmm0[0],zero,xmm0[1],zero
               	vmovq	%xmm2, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm2, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm2
               	vmovq	%xmm1, %rcx
               	vmovq	%rcx, %xmm0
               	vpextrq	$0x1, %xmm1, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, 0x160(%rsp)
               	xorl	%r14d, %r14d
               	vzeroupper
               	leaq	<rip>, %rdx # <addr>
               	imulq	$0x2aaaaaab, %r14, %rax # imm = 0x2AAAAAAB
               	shrq	$0x20, %rax
               	imulq	$0x6, %rax, %rcx
               	movq	%r14, %rax
               	subq	%rcx, %rax
               	shlq	$0x3, %rax
               	addq	%rax, %rdx
               	xorl	%ebx, %ebx
               	movl	(%rdx), %r15d
               	leal	-0x1(%r15), %r10d
               	movl	%r15d, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %r13
               	movslq	%ecx, %rcx
               	movq	$-0x1, %rax
               	shlxq	%rcx, %rax, %r12
               	movl	0x4(%rdx), %r8d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %ebx
               	jge	<addr>
               	cmpl	$0x6, %r14d
               	setl	%dil
               	movzbq	%dil, %rdi
               	xorl	%edx, %edx
               	movl	%r15d, %esi
               	imull	%ebx, %esi
               	movq	%r10, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leal	(%rsi,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0xa0(%rbp,%rax), %rax
               	orq	%rax, %rdx
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	cmpl	$0x8, %r15d
               	jge	<addr>
               	shrxq	%r13, %rdx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	orq	%r12, %rdx
               	movl	%r8d, %edi
               	imull	%ebx, %edi
               	xorl	%ecx, %ecx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leal	(%rdi,%rcx), %eax
               	movslq	%eax, %rsi
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rdx, %rax
               	movb	%al, -0x20(%rbp,%rsi)
               	incl	%ecx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	incl	%ebx
               	movl	$0x20, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %ebx
               	jl	<addr>
               	leaq	(%rsp), %rcx
               	movq	%r14, %rax
               	shlq	$0x5, %rax
               	addq	%rcx, %rax
               	vmovups	(%rax), %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x20(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x10(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	incq	%r14
               	cmpl	$0xc, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x20, %eax
               	jmp	<addr>
               	movq	-0x1a8(%rbp), %rax
               	leaq	-0x200(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
