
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
               	pushq	%r12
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
               	nopw	(%rax,%rax)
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
               	nopl	(%rax,%rax)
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
               	nop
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
               	leaq	(%rbx,%rax), %r12
               	movzbq	(%rsi,%r12), %r12
               	orq	%r12, %r8
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	leaq	(%rdx,%r8), %rax
               	leaq	0x1(%rax), %r8
               	shrq	%r8
               	movq	%r9, %rbx
               	shlq	%rbx
               	xorl	%eax, %eax
               	leaq	(%rbx,%rax), %r12
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %r8, %rdx
               	andq	$0xff, %rdx
               	movb	%dl, 0x70(%rsp,%r12)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	movq	%r10, %r11
               	sarq	$0x10, %r11
               	movq	%r9, %rbx
               	shlq	%rbx
               	xorl	%eax, %eax
               	leaq	(%rbx,%rax), %r12
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %r11, %rdx
               	andq	$0xff, %rdx
               	movb	%dl, 0x90(%rsp,%r12)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x2, %eax
               	jl	<addr>
               	shrq	$0x10, %rcx
               	movq	%r9, %r11
               	shlq	%r11
               	xorl	%eax, %eax
               	leaq	(%r11,%rax), %rbx
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	shrxq	%rdx, %rcx, %rdx
               	andq	$0xff, %rdx
               	movb	%dl, 0xb0(%rsp,%rbx)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	movq	%r10, %rax
               	sarq	$0xe, %rax
               	leaq	0x1(%rax), %rdx
               	sarq	%rdx
               	movq	%r9, %r11
               	shlq	%r11
               	xorl	%eax, %eax
               	leaq	(%r11,%rax), %rbx
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andq	$0xff, %rcx
               	movb	%cl, 0xd0(%rsp,%rbx)
               	incq	%rax
               	cmpl	$0x2, %eax
               	jl	<addr>
               	movq	%r9, %r8
               	shlq	%r8
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %r11
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	shrxq	%rcx, %r10, %rcx
               	andq	$0xff, %rcx
               	movb	%cl, 0xf0(%rsp,%r11)
               	incq	%rax
               	nopl	(%rax)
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
               	nopl	(%rax)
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
               	andq	$0xff, %rcx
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
               	nopl	(%rax)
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
               	andq	$0xff, %rcx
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
               	andq	$0xff, %rcx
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
               	nopl	(%rax)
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
               	andq	$0xff, %rcx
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
               	leaq	0x130(%rsp), %rdi
               	leaq	0x110(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r12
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
               	movq	%rdx, %r13
               	movq	%rsi, 0x50(%rsp)
               	movl	$0x8, %eax
               	cltd
               	idivl	%r13d
               	movq	%rax, %rsi
               	xorl	%r9d, %r9d
               	leaq	-0x1(%r13), %rbx
               	movq	%r13, %rax
               	shlq	$0x3, %rax
               	leaq	-0x1(%rax), %rcx
               	movslq	%ecx, %rbp
               	movslq	%eax, %r8
               	xorl	%r15d, %r15d
               	movq	%r9, %rdi
               	shlq	$0x4, %rdi
               	movq	0x38(%rsp), %r14
               	addq	%rdi, %r14
               	movq	%rsi, %rax
               	shlq	%rax
               	cmpl	%eax, %r15d
               	jge	<addr>
               	cmpl	%esi, %r15d
               	movq	0x58(%rsp), %r10
               	movq	0x50(%rsp), %r11
               	movq	%r11, %rax
               	cmovlq	%r10, %rax
               	leaq	(%rax,%rdi), %r12
               	movl	%r15d, %eax
               	cltd
               	idivl	%esi
               	shlq	%rdx
               	xorl	%r10d, %r10d
               	movq	%r13, %rax
               	imulq	%rdx, %rax
               	movq	%rbx, %r11
               	nopl	(%rax)
               	testl	%r11d, %r11d
               	jl	<addr>
               	shlq	$0x8, %r10
               	leaq	(%rax,%r11), %rcx
               	movslq	%ecx, %rcx
               	movzbq	(%r12,%rcx), %rcx
               	orq	%rcx, %r10
               	decq	%r11
               	nopl	(%rax,%rax)
               	testl	%r11d, %r11d
               	jge	<addr>
               	shrxq	%rbp, %r10, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%r8, %rax, %rax
               	orq	%rax, %r10
               	incq	%rdx
               	xorl	%r11d, %r11d
               	imulq	%r13, %rdx
               	movq	%rbx, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %r11
               	leaq	(%rdx,%rax), %rcx
               	movslq	%ecx, %rcx
               	movzbq	(%r12,%rcx), %rcx
               	orq	%rcx, %r11
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	shrxq	%rbp, %r11, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%r8, %rax, %rax
               	orq	%rax, %r11
               	movq	%r10, %rax
               	subq	%r11, %rax
               	leaq	(%r10,%r11), %rcx
               	movq	0x48(%rsp), %r10
               	testl	%r10d, %r10d
               	cmoveq	%rcx, %rax
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x0, 0x40(%rsp)
               	je	<addr>
               	movl	$0x1, %ecx
               	shlxq	%rbp, %rcx, %rcx
               	movq	%rcx, %rdx
               	negq	%rdx
               	movl	$0x1, %ecx
               	shlxq	%rbp, %rcx, %rcx
               	decq	%rcx
               	cmpq	%rdx, %rax
               	jge	<addr>
               	movq	%rdx, %rax
               	movq	%r13, %rdx
               	imulq	%r15, %rdx
               	xorl	%r10d, %r10d
               	cmpl	%r13d, %r10d
               	jge	<addr>
               	leaq	(%rdx,%r10), %r11
               	movslq	%r11d, %rcx
               	movq	%r10, %r11
               	shlq	$0x3, %r11
               	movslq	%r11d, %r11
               	shrxq	%r11, %rax, %r11
               	andq	$0xff, %r11
               	movb	%r11b, (%r14,%rcx)
               	incq	%r10
               	nop
               	cmpl	%r13d, %r10d
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rcx, %rax
               	cmovgq	%rcx, %rax
               	jmp	<addr>
               	incq	%r15
               	movq	%rsi, %rax
               	shlq	%rax
               	nopl	(%rax)
               	cmpl	%eax, %r15d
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
               	movq	%rsi, %r12
               	vmovups	(%rbx), %ymm0
               	vmovups	(%r12), %ymm1
               	vpcmpgtb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
               	vpcmpgtw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x20(%rsp)
               	vpcmpgtd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x40(%rsp)
               	vpcmpgtq	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	xorl	%r14d, %r14d
               	movl	$0x1, %eax
               	shlxq	%r14, %rax, %r9
               	xorl	%r11d, %r11d
               	leaq	-0x1(%r9), %r8
               	movq	%r9, %rax
               	shlq	$0x3, %rax
               	leaq	-0x1(%rax), %rcx
               	movslq	%ecx, %r13
               	movslq	%eax, %r15
               	movl	$0x20, %eax
               	cltd
               	idivl	%r9d
               	cmpl	%eax, %r11d
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%r9, %rdx
               	imulq	%r11, %rdx
               	movq	%r8, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leaq	(%rdx,%rcx), %rdi
               	movslq	%edi, %rdi
               	movzbq	(%rbx,%rdi), %rdi
               	orq	%rdi, %rax
               	decq	%rcx
               	testl	%ecx, %ecx
               	jge	<addr>
               	cmpl	$0x8, %r9d
               	jge	<addr>
               	shrxq	%r13, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	shlxq	%r15, %rcx, %rcx
               	orq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movq	%r9, %rdi
               	imulq	%r11, %rdi
               	movq	%r8, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leaq	(%rdi,%rdx), %r10
               	movslq	%r10d, %r10
               	movzbq	(%r12,%r10), %r10
               	orq	%r10, %rcx
               	decq	%rdx
               	nopw	(%rax,%rax)
               	testl	%edx, %edx
               	jge	<addr>
               	cmpl	$0x8, %r9d
               	jge	<addr>
               	shrxq	%r13, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	movq	$-0x1, %rdx
               	shlxq	%r15, %rdx, %rdx
               	orq	%rdx, %rcx
               	movq	$-0x1, %rdi
               	xorl	%edx, %edx
               	cmpq	%rcx, %rax
               	cmovleq	%rdx, %rdi
               	movq	%r9, %rdx
               	imulq	%r11, %rdx
               	xorl	%eax, %eax
               	nopl	(%rax)
               	cmpl	%r9d, %eax
               	jge	<addr>
               	leaq	(%rdx,%rax), %rcx
               	movslq	%ecx, %r10
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rdi, %rcx
               	andq	$0xff, %rcx
               	movb	%cl, -0x40(%rbp,%r10)
               	incq	%rax
               	cmpl	%r9d, %eax
               	jl	<addr>
               	incq	%r11
               	movl	$0x20, %eax
               	cltd
               	idivl	%r9d
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r11d
               	jl	<addr>
               	leaq	(%rsp), %rax
               	movq	%r14, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x80(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	nop
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	incq	%r14
               	vzeroupper
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x4, %r14d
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
               	vzeroupper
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
               	subq	$0x68, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0xa0, %rsp
               	andq	$-0x20, %rsp
               	movq	%rdi, -0x48(%rbp)
               	movq	%rsi, -0x50(%rbp)
               	movq	-0x48(%rbp), %r10
               	vmovups	(%r10), %ymm0
               	movq	-0x50(%rbp), %r10
               	vmovups	(%r10), %ymm1
               	vpacksswb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
               	vpackssdw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x20(%rsp)
               	vpackuswb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x40(%rsp)
               	vpackusdw	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0x60(%rbp)
               	movq	%r10, %rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movl	$0x4, %r13d
               	movl	$0x2, %ecx
               	testb	$0x1, %al
               	cmoveq	%rcx, %r13
               	movq	-0x60(%rbp), %r14
               	cmpl	$0x2, %r14d
               	setl	%r14b
               	movzbq	%r14b, %r14
               	movl	$0x10, %eax
               	cltd
               	idivl	%r13d
               	movq	%rax, %r12
               	xorl	%r10d, %r10d
               	movq	%r10, -0x58(%rbp)
               	leaq	-0x1(%r13), %r10
               	movq	%r13, %r9
               	shrq	%r9
               	movq	%r9, %rdi
               	shlq	$0x3, %rdi
               	xorl	%ebx, %ebx
               	movq	-0x58(%rbp), %r15
               	shlq	$0x4, %r15
               	movq	%r12, %rax
               	shlq	%rax
               	cmpl	%eax, %ebx
               	jge	<addr>
               	cmpl	%r12d, %ebx
               	movq	-0x48(%rbp), %r11
               	movq	-0x50(%rbp), %r8
               	movq	%r8, %rax
               	cmovlq	%r11, %rax
               	leaq	(%rax,%r15), %r11
               	movl	%ebx, %eax
               	cltd
               	idivl	%r12d
               	xorl	%ecx, %ecx
               	imulq	%r13, %rdx
               	movq	%r10, %r8
               	testl	%r8d, %r8d
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%r8), %rax
               	movslq	%eax, %rax
               	movzbq	(%r11,%rax), %rax
               	orq	%rax, %rcx
               	decq	%r8
               	testl	%r8d, %r8d
               	jge	<addr>
               	movq	%r13, %rdx
               	shlq	$0x3, %rdx
               	leaq	-0x1(%rdx), %rax
               	shrxq	%rax, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%rdx, %rax, %rax
               	orq	%rax, %rcx
               	leaq	-0x40(%rbp), %rax
               	leaq	(%rax,%r15), %r11
               	nop
               	testq	%r14, %r14
               	je	<addr>
               	movl	$0x1, %eax
               	leaq	-0x1(%rdi), %rdx
               	shlxq	%rdx, %rax, %rax
               	movq	%rax, %r8
               	negq	%r8
               	nopl	(%rax)
               	testq	%r14, %r14
               	je	<addr>
               	movl	$0x1, %eax
               	leaq	-0x1(%rdi), %rdx
               	shlxq	%rdx, %rax, %rax
               	leaq	-0x1(%rax), %rdx
               	nopl	(%rax,%rax)
               	cmpq	%r8, %rcx
               	jge	<addr>
               	movq	%r9, %rax
               	imulq	%rbx, %rax
               	xorl	%ecx, %ecx
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leaq	(%rax,%rcx), %rdx
               	movslq	%edx, %rsi
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	movslq	%edx, %rdx
               	shrxq	%rdx, %r8, %rdx
               	andq	$0xff, %rdx
               	movb	%dl, (%r11,%rsi)
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rdx, %rcx
               	movq	%rcx, %r8
               	cmovgq	%rdx, %r8
               	jmp	<addr>
               	movl	$0x1, %eax
               	shlxq	%rdi, %rax, %rax
               	leaq	-0x1(%rax), %rdx
               	jmp	<addr>
               	xorl	%r8d, %r8d
               	jmp	<addr>
               	incq	%rbx
               	movq	%r12, %rax
               	shlq	%rax
               	cmpl	%eax, %ebx
               	jl	<addr>
               	addq	$0x1, -0x58(%rbp)
               	movq	-0x58(%rbp), %rax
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
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	addq	$0x1, -0x60(%rbp)
               	vzeroupper
               	movq	-0x60(%rbp), %rax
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
               	vzeroupper
               	movl	$0x40, %eax
               	leaq	-0x90(%rbp), %rsp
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
               	movq	%rax, %r15
               	movq	%r15, %r14
               	shrq	%r14
               	xorl	%eax, %eax
               	movq	-0x60(%rbp), %rcx
               	cmpl	$0x2, %ecx
               	cmovlq	%rax, %r14
               	xorl	%r10d, %r10d
               	movq	%r10, -0x48(%rbp)
               	leaq	-0x1(%rsi), %rdi
               	shrq	%r15
               	xorl	%r12d, %r12d
               	movq	-0x48(%rbp), %r13
               	shlq	$0x4, %r13
               	movq	-0x50(%rbp), %r10
               	addq	%r13, %r10
               	movq	-0x58(%rbp), %r11
               	addq	%r13, %r11
               	nopl	(%rax)
               	cmpl	%r15d, %r12d
               	jge	<addr>
               	leaq	-0x40(%rbp), %rax
               	addq	%r13, %rax
               	movq	%r12, %r9
               	shlq	%r9
               	leaq	(%r14,%r12), %r8
               	xorl	%edx, %edx
               	imulq	%rsi, %r8
               	movq	%rdi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leaq	(%r8,%rcx), %rbx
               	movslq	%ebx, %rbx
               	movzbq	(%r10,%rbx), %rbx
               	orq	%rbx, %rdx
               	decq	%rcx
               	nopl	(%rax)
               	testl	%ecx, %ecx
               	jge	<addr>
               	imulq	%rsi, %r9
               	xorl	%ecx, %ecx
               	cmpl	%esi, %ecx
               	jge	<addr>
               	leaq	(%r9,%rcx), %r8
               	movslq	%r8d, %rbx
               	movq	%rcx, %r8
               	shlq	$0x3, %r8
               	movslq	%r8d, %r8
               	shrxq	%r8, %rdx, %r8
               	andq	$0xff, %r8
               	movb	%r8b, (%rax,%rbx)
               	incq	%rcx
               	cmpl	%esi, %ecx
               	jl	<addr>
               	leaq	-0x40(%rbp), %rax
               	addq	%r13, %rax
               	movq	%r12, %rcx
               	shlq	%rcx
               	leaq	0x1(%rcx), %r9
               	leaq	(%r14,%r12), %r8
               	xorl	%edx, %edx
               	imulq	%rsi, %r8
               	movq	%rdi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leaq	(%r8,%rcx), %rbx
               	movslq	%ebx, %rbx
               	movzbq	(%r11,%rbx), %rbx
               	orq	%rbx, %rdx
               	decq	%rcx
               	testl	%ecx, %ecx
               	jge	<addr>
               	imulq	%rsi, %r9
               	xorl	%ecx, %ecx
               	nopl	(%rax,%rax)
               	cmpl	%esi, %ecx
               	jge	<addr>
               	leaq	(%r9,%rcx), %r8
               	movslq	%r8d, %rbx
               	movq	%rcx, %r8
               	shlq	$0x3, %r8
               	movslq	%r8d, %r8
               	shrxq	%r8, %rdx, %r8
               	andq	$0xff, %r8
               	movb	%r8b, (%rax,%rbx)
               	incq	%rcx
               	cmpl	%esi, %ecx
               	jl	<addr>
               	incq	%r12
               	cmpl	%r15d, %r12d
               	jl	<addr>
               	addq	$0x1, -0x48(%rbp)
               	nopl	(%rax)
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
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	addq	$0x1, -0x60(%rbp)
               	vzeroupper
               	movq	-0x60(%rbp), %rax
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
               	vzeroupper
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
               	orq	%rax, %r10
               	movq	%r10, -0xb8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0xb8(%rbp), %r10
               	orq	%rax, %r10
               	movq	%r10, -0xb8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0xb8(%rbp), %r10
               	orq	%rax, %r10
               	movq	%r10, -0xb8(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0xb8(%rbp), %r10
               	orq	%rax, %r10
               	movq	%r10, -0xb8(%rbp)
               	addq	$0x1, -0xc0(%rbp)
               	nopl	(%rax,%rax)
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
               	andq	$0xff, %rax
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
               	andq	$0xff, %rax
               	jmp	<addr>
               	movq	-0xc0(%rbp), %rax
               	imulq	$0x33333334, %rax, %rcx # imm = 0x33333334
               	shrq	$0x20, %rcx
               	leaq	(%rcx,%rcx,4), %rcx
               	subq	%rcx, %rax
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
               	xorl	%r14d, %r14d
               	movl	$0x2, %edi
               	movl	$0x1, %eax
               	testb	$0x1, %r14b
               	cmoveq	%rax, %rdi
               	movq	%r14, %r13
               	andq	$0x2, %r13
               	leaq	-0x1(%rdi), %rsi
               	movq	%rdi, %rax
               	shlq	$0x3, %rax
               	leaq	-0x1(%rax), %r15
               	movl	$0x1, %ecx
               	shlxq	%r15, %rcx, %rcx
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
               	movq	%rdi, %rdx
               	imulq	%r11, %rdx
               	movq	%rsi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leaq	(%rdx,%rcx), %r8
               	movslq	%r8d, %r8
               	movzbq	-0xa0(%rbp,%r8), %r8
               	orq	%r8, %rax
               	decq	%rcx
               	testl	%ecx, %ecx
               	jge	<addr>
               	testl	%r13d, %r13d
               	jne	<addr>
               	shrxq	%r15, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	movq	-0xa8(%rbp), %r10
               	shlxq	%r10, %rcx, %rcx
               	orq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movq	%rdi, %r8
               	imulq	%r11, %r8
               	movq	%rsi, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leaq	(%r8,%rdx), %r9
               	movslq	%r9d, %r9
               	movzbq	-0x80(%rbp,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rdx
               	testl	%edx, %edx
               	jge	<addr>
               	testl	%r13d, %r13d
               	jne	<addr>
               	shrxq	%r15, %rcx, %rdx
               	nop
               	testb	$0x1, %dl
               	je	<addr>
               	movq	$-0x1, %rdx
               	movq	-0xa8(%rbp), %r10
               	shlxq	%r10, %rdx, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	subq	%rcx, %rdx
               	addq	%rax, %rcx
               	cmpl	$0x4, %r14d
               	cmovgeq	%rdx, %rcx
               	testl	%r13d, %r13d
               	jne	<addr>
               	movq	-0xb0(%rbp), %rdx
               	nopl	(%rax)
               	testl	%r13d, %r13d
               	jne	<addr>
               	movl	$0x1, %eax
               	shlxq	%r15, %rax, %rax
               	decq	%rax
               	cmpq	%rdx, %rcx
               	jge	<addr>
               	movq	%rdi, %r9
               	imulq	%r11, %r9
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	(%r9,%rax), %rcx
               	movslq	%ecx, %r10
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andq	$0xff, %rcx
               	movb	%cl, -0x40(%rbp,%r10)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rax, %rcx
               	movq	%rcx, %rdx
               	cmovgq	%rax, %rdx
               	jmp	<addr>
               	movl	$0x1, %eax
               	movq	-0xa8(%rbp), %r10
               	shlxq	%r10, %rax, %rax
               	decq	%rax
               	jmp	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	incq	%r11
               	movl	$0x20, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %r11d
               	jl	<addr>
               	leaq	(%rsp), %rax
               	movq	%r14, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x180(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	incq	%r14
               	vzeroupper
               	nop
               	cmpl	$0x8, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0xb8(%rbp), %r10
               	orq	%rax, %r10
               	movq	%r10, -0xb0(%rbp)
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	callq	<addr>
               	movq	-0xb0(%rbp), %r10
               	orq	%rax, %r10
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
               	xorl	%r14d, %r14d
               	movl	$0x1, %edx
               	movq	%r14, %rax
               	shrq	%rax
               	imulq	$0x55555556, %rax, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	subq	%rcx, %rax
               	shlxq	%rax, %rdx, %rdi
               	cmpl	$0x6, %r14d
               	setl	%r13b
               	movzbq	%r13b, %r13
               	leaq	-0x1(%rdi), %rsi
               	movq	%rdi, %rax
               	shlq	$0x3, %rax
               	leaq	-0x1(%rax), %rcx
               	movslq	%ecx, %r15
               	movq	%rax, -0xa8(%rbp)
               	xorl	%r11d, %r11d
               	movl	$0x20, %eax
               	cltd
               	idivl	%edi
               	nopw	(%rax,%rax)
               	cmpl	%eax, %r11d
               	jge	<addr>
               	xorl	%eax, %eax
               	movq	%rdi, %rdx
               	imulq	%r11, %rdx
               	movq	%rsi, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rax
               	leaq	(%rdx,%rcx), %r8
               	movslq	%r8d, %r8
               	movzbq	-0xa0(%rbp,%r8), %r8
               	orq	%r8, %rax
               	decq	%rcx
               	testl	%ecx, %ecx
               	jge	<addr>
               	nopw	(%rax,%rax)
               	testq	%r13, %r13
               	je	<addr>
               	cmpl	$0x8, %edi
               	jge	<addr>
               	shrxq	%r15, %rax, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	movq	-0xa8(%rbp), %rdx
               	movslq	%edx, %rdx
               	shlxq	%rdx, %rcx, %rcx
               	orq	%rcx, %rax
               	xorl	%ecx, %ecx
               	movq	%rdi, %r8
               	imulq	%r11, %r8
               	movq	%rsi, %rdx
               	nopl	(%rax)
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leaq	(%r8,%rdx), %r9
               	movslq	%r9d, %r9
               	movzbq	-0x80(%rbp,%r9), %r9
               	orq	%r9, %rcx
               	decq	%rdx
               	nopl	(%rax,%rax)
               	testl	%edx, %edx
               	jge	<addr>
               	testq	%r13, %r13
               	je	<addr>
               	cmpl	$0x8, %edi
               	jge	<addr>
               	shrxq	%r15, %rcx, %rdx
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
               	testq	%r13, %r13
               	cmoveq	%rdx, %r8
               	testl	%r8d, %r8d
               	sete	%r9b
               	movzbq	%r9b, %r9
               	testb	$0x1, %r14b
               	cmoveq	%r8, %r9
               	testq	%r9, %r9
               	movq	%rcx, %r8
               	cmovneq	%rax, %r8
               	movq	%rdi, %r9
               	imulq	%r11, %r9
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	leaq	(%r9,%rax), %rcx
               	movslq	%ecx, %r10
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %r8, %rcx
               	andq	$0xff, %rcx
               	movb	%cl, -0x40(%rbp,%r10)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	%edi, %eax
               	jl	<addr>
               	incq	%r11
               	movl	$0x20, %eax
               	cltd
               	idivl	%edi
               	cmpl	%eax, %r11d
               	jl	<addr>
               	leaq	(%rsp), %rax
               	movq	%r14, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x1a0(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	incq	%r14
               	vzeroupper
               	cmpl	$0xc, %r14d
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0xb0(%rbp), %r10
               	orq	%rax, %r10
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
               	xorl	%r15d, %r15d
               	movl	$0x1, %eax
               	shlxq	%r15, %rax, %rsi
               	leaq	-0x1(%rsi), %rdi
               	xorl	%r14d, %r14d
               	movl	$0x20, %eax
               	cltd
               	idivl	%esi
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r14d
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movq	%rsi, %rdx
               	imulq	%r14, %rdx
               	movq	%rdi, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leaq	(%rdx,%rax), %r8
               	movslq	%r8d, %r8
               	movzbq	-0xa0(%rbp,%r8), %r8
               	orq	%r8, %rcx
               	decq	%rax
               	testl	%eax, %eax
               	jge	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x8, %esi
               	jge	<addr>
               	movq	%rsi, %rdx
               	shlq	$0x3, %rdx
               	leaq	-0x1(%rdx), %rax
               	movslq	%eax, %rax
               	shrxq	%rax, %rcx, %rax
               	nopl	(%rax,%rax)
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	movslq	%edx, %rdx
               	shlxq	%rdx, %rax, %rax
               	orq	%rax, %rcx
               	xorl	%edx, %edx
               	movq	%rsi, %r8
               	imulq	%r14, %r8
               	movq	%rdi, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leaq	(%r8,%rax), %r9
               	movslq	%r9d, %r9
               	movzbq	-0x80(%rbp,%r9), %r9
               	orq	%r9, %rdx
               	decq	%rax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jge	<addr>
               	cmpl	$0x8, %esi
               	jge	<addr>
               	movq	%rsi, %r8
               	shlq	$0x3, %r8
               	leaq	-0x1(%r8), %rax
               	movslq	%eax, %rax
               	shrxq	%rax, %rdx, %rax
               	nopl	(%rax)
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	movslq	%r8d, %r8
               	shlxq	%r8, %rax, %rax
               	orq	%rax, %rdx
               	movq	%rcx, %r11
               	negq	%r11
               	testq	%rcx, %rcx
               	cmovgeq	%rcx, %r11
               	movq	%rsi, %r9
               	imulq	%r14, %r9
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	(%r9,%rax), %r8
               	movslq	%r8d, %r13
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	movslq	%r8d, %r8
               	shrxq	%r8, %r11, %r8
               	andq	$0xff, %r8
               	movb	%r8b, -0x60(%rbp,%r13)
               	incq	%rax
               	cmpl	%esi, %eax
               	jl	<addr>
               	nopl	(%rax)
               	testq	%rdx, %rdx
               	jge	<addr>
               	movq	%rcx, %rdx
               	negq	%rdx
               	movq	%rsi, %r8
               	imulq	%r14, %r8
               	xorl	%eax, %eax
               	cmpl	%esi, %eax
               	jge	<addr>
               	leaq	(%r8,%rax), %rcx
               	movslq	%ecx, %r10
               	movq	%rax, %rcx
               	shlq	$0x3, %rcx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rdx, %rcx
               	andq	$0xff, %rcx
               	movb	%cl, -0x40(%rbp,%r10)
               	incq	%rax
               	nopl	(%rax)
               	cmpl	%esi, %eax
               	jl	<addr>
               	jmp	<addr>
               	xorl	%eax, %eax
               	testq	%rdx, %rdx
               	movq	%rax, %rdx
               	cmovneq	%rcx, %rdx
               	jmp	<addr>
               	incq	%r14
               	movl	$0x20, %eax
               	cltd
               	idivl	%esi
               	nop
               	cmpl	%eax, %r14d
               	jl	<addr>
               	leaq	0x1c0(%rsp), %rax
               	movq	%r15, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x220(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	leaq	-0x60(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	(%rsp), %rax
               	movq	%r15, %rcx
               	shlq	$0x5, %rcx
               	addq	%rax, %rcx
               	leaq	0x240(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	incq	%r15
               	vzeroupper
               	cmpl	$0x3, %r15d
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0xa8(%rbp), %r10
               	orq	%rax, %r10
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
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	nop
               	testq	%rax, %rax
               	je	<addr>
               	vzeroupper
               	movl	$0x10, %eax
               	jmp	<addr>
               	vzeroupper
               	leaq	-0xa0(%rbp), %rdi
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
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	-0xa0(%rbp), %rdi
               	leaq	-0x80(%rbp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x40(%rbp), %r9
               	callq	<addr>
               	leaq	0x260(%rsp), %rax
               	leaq	0x40(%rax), %rcx
               	leaq	0x360(%rsp), %rax
               	vmovups	(%rcx), %ymm14
               	vmovups	%ymm14, (%rax)
               	leaq	-0x20(%rbp), %rdi
               	vmovups	(%rax), %ymm14
               	vmovups	%ymm14, (%rdi)
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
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
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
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
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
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
               	leaq	-0x40(%rbp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	nopl	(%rax)
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vzeroupper
               	xorl	%eax, %eax
               	jmp	<addr>
               	vzeroupper
               	movl	$0x8, %eax
               	jmp	<addr>
               	vzeroupper
               	movl	$0x4, %eax
               	jmp	<addr>
               	vzeroupper
               	movl	$0x1, %eax
               	nopl	(%rax)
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
