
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

<check_compares>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x48, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0xa0, %rsp
               	andq	$-0x20, %rsp
               	movq	%rdi, %rbx
               	movq	%rsi, %r14
               	vmovups	(%rbx), %ymm0
               	vmovups	(%r14), %ymm1
               	vpcmpgtb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
               	vpcmpgtw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x20(%rsp)
               	vpcmpgtd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x40(%rsp)
               	vpcmpgtq	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	xorl	%r13d, %r13d
               	vzeroupper
               	movl	$0x1, %eax
               	shlxq	%r13, %rax, %rax
               	movq	%rax, %r9
               	xorl	%r11d, %r11d
               	leal	-0x1(%r9), %r8d
               	movl	%r9d, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r15
               	movslq	%eax, %r12
               	movl	$0x20, %eax
               	cltd
               	idivl	%r9d
               	cmpl	%eax, %r11d
               	jge	<addr>
               	xorl	%eax, %eax
               	movl	%r9d, %edx
               	imull	%r11d, %edx
               	movq	%r8, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%rdx,%rcx), %edi
               	movslq	%edi, %rdi
               	movzbq	(%rbx,%rdi), %rdi
               	orq	%rdi, %rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	cmpl	$0x8, %r9d
               	jge	<addr>
               	shrxq	%r15, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	shlxq	%r12, %rcx, %rcx
               	orq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movl	%r9d, %edi
               	imull	%r11d, %edi
               	movq	%r8, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%rdi,%rdx), %r10d
               	movslq	%r10d, %r10
               	movzbq	(%r14,%r10), %r10
               	orq	%r10, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	nop
               	cmpl	$0x8, %r9d
               	jge	<addr>
               	shrxq	%r15, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	movq	$-0x1, %rdx
               	shlxq	%r12, %rdx, %rdx
               	orq	%rdx, %rcx
               	movq	$-0x1, %rdx
               	xorl	%edi, %edi
               	cmpq	%rcx, %rax
               	cmovleq	%rdi, %rdx
               	movl	%r9d, %ecx
               	imull	%r11d, %ecx
               	xorl	%eax, %eax
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leal	(%rcx,%rax), %edi
               	movslq	%edi, %rdi
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rdx, %r10
               	movb	%r10b, -0x40(%rbp,%rdi)
               	incl	%eax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incl	%r11d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r9d
               	cmpl	%eax, %r11d
               	jl	<addr>
               	leaq	(%rsp), %rax
               	movq	%r13, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x80(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r13
               	nopl	(%rax)
               	cmpl	$0x4, %r13d
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	-0x70(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x20, %eax
               	leaq	-0x70(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<check_packs>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x78, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0xa0, %rsp
               	andq	$-0x20, %rsp
               	movq	%rdi, -0x48(%rbp)
               	movq	%rsi, -0x50(%rbp)
               	movq	%rdi, %r10
               	vmovups	(%r10), %ymm2
               	movq	-0x50(%rbp), %r10
               	vmovups	(%r10), %ymm1
               	vpacksswb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vpackssdw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	vpackuswb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vpackusdw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0x68(%rbp)
               	vzeroupper
               	movq	-0x68(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jge	<addr>
               	movl	$0x4, %edx
               	movl	$0x2, %eax
               	testb	$0x1, %cl
               	movq	%rax, %r12
               	cmovneq	%rdx, %r12
               	movq	-0x68(%rbp), %rdi
               	cmpl	$0x2, %edi
               	setl	%dil
               	movzbq	%dil, %rdi
               	movl	$0x10, %eax
               	cltd
               	idivl	%r12d
               	movq	%rax, %r13
               	xorl	%r10d, %r10d
               	movq	%r10, -0x58(%rbp)
               	leal	-0x1(%r12), %r14d
               	movq	%r12, %r11
               	shrq	%r11
               	movq	%r11, %r10
               	shlq	$0x3, %r10
               	movq	%r10, -0x60(%rbp)
               	movq	%r10, %rsi
               	decq	%rsi
               	xorl	%r15d, %r15d
               	movq	-0x58(%rbp), %rax
               	shlq	$0x4, %rax
               	leaq	-0x40(%rbp), %rcx
               	leaq	(%rcx,%rax), %rbx
               	movl	%r13d, %ecx
               	shll	%ecx
               	cmpl	%ecx, %r15d
               	jge	<addr>
               	cmpl	%r13d, %r15d
               	movq	-0x48(%rbp), %r10
               	movq	-0x50(%rbp), %r9
               	movq	%r9, %rcx
               	cmovlq	%r10, %rcx
               	leaq	(%rcx,%rax), %r10
               	pushq	%rax
               	movl	%r15d, %eax
               	cltd
               	idivl	%r13d
               	popq	%rax
               	movq	%rdx, %r9
               	xorl	%edx, %edx
               	imull	%r12d, %r9d
               	movq	%r14, %r8
               	testl	%r8d, %r8d
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leal	(%r9,%r8), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%r10,%rcx), %rcx
               	orq	%rcx, %rdx
               	decl	%r8d
               	testl	%r8d, %r8d
               	jge	<addr>
               	movq	%r12, %r8
               	shlq	$0x3, %r8
               	leaq	-0x1(%r8), %rcx
               	shrxq	%rcx, %rdx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	shlxq	%r8, %rcx, %rcx
               	orq	%rcx, %rdx
               	testq	%rdi, %rdi
               	je	<addr>
               	movl	$0x1, %ecx
               	shlxq	%rsi, %rcx, %rcx
               	movq	%rcx, %r9
               	negq	%r9
               	movl	$0x1, %ecx
               	shlxq	%rsi, %rcx, %rcx
               	decq	%rcx
               	cmpq	%r9, %rdx
               	jge	<addr>
               	movl	%r11d, %r10d
               	imull	%r15d, %r10d
               	xorl	%edx, %edx
               	cmpl	%r11d, %edx
               	jge	<addr>
               	leal	(%r10,%rdx), %ecx
               	movslq	%ecx, %r8
               	movl	%edx, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %r9, %rcx
               	movb	%cl, (%rbx,%r8)
               	incl	%edx
               	cmpl	%r11d, %edx
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rcx, %rdx
               	movq	%rdx, %r9
               	cmovgq	%rcx, %r9
               	jmp	<addr>
               	xorl	%r9d, %r9d
               	movl	$0x1, %ecx
               	movq	-0x60(%rbp), %r10
               	shlxq	%r10, %rcx, %rcx
               	decq	%rcx
               	jmp	<addr>
               	incl	%r15d
               	movl	%r13d, %ecx
               	shll	%ecx
               	cmpl	%ecx, %r15d
               	jl	<addr>
               	addq	$0x1, -0x58(%rbp)
               	movq	-0x58(%rbp), %rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	leaq	(%rsp), %rcx
               	movq	-0x68(%rbp), %rax
               	shlq	$0x5, %rax
               	addq	%rax, %rcx
               	leaq	0x80(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	addq	$0x1, -0x68(%rbp)
               	movq	-0x68(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	-0xa0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x40, %eax
               	leaq	-0xa0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<check_unpacks>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x68, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0xa0, %rsp
               	andq	$-0x20, %rsp
               	vmovups	(%rdi), %ymm0
               	vmovups	(%rsi), %ymm1
               	vpunpcklbw	%ymm1, %ymm0, %ymm2 # ymm2 = ymm0[0],ymm1[0],ymm0[1],ymm1[1],ymm0[2],ymm1[2],ymm0[3],ymm1[3],ymm0[4],ymm1[4],ymm0[5],ymm1[5],ymm0[6],ymm1[6],ymm0[7],ymm1[7],ymm0[16],ymm1[16],ymm0[17],ymm1[17],ymm0[18],ymm1[18],ymm0[19],ymm1[19],ymm0[20],ymm1[20],ymm0[21],ymm1[21],ymm0[22],ymm1[22],ymm0[23],ymm1[23]
               	vmovups	%ymm2, (%rsp)
               	vpunpcklwd	%ymm1, %ymm0, %ymm2 # ymm2 = ymm0[0],ymm1[0],ymm0[1],ymm1[1],ymm0[2],ymm1[2],ymm0[3],ymm1[3],ymm0[8],ymm1[8],ymm0[9],ymm1[9],ymm0[10],ymm1[10],ymm0[11],ymm1[11]
               	vmovups	%ymm2, 0x20(%rsp)
               	vpunpckhbw	%ymm1, %ymm0, %ymm2 # ymm2 = ymm0[8],ymm1[8],ymm0[9],ymm1[9],ymm0[10],ymm1[10],ymm0[11],ymm1[11],ymm0[12],ymm1[12],ymm0[13],ymm1[13],ymm0[14],ymm1[14],ymm0[15],ymm1[15],ymm0[24],ymm1[24],ymm0[25],ymm1[25],ymm0[26],ymm1[26],ymm0[27],ymm1[27],ymm0[28],ymm1[28],ymm0[29],ymm1[29],ymm0[30],ymm1[30],ymm0[31],ymm1[31]
               	vmovups	%ymm2, 0x40(%rsp)
               	vpunpckhwd	%ymm1, %ymm0, %ymm0 # ymm0 = ymm0[4],ymm1[4],ymm0[5],ymm1[5],ymm0[6],ymm1[6],ymm0[7],ymm1[7],ymm0[12],ymm1[12],ymm0[13],ymm1[13],ymm0[14],ymm1[14],ymm0[15],ymm1[15]
               	vmovups	%ymm0, 0x60(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0x60(%rbp)
               	movq	%rdi, -0x50(%rbp)
               	movq	%rsi, -0x58(%rbp)
               	vzeroupper
               	movq	-0x60(%rbp), %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	$0x2, %esi
               	movl	$0x1, %ecx
               	testb	$0x1, %al
               	cmoveq	%rcx, %rsi
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	movq	%rax, %r12
               	movq	%r12, %r13
               	shrq	%r13
               	xorl	%eax, %eax
               	movq	-0x60(%rbp), %rcx
               	cmpl	$0x2, %ecx
               	cmovlq	%rax, %r13
               	xorl	%r10d, %r10d
               	movq	%r10, -0x48(%rbp)
               	leal	-0x1(%rsi), %edi
               	shrq	%r12
               	xorl	%r15d, %r15d
               	movq	-0x48(%rbp), %rcx
               	shlq	$0x4, %rcx
               	leaq	-0x40(%rbp), %rax
               	leaq	(%rax,%rcx), %r10
               	movq	-0x50(%rbp), %r11
               	addq	%rcx, %r11
               	leaq	-0x40(%rbp), %rax
               	addq	%rcx, %rax
               	movq	-0x58(%rbp), %rbx
               	addq	%rcx, %rbx
               	cmpl	%r12d, %r15d
               	jge	<addr>
               	movl	%r15d, %r9d
               	shll	%r9d
               	leal	(%r13,%r15), %r8d
               	xorl	%edx, %edx
               	imull	%esi, %r8d
               	movq	%rdi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leal	(%r8,%rcx), %r14d
               	movslq	%r14d, %r14
               	movzbq	(%r11,%r14), %r14
               	orq	%r14, %rdx
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	imull	%esi, %r9d
               	xorl	%ecx, %ecx
               	cmpl	%esi, %ecx
               	jge	<addr>
               	leal	(%r9,%rcx), %r8d
               	movslq	%r8d, %r8
               	movl	%ecx, %r14d
               	shll	$0x3, %r14d
               	movslq	%r14d, %r14
               	shrxq	%r14, %rdx, %r14
               	movb	%r14b, (%r10,%r8)
               	incl	%ecx
               	cmpl	%esi, %ecx
               	jl	<addr>
               	movl	%r15d, %ecx
               	shll	%ecx
               	leal	0x1(%rcx), %r9d
               	leal	(%r13,%r15), %r8d
               	xorl	%edx, %edx
               	imull	%esi, %r8d
               	movq	%rdi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leal	(%r8,%rcx), %r14d
               	movslq	%r14d, %r14
               	movzbq	(%rbx,%r14), %r14
               	orq	%r14, %rdx
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	imull	%esi, %r9d
               	xorl	%ecx, %ecx
               	cmpl	%esi, %ecx
               	jge	<addr>
               	leal	(%r9,%rcx), %r8d
               	movslq	%r8d, %r8
               	movl	%ecx, %r14d
               	shll	$0x3, %r14d
               	movslq	%r14d, %r14
               	shrxq	%r14, %rdx, %r14
               	movb	%r14b, (%rax,%r8)
               	incl	%ecx
               	cmpl	%esi, %ecx
               	jl	<addr>
               	incl	%r15d
               	cmpl	%r12d, %r15d
               	jl	<addr>
               	addq	$0x1, -0x48(%rbp)
               	movq	-0x48(%rbp), %rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	leaq	(%rsp), %rax
               	movq	-0x60(%rbp), %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x80(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	addq	$0x1, %cs:-0x60(%rbp)
               	movq	%cs:-0x60(%rbp), %rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	-0x90(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
               	movl	$0x80, %eax
               	leaq	-0x90(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xc8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x3e0, %rsp            # imm = 0x3E0
               	andq	$-0x20, %rsp
               	xorl	%r10d, %r10d
               	movq	%r10, -0xc0(%rbp)
               	movq	-0xc0(%rbp), %r11
               	movq	%r11, -0xb8(%rbp)
               	jmp	<addr>
               	movq	-0xb8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xb8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0xb8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xb8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0xb8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xb8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	%cs:-0xb8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xb8(%rbp)
               	addq	$0x1, -0xc0(%rbp)
               	movq	-0xc0(%rbp), %rax
               	cmpl	$0x12c, %eax            # imm = 0x12C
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
               	movq	-0xc0(%rbp), %rax
               	imulq	$0x33333334, %rax, %rcx # imm = 0x33333334
               	shrq	$0x20, %rcx
               	leal	(%rcx,%rcx,4), %ecx
               	subl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	-0x80(%rbp), %rax
               	addq	$0x8, %rax
               	leaq	-0xa0(%rbp), %rcx
               	addq	$0x8, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	vzeroupper
               	vmovups	-0xa0(%rbp), %ymm0
               	vmovups	-0x80(%rbp), %ymm1
               	vpaddsb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
               	vpaddsw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x20(%rsp)
               	vpaddusb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x40(%rsp)
               	vpaddusw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x60(%rsp)
               	vpsubsb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x80(%rsp)
               	vpsubsw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0xa0(%rsp)
               	vpsubusb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0xc0(%rsp)
               	vpsubusw	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0xe0(%rsp)
               	xorl	%r13d, %r13d
               	vzeroupper
               	movl	$0x2, %edi
               	movl	$0x1, %eax
               	testb	$0x1, %r13b
               	cmoveq	%rax, %rdi
               	movl	%r13d, %r15d
               	andl	$0x2, %r15d
               	leal	-0x1(%rdi), %esi
               	movq	%rdi, %rax
               	shlq	$0x3, %rax
               	leaq	-0x1(%rax), %r12
               	movl	$0x1, %ecx
               	shlxq	%r12, %rcx, %rcx
               	movq	%rcx, %r10
               	negq	%r10
               	movq	%r10, -0xb0(%rbp)
               	movq	%rax, -0xa8(%rbp)
               	xorl	%r11d, %r11d
               	movl	$0x20, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %r11d
               	jge	<addr>
               	xorl	%eax, %eax
               	movl	%edi, %edx
               	imull	%r11d, %edx
               	movq	%rsi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%rdx,%rcx), %r8d
               	movslq	%r8d, %r8
               	movzbq	-0xa0(%rbp,%r8), %r8
               	orq	%r8, %rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	testl	%r15d, %r15d
               	jne	<addr>
               	shrxq	%r12, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	movq	-0xa8(%rbp), %r10
               	shlxq	%r10, %rcx, %rcx
               	orq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movl	%edi, %r8d
               	imull	%r11d, %r8d
               	movq	%rsi, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%r8,%rdx), %r9d
               	movslq	%r9d, %r9
               	movzbq	-0x80(%rbp,%r9), %r9
               	orq	%r9, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	testl	%r15d, %r15d
               	jne	<addr>
               	shrxq	%r12, %rcx, %rdx
               	nopl	(%rax)
               	testb	$0x1, %dl
               	je	<addr>
               	movq	$-0x1, %rdx
               	movq	-0xa8(%rbp), %r10
               	shlxq	%r10, %rdx, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %r8
               	subq	%rcx, %r8
               	addq	%rcx, %rax
               	cmpl	$0x4, %r13d
               	cmovlq	%rax, %r8
               	testl	%r15d, %r15d
               	jne	<addr>
               	movl	$0x1, %eax
               	shlxq	%r12, %rax, %rax
               	decq	%rax
               	movq	-0xb0(%rbp), %rcx
               	cmpq	%rcx, %r8
               	jge	<addr>
               	movl	%edi, %r8d
               	imull	%r11d, %r8d
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leal	(%r8,%rax), %r9d
               	movslq	%r9d, %r9
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rcx, %r10
               	movb	%r10b, -0x40(%rbp,%r9)
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rax, %r8
               	movq	%r8, %rcx
               	cmovgq	%rax, %rcx
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %eax
               	movq	-0xa8(%rbp), %r10
               	shlxq	%r10, %rax, %rax
               	decq	%rax
               	jmp	<addr>
               	incl	%r11d
               	movl	$0x20, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %r11d
               	jl	<addr>
               	leaq	(%rsp), %rax
               	movq	%r13, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x180(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	nopw	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r13
               	cmpl	$0x8, %r13d
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0xb8(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xb0(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0xb0(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xb0(%rbp)
               	vmovups	-0xa0(%rbp), %ymm0
               	vmovups	-0x80(%rbp), %ymm1
               	vpminsb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
               	vpmaxsb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x20(%rsp)
               	vpminsw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x40(%rsp)
               	vpmaxsw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x60(%rsp)
               	vpminsd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x80(%rsp)
               	vpmaxsd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0xa0(%rsp)
               	vpminub	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0xc0(%rsp)
               	vpmaxub	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0xe0(%rsp)
               	vpminuw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x100(%rsp)
               	vpmaxuw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x120(%rsp)
               	vpminud	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x140(%rsp)
               	vpmaxud	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x160(%rsp)
               	xorl	%r13d, %r13d
               	vzeroupper
               	movl	$0x1, %edx
               	movq	%r13, %rax
               	shrq	%rax
               	imulq	$0x55555556, %rax, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlxq	%rax, %rdx, %rax
               	movq	%rax, %rdi
               	cmpl	$0x6, %r13d
               	setl	%r15b
               	movzbq	%r15b, %r15
               	leal	-0x1(%rdi), %esi
               	movl	%edi, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r12
               	movq	%rax, -0xa8(%rbp)
               	xorl	%r11d, %r11d
               	movl	$0x20, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %r11d
               	jge	<addr>
               	xorl	%eax, %eax
               	movl	%edi, %edx
               	imull	%r11d, %edx
               	movq	%rsi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leal	(%rdx,%rcx), %r8d
               	movslq	%r8d, %r8
               	movzbq	-0xa0(%rbp,%r8), %r8
               	orq	%r8, %rax
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	testq	%r15, %r15
               	je	<addr>
               	nop
               	cmpl	$0x8, %edi
               	jge	<addr>
               	shrxq	%r12, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	movq	-0xa8(%rbp), %rdx
               	movslq	%edx, %rdx
               	shlxq	%rdx, %rcx, %rcx
               	orq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movl	%edi, %r8d
               	imull	%r11d, %r8d
               	movq	%rsi, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%r8,%rdx), %r9d
               	movslq	%r9d, %r9
               	movzbq	-0x80(%rbp,%r9), %r9
               	orq	%r9, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	testq	%r15, %r15
               	je	<addr>
               	cmpl	$0x8, %edi
               	jge	<addr>
               	shrxq	%r12, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	movq	$-0x1, %rdx
               	movq	-0xa8(%rbp), %r8
               	movslq	%r8d, %r8
               	shlxq	%r8, %rdx, %rdx
               	orq	%rdx, %rcx
               	cmpq	%rcx, %rax
               	setl	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rcx, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	testq	%r15, %r15
               	cmoveq	%rdx, %r8
               	testl	%r8d, %r8d
               	sete	%r9b
               	movzbq	%r9b, %r9
               	testb	$0x1, %r13b
               	cmoveq	%r8, %r9
               	testq	%r9, %r9
               	cmovneq	%rax, %rcx
               	movl	%edi, %r8d
               	imull	%r11d, %r8d
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leal	(%r8,%rax), %r9d
               	movslq	%r9d, %r9
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rcx, %r10
               	movb	%r10b, -0x40(%rbp,%r9)
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	incl	%r11d
               	movl	$0x20, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %r11d
               	jl	<addr>
               	leaq	(%rsp), %rax
               	movq	%r13, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x1a0(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	nopw	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%r13
               	cmpl	$0xc, %r13d
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0xb0(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, -0xa8(%rbp)
               	vmovups	-0xa0(%rbp), %ymm0
               	vmovups	-0x80(%rbp), %ymm1
               	vpabsb	%ymm0, %ymm2
               	vmovups	%ymm2, 0x1c0(%rsp)
               	vpabsw	%ymm0, %ymm2
               	vmovups	%ymm2, 0x1e0(%rsp)
               	vpabsd	%ymm0, %ymm2
               	vmovups	%ymm2, 0x200(%rsp)
               	vpsignb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
               	vpsignw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x20(%rsp)
               	vpsignd	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	xorl	%r12d, %r12d
               	vzeroupper
               	movl	$0x1, %eax
               	shlxq	%r12, %rax, %rax
               	movq	%rax, %rsi
               	leal	-0x1(%rsi), %edi
               	xorl	%r13d, %r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %r13d
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movl	%esi, %edx
               	imull	%r13d, %edx
               	movq	%rdi, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%rdx,%rax), %r8d
               	movslq	%r8d, %r8
               	movzbq	-0xa0(%rbp,%r8), %r8
               	orq	%r8, %rcx
               	decl	%eax
               	testl	%eax, %eax
               	jge	<addr>
               	cmpl	$0x8, %esi
               	jge	<addr>
               	movl	%esi, %edx
               	shll	$0x3, %edx
               	leal	-0x1(%rdx), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	movslq	%edx, %rdx
               	shlxq	%rdx, %rax, %rax
               	orq	%rax, %rcx
               	xorl	%edx, %edx
               	movl	%esi, %r8d
               	imull	%r13d, %r8d
               	movq	%rdi, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leal	(%r8,%rax), %r9d
               	movslq	%r9d, %r9
               	movzbq	-0x80(%rbp,%r9), %r9
               	orq	%r9, %rdx
               	decl	%eax
               	testl	%eax, %eax
               	jge	<addr>
               	cmpl	$0x8, %esi
               	jge	<addr>
               	movl	%esi, %r8d
               	shll	$0x3, %r8d
               	leal	-0x1(%r8), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rdx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	movslq	%r8d, %r8
               	shlxq	%r8, %rax, %rax
               	orq	%rax, %rdx
               	movq	%rcx, %r10
               	negq	%r10
               	testq	%rcx, %rcx
               	cmovgeq	%rcx, %r10
               	movl	%esi, %r8d
               	imull	%r13d, %r8d
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	(%r8,%rax), %r11d
               	movslq	%r11d, %r11
               	movl	%eax, %r15d
               	shll	$0x3, %r15d
               	movslq	%r15d, %r15
               	shrxq	%r15, %r10, %r15
               	movb	%r15b, -0x60(%rbp,%r11)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	negq	%rcx
               	movl	%esi, %edx
               	imull	%r13d, %edx
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leal	(%rdx,%rax), %r9d
               	movslq	%r9d, %r9
               	movl	%eax, %r10d
               	shll	$0x3, %r10d
               	movslq	%r10d, %r10
               	shrxq	%r10, %rcx, %r10
               	movb	%r10b, -0x40(%rbp,%r9)
               	incl	%eax
               	cmpl	%esi, %eax
               	jl	<addr>
               	jmp	<addr>
               	xorl	%eax, %eax
               	testq	%rdx, %rdx
               	cmoveq	%rax, %rcx
               	jmp	<addr>
               	incl	%r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %r13d
               	jl	<addr>
               	leaq	0x1c0(%rsp), %rax
               	movq	%r12, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x220(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x60(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	(%rsp), %rax
               	movq	%r12, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x240(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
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
               	movq	%r10, -0xb8(%rbp)
               	vmovups	-0xa0(%rbp), %ymm0
               	vmovups	-0x80(%rbp), %ymm1
               	vphaddw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x260(%rsp)
               	vphaddd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x280(%rsp)
               	vphsubw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x2a0(%rsp)
               	vphsubd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x2c0(%rsp)
               	vphaddsw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x2e0(%rsp)
               	vphsubsw	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x300(%rsp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x40(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	leaq	0x260(%rsp), %rcx
               	leaq	0x320(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	jmp	<addr>
               	leaq	%cs:-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	leaq	0x260(%rsp), %rax
               	leaq	0x20(%rax), %rcx
               	leaq	0x340(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	leaq	%cs:0x260(%rsp), %rax
               	leaq	0x40(%rax), %rcx
               	leaq	0x360(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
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
               	callq	<addr>
               	leaq	0x260(%rsp), %rax
               	leaq	0x60(%rax), %rcx
               	leaq	0x380(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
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
               	callq	<addr>
               	leaq	0x260(%rsp), %rax
               	leaq	0x80(%rax), %rcx
               	leaq	0x3a0(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	nopw	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	movl	$0x1, %r8d
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	leaq	0x260(%rsp), %rax
               	leaq	0xa0(%rax), %rcx
               	leaq	0x3c0(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	vzeroupper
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
               	movq	-0xb8(%rbp), %rax
               	leaq	-0xf0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
