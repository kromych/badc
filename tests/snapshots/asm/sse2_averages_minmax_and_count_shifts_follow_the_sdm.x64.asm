
sse2_averages_minmax_and_count_shifts_follow_the_sdm.x64:	file format elf64-x86-64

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

<check_products_and_averages>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movzbq	0x1(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rdi), %rax
               	orq	%rax, %rcx
               	movzbq	0x1(%rsi), %rdx
               	shlq	$0x8, %rdx
               	movzbq	(%rsi), %rax
               	orq	%rax, %rdx
               	movq	%rcx, %rax
               	imulq	%rdx, %rax
               	shrq	$0x10, %rax
               	movq	%rax, %r8
               	shrq	$0x8, %r8
               	andq	$-0xff01, %rax          # imm = 0xFFFF00FF
               	shlq	$0x8, %r8
               	orq	%r8, %rax
               	addq	%rdx, %rcx
               	incq	%rcx
               	shrq	%rcx
               	movq	%rcx, %rdx
               	shrq	$0x8, %rdx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movzbq	0x3(%rdi), %r8
               	shlq	$0x8, %r8
               	movzbq	0x2(%rdi), %rdx
               	orq	%rdx, %r8
               	movzbq	0x3(%rsi), %r9
               	shlq	$0x8, %r9
               	movzbq	0x2(%rsi), %rdx
               	orq	%rdx, %r9
               	movq	%r8, %rdx
               	imulq	%r9, %rdx
               	shrq	$0x10, %rdx
               	movq	%rdx, %r10
               	shlq	$0x10, %r10
               	orq	%r10, %rax
               	shrq	$0x8, %rdx
               	movabsq	$-0xff000001, %r10      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rax, %r10
               	shlq	$0x18, %rdx
               	orq	%rdx, %r10
               	leaq	(%r8,%r9), %rax
               	incq	%rax
               	shrq	%rax
               	movq	%rax, %rdx
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x8, %rax
               	movabsq	$-0xff000001, %r8       # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rcx, %r8
               	shlq	$0x18, %rax
               	orq	%rax, %r8
               	movzbq	0x5(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x4(%rdi), %rax
               	orq	%rax, %rcx
               	movzbq	0x5(%rsi), %rdx
               	shlq	$0x8, %rdx
               	movzbq	0x4(%rsi), %rax
               	orq	%rax, %rdx
               	movq	%rcx, %rax
               	imulq	%rdx, %rax
               	shrq	$0x10, %rax
               	movq	%rax, %r9
               	shlq	$0x20, %r9
               	orq	%r9, %r10
               	shrq	$0x8, %rax
               	movabsq	$-0xff0000000001, %r9   # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r10, %r9
               	shlq	$0x28, %rax
               	orq	%rax, %r9
               	leaq	(%rcx,%rdx), %rax
               	incq	%rax
               	shrq	%rax
               	movq	%rax, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %r8
               	shrq	$0x8, %rax
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %r8
               	shlq	$0x28, %rax
               	orq	%rax, %r8
               	movzbq	0x7(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x6(%rdi), %rax
               	orq	%rax, %rcx
               	movzbq	0x7(%rsi), %rdx
               	shlq	$0x8, %rdx
               	movzbq	0x6(%rsi), %rax
               	orq	%rax, %rdx
               	movq	%rcx, %rax
               	imulq	%rdx, %rax
               	shrq	$0x10, %rax
               	movq	%rax, %r10
               	shlq	$0x30, %r10
               	orq	%r10, %r9
               	shrq	$0x8, %rax
               	movabsq	$0xffffffffffffff, %r11 # imm = 0xFFFFFFFFFFFFFF
               	andq	%r9, %r11
               	shlq	$0x38, %rax
               	orq	%rax, %r11
               	leaq	(%rcx,%rdx), %rax
               	incq	%rax
               	shrq	%rax
               	movq	%rax, %rcx
               	shlq	$0x30, %rcx
               	orq	%rcx, %r8
               	shrq	$0x8, %rax
               	movabsq	$0xffffffffffffff, %rbx # imm = 0xFFFFFFFFFFFFFF
               	andq	%r8, %rbx
               	shlq	$0x38, %rax
               	orq	%rax, %rbx
               	movzbq	0x9(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rdi), %rax
               	orq	%rax, %rcx
               	movzbq	0x9(%rsi), %rdx
               	shlq	$0x8, %rdx
               	movzbq	0x8(%rsi), %rax
               	orq	%rax, %rdx
               	movq	%rcx, %rax
               	imulq	%rdx, %rax
               	shrq	$0x10, %rax
               	movq	%rax, %r8
               	shrq	$0x8, %r8
               	andq	$-0xff01, %rax          # imm = 0xFFFF00FF
               	shlq	$0x8, %r8
               	orq	%r8, %rax
               	addq	%rdx, %rcx
               	incq	%rcx
               	shrq	%rcx
               	movq	%rcx, %rdx
               	shrq	$0x8, %rdx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movzbq	0xb(%rdi), %r8
               	shlq	$0x8, %r8
               	movzbq	0xa(%rdi), %rdx
               	orq	%rdx, %r8
               	movzbq	0xb(%rsi), %r9
               	shlq	$0x8, %r9
               	movzbq	0xa(%rsi), %rdx
               	orq	%rdx, %r9
               	movq	%r8, %rdx
               	imulq	%r9, %rdx
               	shrq	$0x10, %rdx
               	movq	%rdx, %r10
               	shlq	$0x10, %r10
               	orq	%r10, %rax
               	shrq	$0x8, %rdx
               	movabsq	$-0xff000001, %r10      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rax, %r10
               	shlq	$0x18, %rdx
               	orq	%rdx, %r10
               	leaq	(%r8,%r9), %rax
               	incq	%rax
               	shrq	%rax
               	movq	%rax, %rdx
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x8, %rax
               	movabsq	$-0xff000001, %r8       # imm = 0xFFFFFFFF00FFFFFF
               	andq	%rcx, %r8
               	shlq	$0x18, %rax
               	orq	%rax, %r8
               	movzbq	0xd(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xc(%rdi), %rax
               	orq	%rax, %rcx
               	movzbq	0xd(%rsi), %rdx
               	shlq	$0x8, %rdx
               	movzbq	0xc(%rsi), %rax
               	orq	%rax, %rdx
               	movq	%rcx, %rax
               	imulq	%rdx, %rax
               	shrq	$0x10, %rax
               	movq	%rax, %r9
               	shlq	$0x20, %r9
               	orq	%r9, %r10
               	shrq	$0x8, %rax
               	movabsq	$-0xff0000000001, %r9   # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r10, %r9
               	shlq	$0x28, %rax
               	orq	%rax, %r9
               	leaq	(%rcx,%rdx), %rax
               	incq	%rax
               	shrq	%rax
               	movq	%rax, %rcx
               	shlq	$0x20, %rcx
               	orq	%rcx, %r8
               	shrq	$0x8, %rax
               	movq	%r11, 0x10(%rsp)
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %r8
               	shlq	$0x28, %rax
               	orq	%rax, %r8
               	movzbq	0xf(%rdi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xe(%rdi), %rax
               	orq	%rax, %rcx
               	movzbq	0xf(%rsi), %rdx
               	shlq	$0x8, %rdx
               	movzbq	0xe(%rsi), %rax
               	orq	%rax, %rdx
               	movq	%rcx, %rax
               	imulq	%rdx, %rax
               	shrq	$0x10, %rax
               	movq	%rax, %r10
               	shlq	$0x30, %r10
               	orq	%r10, %r9
               	shrq	$0x8, %rax
               	movabsq	$0xffffffffffffff, %r11 # imm = 0xFFFFFFFFFFFFFF
               	andq	%r11, %r9
               	shlq	$0x38, %rax
               	orq	%rax, %r9
               	leaq	(%rcx,%rdx), %rax
               	incq	%rax
               	shrq	%rax
               	movq	%rax, %rcx
               	shlq	$0x30, %rcx
               	orq	%rcx, %r8
               	shrq	$0x8, %rax
               	movabsq	$0xffffffffffffff, %r11 # imm = 0xFFFFFFFFFFFFFF
               	andq	%r11, %r8
               	shlq	$0x38, %rax
               	orq	%rax, %r8
               	movzbq	(%rdi), %rax
               	movzbq	(%rsi), %rcx
               	addq	%rcx, %rax
               	leaq	0x1(%rax), %rcx
               	sarq	%rcx
               	movzbq	0x1(%rdi), %rax
               	movzbq	0x1(%rsi), %rdx
               	addq	%rdx, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x8, %rax
               	orq	%rax, %rcx
               	movzbq	0x2(%rdi), %rax
               	movzbq	0x2(%rsi), %rdx
               	addq	%rdx, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x10, %rax
               	orq	%rax, %rcx
               	movzbq	0x3(%rdi), %rax
               	movzbq	0x3(%rsi), %rdx
               	addq	%rdx, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x18, %rax
               	orq	%rax, %rcx
               	movzbq	0x4(%rdi), %rax
               	movzbq	0x4(%rsi), %rdx
               	addq	%rdx, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x20, %rax
               	orq	%rax, %rcx
               	movzbq	0x5(%rdi), %rax
               	movzbq	0x5(%rsi), %rdx
               	addq	%rdx, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x28, %rax
               	orq	%rax, %rcx
               	movzbq	0x6(%rdi), %rax
               	movzbq	0x6(%rsi), %rdx
               	addq	%rdx, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x30, %rax
               	orq	%rax, %rcx
               	movzbq	0x7(%rdi), %rax
               	movzbq	0x7(%rsi), %rdx
               	addq	%rdx, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x38, %rax
               	orq	%rax, %rcx
               	movzbq	0x8(%rdi), %rax
               	movzbq	0x8(%rsi), %rdx
               	addq	%rdx, %rax
               	leaq	0x1(%rax), %rdx
               	sarq	%rdx
               	movzbq	0x9(%rdi), %rax
               	movzbq	0x9(%rsi), %r10
               	addq	%r10, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x8, %rax
               	orq	%rax, %rdx
               	movzbq	0xa(%rdi), %rax
               	movzbq	0xa(%rsi), %r10
               	addq	%r10, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x10, %rax
               	orq	%rax, %rdx
               	movzbq	0xb(%rdi), %rax
               	movzbq	0xb(%rsi), %r10
               	addq	%r10, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x18, %rax
               	orq	%rax, %rdx
               	movzbq	0xc(%rdi), %rax
               	movzbq	0xc(%rsi), %r10
               	addq	%r10, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x20, %rax
               	orq	%rax, %rdx
               	movzbq	0xd(%rdi), %rax
               	movzbq	0xd(%rsi), %r10
               	addq	%r10, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x28, %rax
               	orq	%rax, %rdx
               	movzbq	0xe(%rdi), %rax
               	movzbq	0xe(%rsi), %r10
               	addq	%r10, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x30, %rax
               	orq	%rax, %rdx
               	movzbq	0xf(%rdi), %rax
               	movzbq	0xf(%rsi), %r10
               	addq	%r10, %rax
               	incq	%rax
               	sarq	%rax
               	shlq	$0x38, %rax
               	orq	%rax, %rdx
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpmulhuw	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rax
               	movq	0x10(%rsp), %r11
               	xorq	%r11, %rax
               	vpextrq	$0x1, %xmm2, %rsi
               	xorq	%r9, %rsi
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
               	vpavgb	%xmm1, %xmm0, %xmm2
               	vmovq	%xmm2, %rsi
               	xorq	%rcx, %rsi
               	vpextrq	$0x1, %xmm2, %rcx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rsi
               	testq	%rsi, %rsi
               	jne	<addr>
               	vpavgw	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rcx
               	xorq	%rbx, %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	%r8, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	orl	$0x2, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq

<check_count_shifts>:
               	subq	$0xc8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rsi, 0xb8(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, 0xc0(%rsp)
               	movq	0xc0(%rsp), %r11
               	movq	%r11, 0xc8(%rsp)
               	leaq	0xd8(%rsp), %rax
               	movq	0xb8(%rsp), %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rax)
               	leaq	<rip>, %rax # <addr>
               	movq	0xc0(%rsp), %r10
               	movq	(%rax,%r10,8), %rcx
               	movups	(%rdi), %xmm0
               	movl	$0x40, %eax
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rax
               	vmovq	%rax, %xmm14
               	vpsllw	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x30(%rsp)
               	movl	$0x40, %eax
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rax
               	vmovq	%rax, %xmm14
               	vpslld	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x40(%rsp)
               	movl	$0x40, %eax
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rax
               	vmovq	%rax, %xmm14
               	vpsllq	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x50(%rsp)
               	movl	$0x40, %eax
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rax
               	vmovq	%rax, %xmm14
               	vpsrlw	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x60(%rsp)
               	movl	$0x40, %eax
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rax
               	vmovq	%rax, %xmm14
               	vpsrld	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x70(%rsp)
               	movl	$0x40, %eax
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rax
               	vmovq	%rax, %xmm14
               	vpsrlq	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x80(%rsp)
               	movl	$0x40, %eax
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rax
               	vmovq	%rax, %xmm14
               	vpsraw	%xmm14, %xmm0, %xmm1
               	movups	%xmm1, 0x90(%rsp)
               	movl	$0x40, %eax
               	cmpq	$0x40, %rcx
               	cmovbeq	%rcx, %rax
               	movq	%rax, %xmm14
               	psrad	%xmm14, %xmm0
               	movups	%xmm0, 0xa0(%rsp)
               	xorl	%r13d, %r13d
               	leaq	<rip>, %rax # <addr>
               	movq	%r13, %rcx
               	shlq	$0x3, %rcx
               	addq	%rax, %rcx
               	movl	(%rcx), %r8d
               	movl	0x4(%rcx), %ebp
               	leaq	<rip>, %rax # <addr>
               	movq	0xc0(%rsp), %r10
               	movq	(%rax,%r10,8), %r14
               	leal	-0x1(%r8), %r9d
               	movl	%r8d, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %r12
               	movslq	%ecx, %r15
               	xorl	%ebx, %ebx
               	movl	$0x10, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %ebx
               	jge	<addr>
               	cmpl	$0x2, %ebp
               	sete	%sil
               	movzbq	%sil, %rsi
               	xorl	%ecx, %ecx
               	movl	%r8d, %r11d
               	imull	%ebx, %r11d
               	movq	%r9, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%r11,%rdx), %eax
               	movslq	%eax, %rax
               	movzbq	(%rdi,%rax), %rax
               	orq	%rax, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	cmpl	$0x8, %r8d
               	jge	<addr>
               	shrxq	%r12, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%r15, %rax, %rax
               	orq	%rax, %rcx
               	testl	%ebp, %ebp
               	jne	<addr>
               	xorl	%edx, %edx
               	shlxq	%r14, %rcx, %rcx
               	cmpq	%r15, %r14
               	cmovbq	%rcx, %rdx
               	movl	%r8d, %r11d
               	imull	%ebx, %r11d
               	xorl	%ecx, %ecx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leal	(%r11,%rcx), %eax
               	movslq	%eax, %rax
               	movl	%ecx, %esi
               	shll	$0x3, %esi
               	movslq	%esi, %rsi
               	shrxq	%rsi, %rdx, %rsi
               	movb	%sil, 0xe0(%rsp,%rax)
               	incl	%ecx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	cmpl	$0x1, %ebp
               	jne	<addr>
               	xorl	%edx, %edx
               	shrxq	%r14, %rcx, %rcx
               	cmpq	%r15, %r14
               	cmovbq	%rcx, %rdx
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	movl	%r8d, %r11d
               	imull	%ebx, %r11d
               	movq	%r9, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%r11,%rdx), %eax
               	movslq	%eax, %rax
               	movzbq	(%rdi,%rax), %rax
               	orq	%rax, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	cmpl	$0x8, %r8d
               	jge	<addr>
               	shrxq	%r12, %rcx, %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%r15, %rax, %rax
               	orq	%rax, %rcx
               	leal	-0x1(%r15), %edx
               	movslq	%edx, %rdx
               	movslq	%r14d, %r11
               	cmpq	%r15, %r14
               	cmovbq	%r11, %rdx
               	sarxq	%rdx, %rcx, %rdx
               	jmp	<addr>
               	incl	%ebx
               	movl	$0x10, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %ebx
               	jl	<addr>
               	leaq	0x30(%rsp), %rax
               	movq	%r13, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rax
               	movups	(%rax), %xmm0
               	vmovq	%xmm0, %rcx
               	xorq	0xe0(%rsp), %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	0xe8(%rsp), %rdx
               	orq	%rdx, %rcx
               	movl	$0x8, %eax
               	testq	%rcx, %rcx
               	movq	0xc8(%rsp), %r11
               	movq	%r11, %r10
               	cmovneq	%rax, %r10
               	movq	%r10, 0xc8(%rsp)
               	incq	%r13
               	cmpl	$0x8, %r13d
               	jl	<addr>
               	addq	$0x1, 0xc0(%rsp)
               	nopw	%cs:(%rax,%rax)
               	movq	0xc0(%rsp), %rax
               	cmpl	$0x12, %eax
               	jb	<addr>
               	movq	0xc8(%rsp), %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0xc8, %rsp
               	retq

<check_byte_shifts>:
               	subq	$0x18, %rsp
               	xorl	%edx, %edx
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
               	pslldq	$0x0, %xmm0             # xmm0 = xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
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
               	psrldq	$0x0, %xmm0             # xmm0 = xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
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
               	cmpl	$0x1, %eax
               	jl	<addr>
               	movzbq	-0x1(%rdi,%rax), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	pslldq	$0x1, %xmm0             # xmm0 = zero,xmm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r9
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%sil, (%rsp,%rax)
               	movq	%rdx, %rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leaq	0x1(%rax), %rdx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0x1(%rdi,%rax), %rsi
               	jmp	<addr>
               	movq	%rcx, %rsi
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	psrldq	$0x1, %xmm0             # xmm0 = xmm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	movq	%r9, %r8
               	cmovneq	%rcx, %r8
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	cmpl	$0x9, %eax
               	jl	<addr>
               	movzbq	%cs:-0x9(%rdi,%rax), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	pslldq	$0x9, %xmm0             # xmm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,xmm0[0,1,2,3,4,5,6]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r8
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, %cs:(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0x9(%rax), %edx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0x9(%rdi,%rax), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	psrldq	$0x9, %xmm0             # xmm0 = xmm0[9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r8
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, (%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	cmpl	$0xf, %eax
               	jl	<addr>
               	movzbq	(%rdi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	pslldq	$0xf, %xmm0             # xmm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,xmm0[0]
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %r8
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movb	%dl, %cs:(%rsp,%rax)
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	leal	0xf(%rax), %edx
               	cmpl	$0x10, %edx
               	jge	<addr>
               	movzbq	0xf(%rdi), %rdx
               	jmp	<addr>
               	movq	%rcx, %rdx
               	jmp	<addr>
               	movups	(%rdi), %xmm0
               	psrldq	$0xf, %xmm0             # xmm0 = xmm0[15],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	movq	%r8, %rdx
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
               	pslldq	$0x10, %xmm0            # xmm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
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
               	psrldq	$0x10, %xmm0            # xmm0 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovq	%xmm0, %rax
               	xorq	(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x8(%rsp), %rcx
               	orq	%rcx, %rax
               	movl	$0x10, %ecx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovneq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<check_moves>:
               	movq	(%rdi), %rdx
               	movzbq	0xf(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xe(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xd(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xc(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xb(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rdi), %rsi
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rax, %xmm1
               	movups	(%rdi), %xmm0
               	vmovq	%xmm0, %rcx
               	xorq	%rdx, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	xorq	%rsi, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movzbq	0x7(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x6(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x4(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x3(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
               	orq	%rcx, %rax
               	cmpq	%rax, %rdx
               	jne	<addr>
               	vmovq	<rip>, %xmm0 # <addr>
               	cvtss2si	%xmm0, %rax
               	cmpq	$-0x2, %rax
               	jne	<addr>
               	vmovq	<rip>, %xmm0 # <addr>
               	cvttss2si	%xmm0, %rax
               	cmpq	$-0x2, %rax
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	ucomiss	%xmm1, %xmm0
               	jp	<addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x40, %eax
               	jmp	<addr>

<main>:
               	subq	$0x100, %rsp            # imm = 0x100
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	movq	%rbx, %rbp
               	jmp	<addr>
               	orl	%r14d, %ebp
               	leaq	0x48(%rsp), %rdi
               	callq	<addr>
               	orl	%eax, %ebp
               	incl	%ebx
               	cmpl	$0x12c, %ebx            # imm = 0x12C
               	jge	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, %cs:0x48(%rsp,%rcx)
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
               	movb	%al, 0x58(%rsp,%rcx)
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
               	leaq	0x48(%rsp), %rdi
               	leaq	0x58(%rsp), %rsi
               	callq	<addr>
               	orl	%ebp, %eax
               	xorl	%ecx, %ecx
               	movq	%rcx, %r8
               	shlq	%r8
               	movzbq	0x49(%rsp,%r8), %rdx
               	shlq	$0x8, %rdx
               	movzbq	0x48(%rsp,%r8), %r9
               	orq	%r9, %rdx
               	movq	%rdx, %r9
               	shrq	$0xf, %r9
               	movq	%rdx, %r10
               	orq	$-0x10000, %r10         # imm = 0xFFFF0000
               	testq	%r9, %r9
               	movq	%rdx, %r9
               	cmovneq	%r10, %r9
               	movzbq	0x59(%rsp,%r8), %rdx
               	shlq	$0x8, %rdx
               	movzbq	0x58(%rsp,%r8), %r8
               	orq	%r8, %rdx
               	movq	%rdx, %r8
               	shrq	$0xf, %r8
               	movq	%rdx, %r10
               	orq	$-0x10000, %r10         # imm = 0xFFFF0000
               	testq	%r8, %r8
               	movq	%rdx, %r8
               	cmovneq	%r10, %r8
               	cmpl	%r8d, %r9d
               	movq	%r8, %r11
               	cmovlq	%r9, %r11
               	movq	%rcx, %rdx
               	shlq	%rdx
               	movb	%r11b, 0x68(%rsp,%rdx)
               	shrq	$0x8, %r11
               	movb	%r11b, 0x69(%rsp,%rdx)
               	cmpl	%r8d, %r9d
               	cmovgq	%r9, %r8
               	movb	%r8b, 0x78(%rsp,%rdx)
               	shrq	$0x8, %r8
               	movb	%r8b, 0x79(%rsp,%rdx)
               	incq	%rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movzbq	0x48(%rsp,%rcx), %rdx
               	movzbq	0x58(%rsp,%rcx), %r8
               	cmpl	%r8d, %edx
               	cmovgeq	%r8, %rdx
               	movb	%dl, 0x88(%rsp,%rcx)
               	movzbq	0x48(%rsp,%rcx), %rdx
               	movzbq	0x58(%rsp,%rcx), %r8
               	cmpl	%r8d, %edx
               	cmovleq	%r8, %rdx
               	movb	%dl, 0x98(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jl	<addr>
               	movups	0x48(%rsp), %xmm1
               	movups	0x58(%rsp), %xmm2
               	vpminsw	%xmm2, %xmm1, %xmm0
               	vmovq	%xmm0, %rcx
               	xorq	0x68(%rsp), %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	0x70(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	vpmaxsw	%xmm2, %xmm1, %xmm0
               	vmovq	%xmm0, %rcx
               	xorq	%cs:0x78(%rsp), %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	%cs:0x80(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	vpminub	%xmm2, %xmm1, %xmm0
               	vmovq	%xmm0, %rcx
               	xorq	0x88(%rsp), %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	0x90(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	vpmaxub	%xmm2, %xmm1, %xmm0
               	vmovq	%xmm0, %rcx
               	xorq	0x98(%rsp), %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	0xa0(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	xorl	%ecx, %ecx
               	movl	%eax, %ebp
               	orl	%ecx, %ebp
               	leaq	0x48(%rsp), %rdi
               	leaq	0x58(%rsp), %rsi
               	callq	<addr>
               	orl	%eax, %ebp
               	leaq	0x48(%rsp), %rdi
               	callq	<addr>
               	movl	%ebp, %r14d
               	orl	%eax, %r14d
               	xorl	%edx, %edx
               	movq	%rdx, %rcx
               	jmp	<addr>
               	movb	%al, %cs:0xa8(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x20, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %r8
               	shrq	$0xc, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shlq	$0x19, %r8
               	xorq	%r8, %rax
               	movq	%rax, %r8
               	shrq	$0x1b, %r8
               	xorq	%r8, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %r8
               	shrq	$0x3c, %r8
               	cmpl	$0x4, %r8d
               	jae	<addr>
               	leaq	<rip>, %r8 # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%r8,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	leaq	<rip>, %r8 # <addr>
               	leaq	0xa8(%rsp), %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r8)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%r8)
               	movups	0x48(%rsp), %xmm0
               	movups	0x58(%rsp), %xmm1
               	movups	%xmm0, 0x20(%rsp)
               	movups	%xmm1, 0x30(%rsp)
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	testb	$-0x80, 0x30(%rsp,%rax)
               	je	<addr>
               	movsbq	0x20(%rsp,%rax), %rcx
               	movb	%cl, 0x3(%r8,%rax)
               	jmp	<addr>
               	leaq	0xc8(%rsp), %rax
               	leaq	0xa8(%rsp), %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movq	0xc0(%rsp), %r8
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	testb	$-0x80, 0x58(%rsp,%rax)
               	je	<addr>
               	movzbq	0x48(%rsp,%rax), %rdi
               	movb	%dil, 0xcb(%rsp,%rax)
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	xorq	0xc8(%rsp), %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	0xd0(%rsp), %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	0xd8(%rsp), %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	%r8, %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	movq	%rdx, %rbp
               	cmovneq	%rcx, %rbp
               	leaq	<rip>, %r10 # <addr>
               	clflush	(%r10)
               	leaq	<rip>, %r10 # <addr>
               	leaq	0x3f(%r10), %r10
               	clflush	(%r10)
               	movq	<rip>, %rax # <addr>
               	xorq	0xc8(%rsp), %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	0xd0(%rsp), %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	0xd8(%rsp), %rcx
               	orq	%rcx, %rax
               	movq	<rip>, %rcx # <addr>
               	xorq	%r8, %rcx
               	orq	%rcx, %rax
               	movl	$0x20, %ecx
               	testq	%rax, %rax
               	cmovneq	%rcx, %rbp
               	movups	0x48(%rsp), %xmm0
               	movl	$0x0, 0xe8(%rsp)
               	movzbq	0x5f(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x5e(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5d(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x5c(%rsp), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movl	%eax, 0xe8(%rsp)
               	movzbq	0x67(%rsp), %rax
               	shlq	$0x8, %rax
               	movzbq	0x66(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x65(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x64(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x63(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x62(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x61(%rsp), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x60(%rsp), %rcx
               	orq	%rcx, %rax
               	vmovq	%xmm0, %rcx
               	xorq	0x48(%rsp), %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	xorq	0x50(%rsp), %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movl	0xe8(%rsp), %edx
               	movzbq	0x5f(%rsp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5e(%rsp), %rsi
               	orq	%rsi, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5d(%rsp), %rsi
               	orq	%rsi, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x5c(%rsp), %rsi
               	orq	%rsi, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x1f, %rsi
               	cmpl	%ecx, %edx
               	jne	<addr>
               	movzbq	%cs:0x67(%rsp), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x66(%rsp), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x65(%rsp), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x64(%rsp), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x63(%rsp), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x62(%rsp), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x61(%rsp), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x60(%rsp), %rdx
               	orq	%rdx, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x20, %ebp
               	jmp	<addr>
               	movl	$0x4, %ecx
               	jmp	<addr>
               	movq	%rbp, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x100, %rsp            # imm = 0x100
               	retq
