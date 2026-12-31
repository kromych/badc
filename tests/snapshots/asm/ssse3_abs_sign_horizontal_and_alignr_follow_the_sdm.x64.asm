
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
               	movq	%rdx, %r14
               	movl	$0x8, %eax
               	cltd
               	idivl	%r14d
               	movq	%rax, %r13
               	xorl	%r15d, %r15d
               	leal	-0x1(%r14), %ebx
               	movl	%r14d, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r12
               	movslq	%eax, %rsi
               	movl	%r13d, %eax
               	shll	%eax
               	cmpl	%eax, %r15d
               	jge	<addr>
               	cmpl	%r13d, %r15d
               	movq	0x38(%rsp), %r11
               	movq	%r11, %rbp
               	cmovlq	%rdi, %rbp
               	movl	%r15d, %eax
               	cltd
               	idivl	%r13d
               	shll	%edx
               	movq	%rdx, %rcx
               	xorl	%r10d, %r10d
               	movl	%r14d, %edx
               	imull	%ecx, %edx
               	movq	%rbx, %r11
               	testl	%r11d, %r11d
               	jl	<addr>
               	shlq	$0x8, %r10
               	leal	(%rdx,%r11), %eax
               	movslq	%eax, %rax
               	movzbq	(%rbp,%rax), %rax
               	orq	%rax, %r10
               	decl	%r11d
               	testl	%r11d, %r11d
               	jge	<addr>
               	shrxq	%r12, %r10, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%rsi, %rax, %rax
               	orq	%rax, %r10
               	leal	0x1(%rcx), %eax
               	movq	%rax, %rdx
               	xorl	%r11d, %r11d
               	imull	%r14d, %edx
               	movq	%rbx, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %r11
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%rbp,%rcx), %rcx
               	orq	%rcx, %r11
               	decl	%eax
               	testl	%eax, %eax
               	jge	<addr>
               	shrxq	%r12, %r11, %rax
               	nopl	(%rax)
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%rsi, %rax, %rax
               	orq	%rax, %r11
               	movq	%r10, %rax
               	subq	%r11, %rax
               	addq	%r10, %r11
               	movq	0x30(%rsp), %r10
               	testl	%r10d, %r10d
               	cmovneq	%rax, %r11
               	testl	%r8d, %r8d
               	je	<addr>
               	movl	$0x1, %eax
               	shlxq	%r12, %rax, %rax
               	decq	%rax
               	cmpq	%rax, %r11
               	jle	<addr>
               	movq	%rax, %r11
               	movl	%r14d, %edx
               	imull	%r15d, %edx
               	xorl	%r10d, %r10d
               	cmpl	%r14d, %r10d
               	jge	<addr>
               	leal	(%rdx,%r10), %eax
               	movslq	%eax, %rax
               	movl	%r10d, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %r11, %rcx
               	movb	%cl, (%r9,%rax)
               	incl	%r10d
               	cmpl	%r14d, %r10d
               	jl	<addr>
               	jmp	<addr>
               	notq	%rax
               	cmpq	%rax, %r11
               	cmovlq	%rax, %r11
               	jmp	<addr>
               	incl	%r15d
               	movl	%r13d, %eax
               	shll	%eax
               	cmpl	%eax, %r15d
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq

<check_mulhrs>:
               	movzbq	0x1(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xf, %rcx
               	movq	%rax, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testq	%rcx, %rcx
               	movq	%rax, %rcx
               	cmovneq	%rdx, %rcx
               	movzbq	0x1(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	(%rsi), %rdx
               	orq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0xf, %rdx
               	movq	%rax, %r8
               	orq	$-0x10000, %r8          # imm = 0xFFFF0000
               	testq	%rdx, %rdx
               	cmovneq	%r8, %rax
               	imulq	%rax, %rcx
               	sarq	$0xe, %rcx
               	leaq	0x1(%rcx), %rax
               	sarq	%rax
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$-0xff01, %rax          # imm = 0xFFFF00FF
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movzbq	0x3(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rdi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0xf, %rdx
               	movq	%rcx, %r8
               	orq	$-0x10000, %r8          # imm = 0xFFFF0000
               	testq	%rdx, %rdx
               	movq	%rcx, %rdx
               	cmovneq	%r8, %rdx
               	movzbq	0x3(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rsi), %r8
               	orq	%r8, %rcx
               	movq	%rcx, %r8
               	shrq	$0xf, %r8
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testq	%r8, %r8
               	cmovneq	%r9, %rcx
               	imulq	%rcx, %rdx
               	sarq	$0xe, %rdx
               	leaq	0x1(%rdx), %rcx
               	sarq	%rcx
               	andq	$-0xff0001, %rax        # imm = 0xFF00FFFF
               	movq	%rcx, %rdx
               	shlq	$0x10, %rdx
               	orq	%rdx, %rax
               	shrq	$0x8, %rcx
               	movabsq	$-0xff000001, %rdx      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rax, %rdx
               	shlq	$0x18, %rcx
               	orq	%rcx, %rdx
               	movzbq	0x5(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xf, %rcx
               	movq	%rax, %r8
               	orq	$-0x10000, %r8          # imm = 0xFFFF0000
               	testq	%rcx, %rcx
               	movq	%rax, %rcx
               	cmovneq	%r8, %rcx
               	movzbq	0x5(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rsi), %r8
               	orq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0xf, %r8
               	movq	%rax, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testq	%r8, %r8
               	cmovneq	%r9, %rax
               	imulq	%rax, %rcx
               	sarq	$0xe, %rcx
               	leaq	0x1(%rcx), %rax
               	sarq	%rax
               	movabsq	$-0xff00000001, %rcx    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x8, %rax
               	movabsq	$-0xff0000000001, %rdx  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%rcx, %rdx
               	shlq	$0x28, %rax
               	orq	%rax, %rdx
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xf, %rcx
               	movq	%rax, %r8
               	orq	$-0x10000, %r8          # imm = 0xFFFF0000
               	testq	%rcx, %rcx
               	movq	%rax, %rcx
               	cmovneq	%r8, %rcx
               	movzbq	0x7(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rsi), %r8
               	orq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0xf, %r8
               	movq	%rax, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testq	%r8, %r8
               	cmovneq	%r9, %rax
               	imulq	%rax, %rcx
               	sarq	$0xe, %rcx
               	leaq	0x1(%rcx), %rax
               	sarq	%rax
               	movabsq	$-0xff000000000001, %rcx # imm = 0xFF00FFFFFFFFFFFF
               	andq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x8, %rax
               	movabsq	$0xffffffffffffff, %r8  # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %r8
               	shlq	$0x38, %rax
               	orq	%rax, %r8
               	movzbq	0x9(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xf, %rcx
               	movq	%rax, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testq	%rcx, %rcx
               	movq	%rax, %rcx
               	cmovneq	%rdx, %rcx
               	movzbq	0x9(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rsi), %rdx
               	orq	%rdx, %rax
               	movq	%rax, %rdx
               	shrq	$0xf, %rdx
               	movq	%rax, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testq	%rdx, %rdx
               	cmovneq	%r9, %rax
               	imulq	%rax, %rcx
               	sarq	$0xe, %rcx
               	leaq	0x1(%rcx), %rax
               	sarq	%rax
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andq	$-0xff01, %rax          # imm = 0xFFFF00FF
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movzbq	0xb(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rdi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0xf, %rdx
               	movq	%rcx, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testq	%rdx, %rdx
               	movq	%rcx, %rdx
               	cmovneq	%r9, %rdx
               	movzbq	0xb(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rsi), %r9
               	orq	%r9, %rcx
               	movq	%rcx, %r9
               	shrq	$0xf, %r9
               	movq	%rcx, %r10
               	orq	$-0x10000, %r10         # imm = 0xFFFF0000
               	testq	%r9, %r9
               	cmovneq	%r10, %rcx
               	imulq	%rcx, %rdx
               	sarq	$0xe, %rdx
               	leaq	0x1(%rdx), %rcx
               	sarq	%rcx
               	andq	$-0xff0001, %rax        # imm = 0xFF00FFFF
               	movq	%rcx, %rdx
               	shlq	$0x10, %rdx
               	orq	%rdx, %rax
               	shrq	$0x8, %rcx
               	movabsq	$-0xff000001, %rdx      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rax, %rdx
               	shlq	$0x18, %rcx
               	orq	%rcx, %rdx
               	movzbq	0xd(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xf, %rcx
               	movq	%rax, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testq	%rcx, %rcx
               	movq	%rax, %rcx
               	cmovneq	%r9, %rcx
               	movzbq	0xd(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rsi), %r9
               	orq	%r9, %rax
               	movq	%rax, %r9
               	shrq	$0xf, %r9
               	movq	%rax, %r10
               	orq	$-0x10000, %r10         # imm = 0xFFFF0000
               	testq	%r9, %r9
               	cmovneq	%r10, %rax
               	imulq	%rax, %rcx
               	sarq	$0xe, %rcx
               	leaq	0x1(%rcx), %rax
               	sarq	%rax
               	movabsq	$-0xff00000001, %rcx    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x8, %rax
               	movabsq	$-0xff0000000001, %rdx  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%rcx, %rdx
               	shlq	$0x28, %rax
               	orq	%rax, %rdx
               	movzbq	0xf(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0xf, %rcx
               	movq	%rax, %r9
               	orq	$-0x10000, %r9          # imm = 0xFFFF0000
               	testq	%rcx, %rcx
               	movq	%rax, %rcx
               	cmovneq	%r9, %rcx
               	movzbq	0xf(%rsi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rsi), %r9
               	orq	%r9, %rax
               	movq	%rax, %r9
               	shrq	$0xf, %r9
               	movq	%rax, %r10
               	orq	$-0x10000, %r10         # imm = 0xFFFF0000
               	testq	%r9, %r9
               	cmovneq	%r10, %rax
               	imulq	%rax, %rcx
               	sarq	$0xe, %rcx
               	leaq	0x1(%rcx), %rax
               	sarq	%rax
               	movabsq	$-0xff000000000001, %rcx # imm = 0xFF00FFFFFFFFFFFF
               	andq	%rdx, %rcx
               	movq	%rax, %rdx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x8, %rax
               	movabsq	$0xffffffffffffff, %r11 # imm = 0xFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x38, %rax
               	orq	%rax, %rcx
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpmulhrsw	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	%r8, %rax
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	%rcx, %rdx
               	orq	%rdx, %rax
               	xorl	%ecx, %ecx
               	movl	$0x10, %edx
               	testq	%rax, %rax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	retq

<check_alignr>:
               	subq	$0x18, %rsp
               	xorl	%edx, %edx
               	movzbq	(%rsi), %rax
               	movb	%al, (%rsp)
               	movzbq	0x1(%rsi), %rax
               	movb	%al, 0x1(%rsp)
               	movzbq	0x2(%rsi), %rax
               	movb	%al, 0x2(%rsp)
               	movzbq	0x3(%rsi), %rax
               	movb	%al, 0x3(%rsp)
               	movzbq	0x4(%rsi), %rax
               	movb	%al, 0x4(%rsp)
               	movzbq	0x5(%rsi), %rax
               	movb	%al, 0x5(%rsp)
               	movzbq	0x6(%rsi), %rax
               	movb	%al, 0x6(%rsp)
               	movzbq	0x7(%rsi), %rax
               	movb	%al, 0x7(%rsp)
               	movzbq	0x8(%rsi), %rax
               	movb	%al, 0x8(%rsp)
               	movzbq	0x9(%rsi), %rax
               	movb	%al, 0x9(%rsp)
               	movzbq	0xa(%rsi), %rax
               	movb	%al, 0xa(%rsp)
               	movzbq	0xb(%rsi), %rax
               	movb	%al, 0xb(%rsp)
               	movzbq	0xc(%rsi), %rax
               	movb	%al, 0xc(%rsp)
               	movzbq	0xd(%rsi), %rax
               	movb	%al, 0xd(%rsp)
               	movzbq	0xe(%rsi), %rax
               	movb	%al, 0xe(%rsp)
               	movzbq	0xf(%rsi), %rax
               	movb	%al, 0xf(%rsp)
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x0, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	movq	%rdx, %r9
               	cmovneq	%rcx, %r9
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, (%rsp,%rax)
               	movq	%rdx, %rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x1(%rax), %rdx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0x1(%rsi,%rax), %rcx
               	jmp	<addr>
               	movzbq	(%rdi), %rcx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x1, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],xmm0[0]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	movq	%r9, %r8
               	cmovneq	%rcx, %r8
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0x5(%rax), %ecx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movzbq	0x5(%rsi,%rax), %rcx
               	jmp	<addr>
               	movzbq	-0xb(%rdi,%rax), %rcx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x5, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[5,6,7,8,9,10,11,12,13,14,15],xmm0[0,1,2,3,4]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r8
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, %cs:(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0x8(%rax), %ecx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movzbq	0x8(%rsi,%rax), %rcx
               	jmp	<addr>
               	movzbq	-0x8(%rdi,%rax), %rcx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x8, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[8,9,10,11,12,13,14,15],xmm0[0,1,2,3,4,5,6,7]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	movq	%r8, %r9
               	cmovneq	%rcx, %r9
               	xorl	%eax, %eax
               	jmp	<addr>
               	movb	%cl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0xf(%rax), %ecx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movzbq	0xf(%rsi), %rcx
               	jmp	<addr>
               	movzbq	-0x1(%rdi,%rax), %rcx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0xf, %xmm1, %xmm0, %xmm0 # xmm0 = xmm1[15],xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	movq	%r9, %rdx
               	cmovneq	%rcx, %rdx
               	movzbq	(%rdi), %rax
               	movb	%al, (%rsp)
               	movzbq	0x1(%rdi), %rax
               	movb	%al, 0x1(%rsp)
               	movzbq	0x2(%rdi), %rax
               	movb	%al, 0x2(%rsp)
               	movzbq	0x3(%rdi), %rax
               	movb	%al, 0x3(%rsp)
               	movzbq	0x4(%rdi), %rax
               	movb	%al, 0x4(%rsp)
               	movzbq	0x5(%rdi), %rax
               	movb	%al, 0x5(%rsp)
               	movzbq	0x6(%rdi), %rax
               	movb	%al, 0x6(%rsp)
               	movzbq	0x7(%rdi), %rax
               	movb	%al, 0x7(%rsp)
               	movzbq	0x8(%rdi), %rax
               	movb	%al, 0x8(%rsp)
               	movzbq	0x9(%rdi), %rax
               	movb	%al, 0x9(%rsp)
               	movzbq	0xa(%rdi), %rax
               	movb	%al, 0xa(%rsp)
               	movzbq	0xb(%rdi), %rax
               	movb	%al, 0xb(%rsp)
               	movzbq	0xc(%rdi), %rax
               	movb	%al, 0xc(%rsp)
               	movzbq	0xd(%rdi), %rax
               	movb	%al, 0xd(%rsp)
               	movzbq	0xe(%rdi), %rax
               	movb	%al, 0xe(%rsp)
               	movzbq	0xf(%rdi), %rax
               	movb	%al, 0xf(%rsp)
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x10, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	movq	%rdx, %r9
               	cmovneq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	%cs:0x11(%rax), %edx
               	cmpl	$0x20, %edx
               	jge	<addr>
               	movzbq	0x1(%rdi,%rax), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x11, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,0]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0x18(%rax), %edx
               	cmpl	$0x20, %edx
               	jge	<addr>
               	movzbq	0x8(%rdi,%rax), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x18, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[8,9,10,11,12,13,14,15,0,1,2,3,4,5,6,7]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0x1f(%rax), %edx
               	cmpl	$0x20, %edx
               	jge	<addr>
               	movzbq	0xf(%rdi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x1f, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[15,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	movq	%r9, %rdx
               	cmovneq	%rcx, %rdx
               	movw	$0x0, (%rsp)
               	movw	$0x0, 0x2(%rsp)
               	movw	$0x0, 0x4(%rsp)
               	movw	$0x0, 0x6(%rsp)
               	movw	$0x0, 0x8(%rsp)
               	movw	$0x0, 0xa(%rsp)
               	movw	$0x0, 0xc(%rsp)
               	movw	$0x0, 0xe(%rsp)
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x20, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rdx
               	movw	$0x0, (%rsp)
               	movw	$0x0, 0x2(%rsp)
               	movw	$0x0, 0x4(%rsp)
               	movw	$0x0, 0x6(%rsp)
               	movw	$0x0, 0x8(%rsp)
               	movw	$0x0, 0xa(%rsp)
               	movw	$0x0, 0xc(%rsp)
               	movw	$0x0, 0xe(%rsp)
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpalignr	$0x28, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[8,9,10,11,12,13,14,15,0,1,2,3,4,5,6,7]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovneq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0xc8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r10d, %r10d
               	movq	%r10, 0x38(%rsp)
               	movq	0x38(%rsp), %r12
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x60(%rsp,%rcx)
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
               	movb	%al, 0x70(%rsp,%rcx)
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
               	xorl	%r15d, %r15d
               	movl	$0x1, %eax
               	shlxq	%r15, %rax, %rax
               	movq	%rax, %rsi
               	leal	-0x1(%rsi), %r8d
               	movl	%esi, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %rbp
               	movslq	%eax, %rax
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %r13
               	movq	%r15, %r14
               	shlq	$0x4, %r14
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
               	movzbq	0x60(%rsp,%r9), %r9
               	orq	%r9, %rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	shrxq	%rbp, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	orq	%r13, %rax
               	leaq	0x90(%rsp), %rcx
               	leaq	(%rcx,%r14), %rdx
               	movq	%rax, %r9
               	negq	%r9
               	testq	%rax, %rax
               	cmovgeq	%rax, %r9
               	movl	%esi, %ecx
               	imull	%ebx, %ecx
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	(%rcx,%rax), %r10d
               	movslq	%r10d, %r10
               	movl	%eax, %r11d
               	shll	$0x3, %r11d
               	movslq	%r11d, %r11
               	shrxq	%r11, %r9, %r11
               	movb	%r11b, (%rdx,%r10)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	incl	%ebx
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %ebx
               	jl	<addr>
               	incq	%r15
               	nopw	(%rax,%rax)
               	cmpl	$0x3, %r15d
               	jl	<addr>
               	movups	0x60(%rsp), %xmm1
               	pabsb	%xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x90(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x98(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	pabsw	%xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	%cs:0xa0(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0xa8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	pabsd	%xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0xb0(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0xb8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, 0x58(%rsp)
               	movl	%r12d, %r10d
               	orl	0x58(%rsp), %r10d
               	movq	%r10, 0x58(%rsp)
               	xorl	%r15d, %r15d
               	movl	$0x1, %eax
               	shlxq	%r15, %rax, %rax
               	movq	%rax, %rdi
               	leal	-0x1(%rdi), %esi
               	movl	%edi, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r14
               	movslq	%eax, %rax
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %r13
               	shlxq	%rax, %rcx, %r12
               	xorl	%ebp, %ebp
               	movl	$0x10, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %ebp
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movl	%edi, %edx
               	imull	%ebp, %edx
               	movq	%rsi, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%rdx,%rax), %r10d
               	movslq	%r10d, %r10
               	movzbq	0x60(%rsp,%r10), %r10
               	orq	%r10, %rcx
               	decl	%eax
               	testl	%eax, %eax
               	jge	<addr>
               	shrxq	%r14, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	orq	%r13, %rcx
               	xorl	%eax, %eax
               	movl	%edi, %r10d
               	imull	%ebp, %r10d
               	movq	%rsi, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%r10,%rdx), %r11d
               	movslq	%r11d, %r11
               	movzbq	0x70(%rsp,%r11), %r11
               	orq	%r11, %rax
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	shrxq	%r14, %rax, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	orq	%r12, %rax
               	leaq	0xc0(%rsp), %rdx
               	movq	%r15, %r10
               	shlq	$0x4, %r10
               	addq	%rdx, %r10
               	testq	%rax, %rax
               	jge	<addr>
               	negq	%rcx
               	movl	%edi, %edx
               	imull	%ebp, %edx
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leal	(%rdx,%rax), %r11d
               	movslq	%r11d, %r11
               	movl	%eax, %ebx
               	shll	$0x3, %ebx
               	movslq	%ebx, %rbx
               	shrxq	%rbx, %rcx, %rbx
               	movb	%bl, (%r10,%r11)
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	jmp	<addr>
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	cmoveq	%rdx, %rcx
               	jmp	<addr>
               	incl	%ebp
               	movl	$0x10, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %ebp
               	jl	<addr>
               	incq	%r15
               	cmpl	$0x3, %r15d
               	jl	<addr>
               	movups	0x60(%rsp), %xmm1
               	movups	0x70(%rsp), %xmm2
               	vpsignb	%xmm2, %xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	%cs:0xc0(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	%cs:0xc8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpsignw	%xmm2, %xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0xd0(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0xd8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpsignd	%xmm2, %xmm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	%cs:0xe0(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	%cs:0xe8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	movq	0x58(%rsp), %r14
               	orl	%eax, %r14d
               	movups	0x60(%rsp), %xmm14
               	movups	%xmm14, 0x50(%rsp)
               	movups	0x70(%rsp), %xmm14
               	movups	%xmm14, 0x40(%rsp)
               	xorl	%ebx, %ebx
               	movq	%rbx, %rcx
               	movq	%rbx, %r8
               	leaq	0x60(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x2, %edx
               	leaq	0x80(%rsp), %r9
               	callq	<addr>
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vphaddw	%xmm15, %xmm14, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x80(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x88(%rsp), %rcx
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
               	leaq	0x60(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	xorl	%r8d, %r8d
               	leaq	0x80(%rsp), %r9
               	callq	<addr>
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vphaddd	%xmm15, %xmm14, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x80(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x88(%rsp), %rcx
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
               	leaq	0x60(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	0x80(%rsp), %r9
               	callq	<addr>
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vphsubw	%xmm15, %xmm14, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	%cs:0x80(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x88(%rsp), %rcx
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
               	leaq	0x60(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x4, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	0x80(%rsp), %r9
               	callq	<addr>
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vphsubd	%xmm15, %xmm14, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x80(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x88(%rsp), %rcx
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
               	xorl	%ebp, %ebp
               	movq	%rbp, %rcx
               	leaq	0x60(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %r8d
               	leaq	0x80(%rsp), %r9
               	callq	<addr>
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vphaddsw	%xmm15, %xmm14, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x80(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x88(%rsp), %rcx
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
               	leaq	0x60(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	movl	$0x1, %r8d
               	leaq	0x80(%rsp), %r9
               	callq	<addr>
               	movups	0x50(%rsp), %xmm14
               	movups	0x40(%rsp), %xmm15
               	vphsubsw	%xmm15, %xmm14, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	0x80(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x88(%rsp), %rcx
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
               	movl	$0x4, %eax
               	xorl	%ecx, %ecx
               	testq	%rbx, %rbx
               	cmoveq	%rcx, %rax
               	movl	$0x8, %ecx
               	xorl	%edx, %edx
               	testq	%rbp, %rbp
               	cmoveq	%rdx, %rcx
               	jmp	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movl	$0x1, %r10d
               	movq	%r10, 0x58(%rsp)
               	jmp	<addr>
               	orl	%ecx, %eax
               	orl	%eax, %r14d
               	leaq	0x60(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %r14d
               	leaq	0x60(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	callq	<addr>
               	movl	%r14d, %r12d
               	orl	%eax, %r12d
               	addl	$0x1, 0x38(%rsp)
               	movq	0x38(%rsp), %rax
               	cmpl	$0x190, %eax            # imm = 0x190
               	jl	<addr>
               	movq	%r12, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xc8, %rsp
               	retq
