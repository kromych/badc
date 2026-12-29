
avx2_arithmetic_compares_and_packs_follow_the_sdm.x64:	file format elf64-x86-64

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

<check_products>:
               	subq	$0x148, %rsp            # imm = 0x148
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%eax, %eax
               	movzbq	(%rdi,%rax), %rdx
               	movzbq	(%rsi,%rax), %r8
               	addq	%r8, %rdx
               	incq	%rdx
               	sarq	%rdx
               	movb	%dl, 0x50(%rsp,%rax)
               	movzbq	0x1(%rdi,%rax), %rdx
               	movzbq	0x1(%rsi,%rax), %r8
               	addq	%r8, %rdx
               	incq	%rdx
               	sarq	%rdx
               	movb	%dl, 0x51(%rsp,%rax)
               	movzbq	0x2(%rdi,%rax), %rdx
               	movzbq	0x2(%rsi,%rax), %r8
               	addq	%r8, %rdx
               	incq	%rdx
               	sarq	%rdx
               	movb	%dl, 0x52(%rsp,%rax)
               	movzbq	0x3(%rdi,%rax), %rdx
               	movzbq	0x3(%rsi,%rax), %r8
               	addq	%r8, %rdx
               	incq	%rdx
               	sarq	%rdx
               	movb	%dl, 0x53(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%r9d, %r9d
               	xorl	%ecx, %ecx
               	movq	%r9, %rdx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r8
               	movzbq	(%rdi,%r8), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %r10
               	orq	$-0x10000, %r10         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmoveq	%rcx, %r10
               	xorl	%ecx, %ecx
               	movq	%r9, %rdx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r8
               	movzbq	(%rsi,%r8), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0xf, %rax
               	movq	%rcx, %rdx
               	orq	$-0x10000, %rdx         # imm = 0xFFFF0000
               	testb	$0x1, %al
               	cmovneq	%rdx, %rcx
               	imulq	%rcx, %r10
               	xorl	%ecx, %ecx
               	movq	%r9, %rdx
               	shlq	%rdx
               	movl	$0x1, %eax
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r8
               	movzbq	(%rdi,%r8), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%edx, %edx
               	movq	%r9, %r8
               	shlq	%r8
               	movl	$0x1, %eax
               	shlq	$0x8, %rdx
               	leaq	(%r8,%rax), %r11
               	movzbq	(%rsi,%r11), %r11
               	orq	%r11, %rdx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	imulq	%rdx, %rcx
               	xorl	%edx, %edx
               	movq	%r9, %r8
               	shlq	%r8
               	movl	$0x1, %eax
               	shlq	$0x8, %rdx
               	leaq	(%r8,%rax), %rbx
               	movzbq	(%rdi,%rbx), %rbx
               	orq	%rbx, %rdx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	xorl	%r8d, %r8d
               	movq	%r9, %rbx
               	shlq	%rbx
               	movl	$0x1, %eax
               	shlq	$0x8, %r8
               	leaq	(%rbx,%rax), %rbp
               	movzbq	(%rsi,%rbp), %rbp
               	orq	%rbp, %r8
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	leaq	(%rdx,%r8), %rax
               	leaq	0x1(%rax), %rdx
               	shrq	%rdx
               	movq	%r9, %r8
               	shlq	%r8
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %rbx
               	movq	%rax, %rbp
               	shlq	$0x3, %rbp
               	shrxq	%rbp, %rdx, %rbp
               	movb	%bpl, 0x70(%rsp,%rbx)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	movq	%r10, %r8
               	sarq	$0x10, %r8
               	movq	%r9, %r11
               	shlq	%r11
               	xorl	%eax, %eax
               	leaq	(%r11,%rax), %rbx
               	movq	%rax, %rbp
               	shlq	$0x3, %rbp
               	shrxq	%rbp, %r8, %rbp
               	movb	%bpl, 0x90(%rsp,%rbx)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	shrq	$0x10, %rcx
               	movq	%r9, %r8
               	shlq	%r8
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %r11
               	movq	%rax, %rbx
               	shlq	$0x3, %rbx
               	shrxq	%rbx, %rcx, %rbx
               	movb	%bl, 0xb0(%rsp,%r11)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	movq	%r10, %rax
               	sarq	$0xe, %rax
               	leaq	0x1(%rax), %rcx
               	sarq	%rcx
               	movq	%r9, %r8
               	shlq	%r8
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %r11
               	movq	%rax, %rbx
               	shlq	$0x3, %rbx
               	shrxq	%rbx, %rcx, %rbx
               	movb	%bl, 0xd0(%rsp,%r11)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	movq	%r9, %rdx
               	shlq	%rdx
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	movq	%rax, %r11
               	shlq	$0x3, %r11
               	shrxq	%r11, %r10, %r11
               	movb	%r11b, 0xf0(%rsp,%r8)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	incq	%r9
               	cmpl	$0x10, %r9d
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0x1f, %rax
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %rdx
               	testb	$0x1, %al
               	cmoveq	%rcx, %rdx
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	(%rsi,%rax), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0x1f, %rax
               	movabsq	$-0x100000000, %r9      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r9
               	testb	$0x1, %al
               	cmovneq	%r9, %rcx
               	imulq	%rcx, %rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	movb	%cl, 0x110(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0x1f, %rax
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %rdx
               	testb	$0x1, %al
               	cmoveq	%rcx, %rdx
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rsi,%rax), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0x1f, %rax
               	movabsq	$-0x100000000, %r9      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r9
               	testb	$0x1, %al
               	cmovneq	%r9, %rcx
               	imulq	%rcx, %rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	movb	%cl, 0x118(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0x1f, %rax
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %rdx
               	testb	$0x1, %al
               	cmoveq	%rcx, %rdx
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rsi,%rax), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0x1f, %rax
               	movabsq	$-0x100000000, %r9      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r9
               	testb	$0x1, %al
               	cmovneq	%r9, %rcx
               	imulq	%rcx, %rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	movb	%cl, 0x120(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rdi,%rax), %rdx
               	orq	%rdx, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0x1f, %rax
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %rdx
               	testb	$0x1, %al
               	cmoveq	%rcx, %rdx
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rsi,%rax), %r9
               	orq	%r9, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	movq	%rcx, %rax
               	shrq	$0x1f, %rax
               	movabsq	$-0x100000000, %r9      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r9
               	testb	$0x1, %al
               	cmovneq	%r9, %rcx
               	imulq	%rcx, %rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	movb	%cl, 0x128(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	vmovups	(%rdi), %ymm0
               	vmovups	(%rsi), %ymm1
               	vpavgb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x130(%rsp)
               	vmovaps	%ymm0, %ymm14
               	vmovups	%ymm14, 0x30(%rsp)
               	vmovaps	%ymm1, %ymm14
               	vmovups	%ymm14, 0x10(%rsp)
               	leaq	0x130(%rsp), %rdi
               	leaq	0x50(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vmovups	0x30(%rsp), %ymm14
               	vmovups	0x10(%rsp), %ymm15
               	vpavgw	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, 0x130(%rsp)
               	leaq	0x130(%rsp), %rdi
               	leaq	0x70(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vmovups	0x30(%rsp), %ymm14
               	vmovups	0x10(%rsp), %ymm15
               	vpmulhw	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, 0x130(%rsp)
               	leaq	0x130(%rsp), %rdi
               	leaq	0x90(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vmovups	0x30(%rsp), %ymm14
               	vmovups	0x10(%rsp), %ymm15
               	vpmulhuw	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, 0x130(%rsp)
               	leaq	0x130(%rsp), %rdi
               	leaq	0xb0(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vmovups	0x30(%rsp), %ymm14
               	vmovups	0x10(%rsp), %ymm15
               	vpmulhrsw	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, 0x130(%rsp)
               	leaq	0x130(%rsp), %rdi
               	leaq	0xd0(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vmovups	0x30(%rsp), %ymm14
               	vmovups	0x10(%rsp), %ymm15
               	vpmullw	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, 0x130(%rsp)
               	leaq	0x130(%rsp), %rdi
               	leaq	0xf0(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vmovups	0x30(%rsp), %ymm14
               	vmovups	0x10(%rsp), %ymm15
               	vpmuldq	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, 0x130(%rsp)
               	vzeroupper
               	leaq	0x130(%rsp), %rdi
               	leaq	0x110(%rsp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x148, %rsp            # imm = 0x148
               	retq
               	vzeroupper
               	movl	$0x2, %eax
               	jmp	<addr>

<model_horizontal>:
               	subq	$0x38, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, 0x58(%rsp)
               	movq	%r9, 0x38(%rsp)
               	movq	%r8, 0x40(%rsp)
               	movq	%rcx, 0x48(%rsp)
               	movq	%rdx, %r14
               	movq	%rsi, 0x50(%rsp)
               	movl	$0x8, %eax
               	cltd
               	idivl	%r14d
               	movq	%rax, %rsi
               	xorl	%r9d, %r9d
               	leal	-0x1(%r14), %ebx
               	movl	%r14d, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r12
               	movslq	%eax, %r8
               	xorl	%r13d, %r13d
               	movq	%r9, %rdi
               	shlq	$0x4, %rdi
               	movq	0x38(%rsp), %r15
               	addq	%rdi, %r15
               	movl	%esi, %eax
               	shll	%eax
               	cmpl	%eax, %r13d
               	jge	<addr>
               	cmpl	%esi, %r13d
               	movq	0x58(%rsp), %r10
               	movq	0x50(%rsp), %r11
               	movq	%r11, %rax
               	cmovlq	%r10, %rax
               	leaq	(%rax,%rdi), %rbp
               	movl	%r13d, %eax
               	cltd
               	idivl	%esi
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
               	shlxq	%r8, %rax, %rax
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
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%r8, %rax, %rax
               	orq	%rax, %r11
               	movq	%r10, %rax
               	subq	%r11, %rax
               	addq	%r10, %r11
               	movq	0x48(%rsp), %r10
               	testl	%r10d, %r10d
               	cmovneq	%rax, %r11
               	cmpl	$0x0, 0x40(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	shlxq	%r12, %rax, %rax
               	negq	%rax
               	movl	$0x1, %ecx
               	shlxq	%r12, %rcx, %rcx
               	decq	%rcx
               	cmpq	%rax, %r11
               	jge	<addr>
               	movq	%rax, %r11
               	movl	%r14d, %edx
               	imull	%r13d, %edx
               	xorl	%r10d, %r10d
               	cmpl	%r14d, %r10d
               	jge	<addr>
               	leal	(%rdx,%r10), %eax
               	movslq	%eax, %rax
               	movl	%r10d, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %r11, %rcx
               	movb	%cl, (%r15,%rax)
               	incl	%r10d
               	cmpl	%r14d, %r10d
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rcx, %r11
               	cmovgq	%rcx, %r11
               	jmp	<addr>
               	incl	%r13d
               	movl	%esi, %eax
               	shll	%eax
               	cmpl	%eax, %r13d
               	jl	<addr>
               	incq	%r9
               	cmpl	$0x2, %r9d
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x38, %rsp
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x178, %rsp            # imm = 0x178
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x4c0, %rsp            # imm = 0x4C0
               	andq	$-0x20, %rsp
               	xorl	%r10d, %r10d
               	movq	%r10, -0x168(%rbp)
               	movq	-0x168(%rbp), %r11
               	movq	%r11, -0xc8(%rbp)
               	jmp	<addr>
               	movq	%cs:-0xc8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, %cs:-0xc8(%rbp)
               	addq	$0x1, %cs:-0x168(%rbp)
               	movq	-0x168(%rbp), %rax
               	cmpl	$0x12c, %eax            # imm = 0x12C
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
               	movq	-0x168(%rbp), %rcx
               	imulq	$0x33333334, %rcx, %rax # imm = 0x33333334
               	shrq	$0x20, %rax
               	leal	(%rax,%rax,4), %eax
               	subl	%eax, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	-0x80(%rbp), %rax
               	leaq	0x8(%rax), %rcx
               	leaq	-0xa0(%rbp), %rax
               	addq	$0x8, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	vzeroupper
               	vmovups	-0xa0(%rbp), %ymm2
               	vmovups	-0x80(%rbp), %ymm1
               	vpaddsb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vpaddsw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	vpaddusb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vpaddusw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vpsubsb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x80(%rsp)
               	vpsubsw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	vpsubusb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0xc0(%rsp)
               	vpsubusw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0xe0(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0xa8(%rbp)
               	vzeroupper
               	movq	-0xa8(%rbp), %rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	movl	$0x2, %eax
               	movl	$0x1, %ebx
               	testb	$0x1, %cl
               	cmovneq	%rax, %rbx
               	movq	-0xa8(%rbp), %r12
               	andl	$0x2, %r12d
               	leal	-0x1(%rbx), %r8d
               	movq	%rbx, %rcx
               	shlq	$0x3, %rcx
               	leaq	-0x1(%rcx), %rdx
               	movl	$0x1, %eax
               	shlxq	%rdx, %rax, %rax
               	movq	%rax, %r10
               	negq	%r10
               	movq	%r10, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%rdx, -0xb0(%rbp)
               	xorl	%r13d, %r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r13d
               	jge	<addr>
               	xorl	%esi, %esi
               	movl	%ebx, %edx
               	imull	%r13d, %edx
               	movq	%r8, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdx,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0xa0(%rbp,%rax), %rax
               	orq	%rax, %rsi
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	testl	%r12d, %r12d
               	jne	<addr>
               	movq	-0xb0(%rbp), %r10
               	shrxq	%r10, %rsi, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	movq	-0xb8(%rbp), %r10
               	shlxq	%r10, %rax, %rax
               	orq	%rax, %rsi
               	xorl	%ecx, %ecx
               	movl	%ebx, %edi
               	imull	%r13d, %edi
               	movq	%r8, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%rdi,%rdx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x80(%rbp,%rax), %rax
               	orq	%rax, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	testl	%r12d, %r12d
               	jne	<addr>
               	movq	-0xb0(%rbp), %r10
               	shrxq	%r10, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	movq	-0xb8(%rbp), %r10
               	shlxq	%r10, %rax, %rax
               	orq	%rax, %rcx
               	movq	%rsi, %rdx
               	subq	%rcx, %rdx
               	addq	%rsi, %rcx
               	movq	-0xa8(%rbp), %rax
               	cmpl	$0x4, %eax
               	cmovlq	%rcx, %rdx
               	testl	%r12d, %r12d
               	jne	<addr>
               	movl	$0x1, %eax
               	movq	-0xb0(%rbp), %r10
               	shlxq	%r10, %rax, %rax
               	decq	%rax
               	movq	-0xc0(%rbp), %rsi
               	cmpq	%rsi, %rdx
               	jge	<addr>
               	movl	%ebx, %edi
               	imull	%r13d, %edi
               	xorl	%ecx, %ecx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	leal	(%rdi,%rcx), %eax
               	movslq	%eax, %rdx
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rsi, %rax
               	movb	%al, -0x40(%rbp,%rdx)
               	incl	%ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rax, %rdx
               	movq	%rdx, %rsi
               	cmovgq	%rax, %rsi
               	jmp	<addr>
               	xorl	%esi, %esi
               	movl	$0x1, %eax
               	movq	-0xb8(%rbp), %r10
               	shlxq	%r10, %rax, %rax
               	decq	%rax
               	jmp	<addr>
               	incl	%r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r13d
               	jl	<addr>
               	leaq	(%rsp), %rcx
               	movq	-0xa8(%rbp), %rax
               	shlq	$0x5, %rax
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
               	addq	$0x1, %cs:-0xa8(%rbp)
               	movq	%cs:-0xa8(%rbp), %rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0xc8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xc0(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0xc0(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xc0(%rbp)
               	vmovups	-0xa0(%rbp), %ymm1
               	vmovups	-0x80(%rbp), %ymm0
               	vpminsb	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x1c0(%rsp)
               	vpmaxsb	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x1e0(%rsp)
               	vpminsw	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x200(%rsp)
               	vpmaxsw	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x220(%rsp)
               	vpminsd	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x240(%rsp)
               	vpmaxsd	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x260(%rsp)
               	vpminub	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x280(%rsp)
               	vpmaxub	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x2a0(%rsp)
               	vpminuw	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x2c0(%rsp)
               	vpmaxuw	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x2e0(%rsp)
               	vpminud	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x300(%rsp)
               	vpmaxud	%ymm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0x320(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0xa8(%rbp)
               	vzeroupper
               	movq	-0xa8(%rbp), %rdx
               	cmpl	$0xc, %edx
               	jge	<addr>
               	movl	$0x1, %esi
               	movq	%rdx, %rcx
               	shrq	%rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	leaq	(%rax,%rax,2), %rax
               	subq	%rax, %rcx
               	shlxq	%rcx, %rsi, %rax
               	movq	%rax, %rbx
               	cmpl	$0x6, %edx
               	setl	%r12b
               	movzbq	%r12b, %r12
               	leal	-0x1(%rbx), %r8d
               	movl	%ebx, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %r10
               	movq	%r10, -0xb0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	xorl	%r13d, %r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r13d
               	jge	<addr>
               	xorl	%esi, %esi
               	movl	%ebx, %edx
               	imull	%r13d, %edx
               	movq	%r8, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdx,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0xa0(%rbp,%rax), %rax
               	orq	%rax, %rsi
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	testq	%r12, %r12
               	je	<addr>
               	nopl	(%rax)
               	cmpl	$0x8, %ebx
               	jge	<addr>
               	movq	-0xb0(%rbp), %r10
               	shrxq	%r10, %rsi, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rcx
               	movq	-0xb8(%rbp), %rax
               	movslq	%eax, %rax
               	shlxq	%rax, %rcx, %rax
               	orq	%rax, %rsi
               	xorl	%ecx, %ecx
               	movl	%ebx, %edi
               	imull	%r13d, %edi
               	movq	%r8, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%rdi,%rdx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x80(%rbp,%rax), %rax
               	orq	%rax, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	testq	%r12, %r12
               	je	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x8, %ebx
               	jge	<addr>
               	movq	-0xb0(%rbp), %r10
               	shrxq	%r10, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdx
               	movq	-0xb8(%rbp), %rax
               	movslq	%eax, %rax
               	shlxq	%rax, %rdx, %rax
               	orq	%rax, %rcx
               	cmpq	%rcx, %rsi
               	setl	%dl
               	movzbq	%dl, %rdx
               	cmpq	%rcx, %rsi
               	setb	%al
               	movzbq	%al, %rax
               	testq	%r12, %r12
               	movq	%rax, %rdi
               	cmovneq	%rdx, %rdi
               	testl	%edi, %edi
               	sete	%dl
               	movzbq	%dl, %rdx
               	movq	-0xa8(%rbp), %rax
               	testb	$0x1, %al
               	cmoveq	%rdi, %rdx
               	testq	%rdx, %rdx
               	movq	%rcx, %rdi
               	cmovneq	%rsi, %rdi
               	movl	%ebx, %esi
               	imull	%r13d, %esi
               	xorl	%ecx, %ecx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	leal	(%rsi,%rcx), %eax
               	movslq	%eax, %rdx
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rdi, %rax
               	movb	%al, -0x40(%rbp,%rdx)
               	incl	%ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	incl	%r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r13d
               	jl	<addr>
               	leaq	0x1c0(%rsp), %rcx
               	movq	-0xa8(%rbp), %rax
               	shlq	$0x5, %rax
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
               	addq	$0x1, %cs:-0xa8(%rbp)
               	movq	%cs:-0xa8(%rbp), %rdx
               	cmpl	$0xc, %edx
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0xc0(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xa8(%rbp)
               	vmovups	-0xa0(%rbp), %ymm1
               	vmovups	-0x80(%rbp), %ymm2
               	vpabsb	%ymm1, %ymm0
               	vmovups	%ymm0, 0x100(%rsp)
               	vpabsw	%ymm1, %ymm0
               	vmovups	%ymm0, 0x120(%rsp)
               	vpabsd	%ymm1, %ymm0
               	vmovups	%ymm0, 0x140(%rsp)
               	vpsignb	%ymm2, %ymm1, %ymm0
               	vmovups	%ymm0, 0x160(%rsp)
               	vpsignw	%ymm2, %ymm1, %ymm0
               	vmovups	%ymm0, 0x180(%rsp)
               	vpsignd	%ymm2, %ymm1, %ymm0
               	vmovups	%ymm0, 0x1a0(%rsp)
               	xorl	%r12d, %r12d
               	vzeroupper
               	movl	$0x1, %eax
               	shlxq	%r12, %rax, %rax
               	movq	%rax, %r8
               	leal	-0x1(%r8), %ebx
               	xorl	%r14d, %r14d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %r14d
               	jge	<addr>
               	xorl	%esi, %esi
               	movl	%r8d, %edx
               	imull	%r14d, %edx
               	movq	%rbx, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdx,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0xa0(%rbp,%rax), %rax
               	orq	%rax, %rsi
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	cmpl	$0x8, %r8d
               	jge	<addr>
               	movl	%r8d, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rsi, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdx
               	movslq	%ecx, %rax
               	shlxq	%rax, %rdx, %rax
               	orq	%rax, %rsi
               	xorl	%edx, %edx
               	movl	%r8d, %edi
               	imull	%r14d, %edi
               	movq	%rbx, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leal	(%rdi,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x80(%rbp,%rax), %rax
               	orq	%rax, %rdx
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	cmpl	$0x8, %r8d
               	jge	<addr>
               	movl	%r8d, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rdx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdi
               	movslq	%ecx, %rax
               	shlxq	%rax, %rdi, %rax
               	orq	%rax, %rdx
               	movq	%rsi, %rcx
               	negq	%rcx
               	testq	%rsi, %rsi
               	movq	%rsi, %r10
               	cmovlq	%rcx, %r10
               	movl	%r8d, %r9d
               	imull	%r14d, %r9d
               	xorl	%ecx, %ecx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leal	(%r9,%rcx), %eax
               	movslq	%eax, %rdi
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %r10, %rax
               	movb	%al, -0x60(%rbp,%rdi)
               	incl	%ecx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	negq	%rsi
               	movl	%r8d, %edi
               	imull	%r14d, %edi
               	xorl	%ecx, %ecx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leal	(%rdi,%rcx), %eax
               	movslq	%eax, %rdx
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rsi, %rax
               	movb	%al, -0x40(%rbp,%rdx)
               	incl	%ecx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	jmp	<addr>
               	xorl	%eax, %eax
               	testq	%rdx, %rdx
               	cmoveq	%rax, %rsi
               	jmp	<addr>
               	incl	%r14d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %r14d
               	jl	<addr>
               	leaq	0x100(%rsp), %rcx
               	movq	%r12, %rax
               	shlq	$0x5, %rax
               	addq	%rcx, %rax
               	vmovups	(%rax), %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	vzeroupper
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x60(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x160(%rsp), %rcx
               	movq	%r12, %rax
               	shlq	$0x5, %rax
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
               	incq	%r12
               	cmpl	$0x3, %r12d
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0xa8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0x170(%rbp)
               	vmovups	-0xa0(%rbp), %ymm1
               	vmovups	-0x80(%rbp), %ymm0
               	vphaddw	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0xc0(%rbp)
               	vphaddd	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0xe0(%rbp)
               	vphsubw	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0x100(%rbp)
               	vphsubd	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0x120(%rbp)
               	vphaddsw	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0x140(%rbp)
               	vphsubsw	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0x160(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0xc0(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x10, %eax
               	movq	-0x170(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0x170(%rbp)
               	vmovups	-0xa0(%rbp), %ymm2
               	vmovups	-0x80(%rbp), %ymm1
               	vpcmpgtb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x340(%rsp)
               	vpcmpgtw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x360(%rsp)
               	vpcmpgtd	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x380(%rsp)
               	vpcmpgtq	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x3a0(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0xa8(%rbp)
               	vzeroupper
               	movq	-0xa8(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jge	<addr>
               	movl	$0x1, %eax
               	shlxq	%rcx, %rax, %rax
               	movq	%rax, %r9
               	leal	-0x1(%r9), %r8d
               	movl	%r9d, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %r12
               	movq	%rcx, -0xb0(%rbp)
               	xorl	%r13d, %r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r9d
               	cmpl	%eax, %r13d
               	jge	<addr>
               	xorl	%esi, %esi
               	movl	%r9d, %edx
               	imull	%r13d, %edx
               	movq	%r8, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdx,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0xa0(%rbp,%rax), %rax
               	orq	%rax, %rsi
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	cmpl	$0x8, %r9d
               	jge	<addr>
               	shrxq	%r12, %rsi, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rcx
               	movq	-0xb0(%rbp), %rax
               	movslq	%eax, %rax
               	shlxq	%rax, %rcx, %rax
               	orq	%rax, %rsi
               	xorl	%ecx, %ecx
               	movl	%r9d, %edi
               	imull	%r13d, %edi
               	movq	%r8, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%rdi,%rdx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x80(%rbp,%rax), %rax
               	orq	%rax, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	cmpl	$0x8, %r9d
               	jge	<addr>
               	shrxq	%r12, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdx
               	movq	-0xb0(%rbp), %rax
               	movslq	%eax, %rax
               	shlxq	%rax, %rdx, %rax
               	orq	%rax, %rcx
               	movq	$-0x1, %rdi
               	xorl	%edx, %edx
               	cmpq	%rcx, %rsi
               	cmovleq	%rdx, %rdi
               	movl	%r9d, %esi
               	imull	%r13d, %esi
               	xorl	%ecx, %ecx
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leal	(%rsi,%rcx), %eax
               	movslq	%eax, %rdx
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rdi, %rax
               	movb	%al, -0x40(%rbp,%rdx)
               	incl	%ecx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	incl	%r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r9d
               	cmpl	%eax, %r13d
               	jl	<addr>
               	leaq	0x340(%rsp), %rcx
               	movq	-0xa8(%rbp), %rax
               	shlq	$0x5, %rax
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
               	addq	$0x1, -0xa8(%rbp)
               	movq	-0xa8(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	%cs:-0x170(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xe0(%rbp)
               	leaq	-0xa0(%rbp), %r10
               	movq	%r10, -0xc0(%rbp)
               	leaq	-0x80(%rbp), %r10
               	movq	%r10, -0xc8(%rbp)
               	vmovups	-0xa0(%rbp), %ymm2
               	vmovups	-0x80(%rbp), %ymm1
               	vpacksswb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x3c0(%rsp)
               	vpackssdw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x3e0(%rsp)
               	vpackuswb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x400(%rsp)
               	vpackusdw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x420(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0xd8(%rbp)
               	vzeroupper
               	movq	-0xd8(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jge	<addr>
               	movl	$0x4, %edx
               	movl	$0x2, %eax
               	testb	$0x1, %cl
               	movq	%rax, %r10
               	cmovneq	%rdx, %r10
               	movq	%r10, -0xb0(%rbp)
               	movq	-0xd8(%rbp), %r10
               	cmpl	$0x2, %r10d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, -0xb8(%rbp)
               	movl	$0x10, %eax
               	movq	-0xb0(%rbp), %r9
               	cltd
               	idivl	%r9d
               	movq	%rax, %r13
               	leal	-0x1(%r9), %r14d
               	movq	%r9, %rax
               	shlq	$0x3, %rax
               	shrq	%r9
               	movq	%r9, %r12
               	shlq	$0x3, %r12
               	xorl	%r10d, %r10d
               	movq	%r10, -0xd0(%rbp)
               	movq	%r10, %rcx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	shlq	$0x4, %rcx
               	leaq	%cs:-0x40(%rbp), %rdx
               	leaq	%cs:(%rdx,%rcx), %rbx
               	movq	%rcx, -0xa8(%rbp)
               	xorl	%r15d, %r15d
               	movl	%r13d, %ecx
               	shll	%ecx
               	cmpl	%ecx, %r15d
               	jge	<addr>
               	cmpl	%r13d, %r15d
               	movq	-0xc0(%rbp), %r10
               	movq	-0xc8(%rbp), %r11
               	movq	%r11, %rcx
               	cmovlq	%r10, %rcx
               	movq	%rcx, %r8
               	addq	-0xa8(%rbp), %r8
               	pushq	%rax
               	movl	%r15d, %eax
               	cltd
               	idivl	%r13d
               	popq	%rax
               	movq	%rdx, %rdi
               	xorl	%edx, %edx
               	movq	%rdi, %r10
               	movq	-0xb0(%rbp), %rdi
               	imull	%r10d, %edi
               	movq	%r14, %rsi
               	testl	%esi, %esi
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leal	(%rdi,%rsi), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%r8,%rcx), %rcx
               	orq	%rcx, %rdx
               	decl	%esi
               	testl	%esi, %esi
               	jge	<addr>
               	leaq	-0x1(%rax), %rcx
               	shrxq	%rcx, %rdx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %rcx
               	orq	%rcx, %rdx
               	cmpq	$0x0, -0xb8(%rbp)
               	je	<addr>
               	movl	$0x1, %esi
               	leaq	-0x1(%r12), %rcx
               	shlxq	%rcx, %rsi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	leaq	-0x1(%r12), %rcx
               	shlxq	%rcx, %rsi, %rcx
               	leaq	-0x1(%rcx), %rsi
               	cmpq	%rdi, %rdx
               	jge	<addr>
               	movl	%r9d, %r8d
               	imull	%r15d, %r8d
               	xorl	%edx, %edx
               	cmpl	%r9d, %edx
               	jge	<addr>
               	leal	(%r8,%rdx), %ecx
               	movslq	%ecx, %rsi
               	movl	%edx, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rdi, %rcx
               	movb	%cl, (%rbx,%rsi)
               	incl	%edx
               	cmpl	%r9d, %edx
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rsi, %rdx
               	movq	%rdx, %rdi
               	cmovgq	%rsi, %rdi
               	jmp	<addr>
               	movl	$0x1, %ecx
               	shlxq	%r12, %rcx, %rcx
               	leaq	-0x1(%rcx), %rsi
               	xorl	%edi, %edi
               	jmp	<addr>
               	incl	%r15d
               	movl	%r13d, %ecx
               	shll	%ecx
               	cmpl	%ecx, %r15d
               	jl	<addr>
               	addq	$0x1, -0xd0(%rbp)
               	movq	-0xd0(%rbp), %rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	leaq	%cs:0x3c0(%rsp), %rcx
               	movq	-0xd8(%rbp), %rax
               	shlq	$0x5, %rax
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
               	addq	$0x1, -0xd8(%rbp)
               	movq	-0xd8(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0xe0(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xc8(%rbp)
               	leaq	-0xa0(%rbp), %r10
               	movq	%r10, -0xb0(%rbp)
               	leaq	-0x80(%rbp), %r10
               	movq	%r10, -0xb8(%rbp)
               	vmovups	-0xa0(%rbp), %ymm2
               	vmovups	-0x80(%rbp), %ymm1
               	vpunpcklbw	%ymm1, %ymm2, %ymm0 # ymm0 = ymm2[0],ymm1[0],ymm2[1],ymm1[1],ymm2[2],ymm1[2],ymm2[3],ymm1[3],ymm2[4],ymm1[4],ymm2[5],ymm1[5],ymm2[6],ymm1[6],ymm2[7],ymm1[7],ymm2[16],ymm1[16],ymm2[17],ymm1[17],ymm2[18],ymm1[18],ymm2[19],ymm1[19],ymm2[20],ymm1[20],ymm2[21],ymm1[21],ymm2[22],ymm1[22],ymm2[23],ymm1[23]
               	vmovups	%ymm0, 0x440(%rsp)
               	vpunpcklwd	%ymm1, %ymm2, %ymm0 # ymm0 = ymm2[0],ymm1[0],ymm2[1],ymm1[1],ymm2[2],ymm1[2],ymm2[3],ymm1[3],ymm2[8],ymm1[8],ymm2[9],ymm1[9],ymm2[10],ymm1[10],ymm2[11],ymm1[11]
               	vmovups	%ymm0, 0x460(%rsp)
               	vpunpckhbw	%ymm1, %ymm2, %ymm0 # ymm0 = ymm2[8],ymm1[8],ymm2[9],ymm1[9],ymm2[10],ymm1[10],ymm2[11],ymm1[11],ymm2[12],ymm1[12],ymm2[13],ymm1[13],ymm2[14],ymm1[14],ymm2[15],ymm1[15],ymm2[24],ymm1[24],ymm2[25],ymm1[25],ymm2[26],ymm1[26],ymm2[27],ymm1[27],ymm2[28],ymm1[28],ymm2[29],ymm1[29],ymm2[30],ymm1[30],ymm2[31],ymm1[31]
               	vmovups	%ymm0, 0x480(%rsp)
               	vpunpckhwd	%ymm1, %ymm2, %ymm0 # ymm0 = ymm2[4],ymm1[4],ymm2[5],ymm1[5],ymm2[6],ymm1[6],ymm2[7],ymm1[7],ymm2[12],ymm1[12],ymm2[13],ymm1[13],ymm2[14],ymm1[14],ymm2[15],ymm1[15]
               	vmovups	%ymm0, 0x4a0(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0xc0(%rbp)
               	vzeroupper
               	movq	-0xc0(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jge	<addr>
               	movl	$0x2, %eax
               	movl	$0x1, %r8d
               	testb	$0x1, %cl
               	cmovneq	%rax, %r8
               	movl	$0x10, %eax
               	cltd
               	idivl	%r8d
               	movq	%rax, %r12
               	movq	%r12, %rsi
               	shrq	%rsi
               	xorl	%edx, %edx
               	movq	-0xc0(%rbp), %rcx
               	cmpl	$0x2, %ecx
               	movq	%rdx, %r13
               	cmovgeq	%rsi, %r13
               	leal	-0x1(%r8), %r9d
               	shrq	%r12
               	xorl	%r10d, %r10d
               	movq	%r10, -0xa8(%rbp)
               	movq	%r10, %rcx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	shlq	$0x4, %rcx
               	leaq	-0x40(%rbp), %rdx
               	leaq	(%rdx,%rcx), %r14
               	movq	-0xb0(%rbp), %rbx
               	addq	%rcx, %rbx
               	leaq	-0x40(%rbp), %rdx
               	leaq	(%rdx,%rcx), %rax
               	movq	-0xb8(%rbp), %r11
               	addq	%rcx, %r11
               	xorl	%r15d, %r15d
               	cmpl	%r12d, %r15d
               	jge	<addr>
               	movl	%r15d, %r10d
               	shll	%r10d
               	leal	(%r13,%r15), %edi
               	xorl	%esi, %esi
               	imull	%r8d, %edi
               	movq	%r9, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdi,%rdx), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%rbx,%rcx), %rcx
               	orq	%rcx, %rsi
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	imull	%r8d, %r10d
               	xorl	%edx, %edx
               	cmpl	%r8d, %edx
               	jge	<addr>
               	leal	(%r10,%rdx), %ecx
               	movslq	%ecx, %rdi
               	movl	%edx, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rsi, %rcx
               	movb	%cl, (%r14,%rdi)
               	incl	%edx
               	cmpl	%r8d, %edx
               	jl	<addr>
               	movl	%r15d, %ecx
               	shll	%ecx
               	leal	0x1(%rcx), %r10d
               	leal	(%r13,%r15), %edi
               	xorl	%esi, %esi
               	imull	%r8d, %edi
               	movq	%r9, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdi,%rdx), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%r11,%rcx), %rcx
               	orq	%rcx, %rsi
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	imull	%r8d, %r10d
               	xorl	%edx, %edx
               	cmpl	%r8d, %edx
               	jge	<addr>
               	leal	(%r10,%rdx), %ecx
               	movslq	%ecx, %rdi
               	movl	%edx, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rsi, %rcx
               	movb	%cl, (%rax,%rdi)
               	incl	%edx
               	cmpl	%r8d, %edx
               	jl	<addr>
               	incl	%r15d
               	cmpl	%r12d, %r15d
               	jl	<addr>
               	addq	$0x1, -0xa8(%rbp)
               	movq	-0xa8(%rbp), %rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	leaq	0x440(%rsp), %rcx
               	movq	-0xc0(%rbp), %rax
               	shlq	$0x5, %rax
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
               	addq	$0x1, -0xc0(%rbp)
               	movq	-0xc0(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x80, %eax
               	jmp	<addr>
               	movl	$0x40, %eax
               	jmp	<addr>
               	movl	$0x20, %eax
               	jmp	<addr>
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	xorl	%r8d, %r8d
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
               	jne	<addr>
               	leaq	%cs:-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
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
               	jne	<addr>
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x4, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x120(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	movl	$0x1, %r8d
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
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
               	jne	<addr>
               	leaq	%cs:-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	movl	$0x1, %r8d
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x160(%rbp), %ymm14
               	vmovups	%ymm14, -0x20(%rbp)
               	vzeroupper
               	leaq	-0x20(%rbp), %rdi
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x8, %eax
               	jmp	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	-0xc8(%rbp), %rax
               	leaq	-0x1a0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
