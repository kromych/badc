
long_double_constant_image.x64:	file format elf64-x86-64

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

<decode>:
               	movq	%rdi, %rax
               	xorl	%ecx, %ecx
               	movzbq	(%rsi), %rdx
               	orq	%rcx, %rdx
               	movzbq	0x1(%rsi), %rdi
               	shlq	$0x8, %rdi
               	orq	%rdi, %rdx
               	movzbq	0x2(%rsi), %rdi
               	shlq	$0x10, %rdi
               	orq	%rdi, %rdx
               	movzbq	0x3(%rsi), %rdi
               	shlq	$0x18, %rdi
               	orq	%rdi, %rdx
               	movzbq	0x4(%rsi), %rdi
               	shlq	$0x20, %rdi
               	orq	%rdi, %rdx
               	movzbq	0x5(%rsi), %rdi
               	shlq	$0x28, %rdi
               	orq	%rdi, %rdx
               	movzbq	0x6(%rsi), %rdi
               	shlq	$0x30, %rdi
               	orq	%rdi, %rdx
               	movzbq	0x7(%rsi), %rdi
               	shlq	$0x38, %rdi
               	orq	%rdi, %rdx
               	movzbq	0x8(%rsi), %rdi
               	orl	%edi, %ecx
               	movzbq	0x9(%rsi), %rdi
               	shll	$0x8, %edi
               	orl	%edi, %ecx
               	movzbq	0xa(%rsi), %rdi
               	shll	$0x10, %edi
               	orl	%edi, %ecx
               	movzbq	0xb(%rsi), %rdi
               	shll	$0x18, %edi
               	orl	%edi, %ecx
               	movzbq	0xc(%rsi), %rdi
               	shlq	$0x20, %rdi
               	orl	%edi, %ecx
               	movzbq	0xd(%rsi), %rdi
               	shlq	$0x28, %rdi
               	orl	%edi, %ecx
               	movzbq	0xe(%rsi), %rdi
               	shlq	$0x30, %rdi
               	orl	%edi, %ecx
               	movzbq	0xf(%rsi), %rsi
               	shlq	$0x38, %rsi
               	orl	%esi, %ecx
               	andq	$0x7fff, %rcx           # imm = 0x7FFF
               	xorl	%esi, %esi
               	leaq	-0x3fff(%rcx), %rdi
               	testq	%rcx, %rcx
               	cmoveq	%rsi, %rdi
               	movq	%rsi, (%rax)
               	movq	%rdx, 0x8(%rax)
               	movl	%edi, %ecx
               	movq	%rcx, 0x10(%rax)
               	retq

<main>:
               	subq	$0x38, %rsp
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x8, %ecx
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	movq	%rax, %rsi
               	shlq	%rdx
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rdx
               	shlq	%rax
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	leaq	-0x5(%rcx), %r9
               	cmpl	$0x5, %ecx
               	cmovaeq	%r8, %rax
               	cmovaeq	%r9, %rcx
               	shlq	%rcx
               	incl	%esi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	cmpl	$0x5, %ecx
               	jb	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incq	%rax
               	testq	%rax, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	cmpq	%rdx, 0x18(%rsp)
               	jne	<addr>
               	cmpq	%rax, 0x20(%rsp)
               	jne	<addr>
               	cmpl	$-0x4, 0x28(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	0x18(%rsp), %r10
               	movq	0x20(%rsp), %r11
               	movl	0x28(%rsp), %r9d
               	movq	%r9, 0x8(%rsp)
               	movl	$0x8, %ecx
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	movq	%rax, %rsi
               	shlq	%rdx
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rdx
               	shlq	%rax
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	leaq	-0x5(%rcx), %r9
               	cmpl	$0x5, %ecx
               	cmovaeq	%r8, %rax
               	cmovaeq	%r9, %rcx
               	shlq	%rcx
               	incl	%esi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	cmpl	$0x5, %ecx
               	jb	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incq	%rax
               	testq	%rax, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	cmpq	%rdx, %r10
               	jne	<addr>
               	cmpq	%rax, %r11
               	jne	<addr>
               	movq	0x8(%rsp), %rax
               	cmpl	$-0x4, %eax
               	jne	<addr>
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x4, %ecx
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	movq	%rax, %rsi
               	shlq	%rdx
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rdx
               	shlq	%rax
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	leaq	-0x3(%rcx), %r9
               	cmpl	$0x3, %ecx
               	cmovaeq	%r8, %rax
               	cmovaeq	%r9, %rcx
               	shlq	%rcx
               	incl	%esi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	cmpl	$0x3, %ecx
               	jb	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incq	%rax
               	testq	%rax, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	cmpq	%rdx, 0x18(%rsp)
               	jne	<addr>
               	cmpq	%rax, 0x20(%rsp)
               	jne	<addr>
               	cmpl	$-0x2, 0x28(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x8, %ecx
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	movq	%rax, %rsi
               	shlq	%rdx
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rdx
               	shlq	%rax
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	leaq	-0x5(%rcx), %r9
               	cmpl	$0x5, %ecx
               	cmovaeq	%r8, %rax
               	cmovaeq	%r9, %rcx
               	shlq	%rcx
               	incl	%esi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	cmpl	$0x5, %ecx
               	jb	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incq	%rax
               	testq	%rax, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	cmpq	%rdx, 0x18(%rsp)
               	jne	<addr>
               	cmpq	%rax, 0x20(%rsp)
               	jne	<addr>
               	cmpl	$-0x4, 0x28(%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x18(%rsp)
               	jne	<addr>
               	movq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpl	$0x1, 0x28(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x18(%rsp)
               	jne	<addr>
               	cmpq	$-0x1, 0x20(%rsp)
               	jne	<addr>
               	cmpl	$0x3fff, 0x28(%rsp)     # imm = 0x3FFF
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x18(%rsp)
               	jne	<addr>
               	movq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpl	$-0x3f, 0x28(%rsp)
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x18(%rsp)
               	jne	<addr>
               	movq	0x20(%rsp), %rax
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpl	$0xffffc002, 0x28(%rsp) # imm = 0xFFFFC002
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x18(%rsp)
               	movq	0x20(%rsp), %rcx
               	movl	0x28(%rsp), %edx
               	jne	<addr>
               	cmpq	$0x1, %rcx
               	jne	<addr>
               	testl	%edx, %edx
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x8, %eax
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	shlq	%rcx
               	movq	%rcx, %rdi
               	orq	$0x1, %rdi
               	leaq	-0x5(%rax), %r8
               	cmpl	$0x5, %eax
               	cmovaeq	%rdi, %rcx
               	cmovaeq	%r8, %rax
               	shlq	%rax
               	incl	%edx
               	cmpl	$0x35, %edx
               	jl	<addr>
               	cmpl	$0x5, %eax
               	jb	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	testb	$0x1, %cl
               	je	<addr>
               	incq	%rcx
               	movq	%rcx, (%rsp)
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	(%rsp), %rcx
               	movq	0x20(%rsp), %rax
               	movl	0x28(%rsp), %edx
               	shlq	$0xb, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpl	$-0x4, %edx
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x18(%rsp)
               	jne	<addr>
               	cmpq	$-0x1, 0x20(%rsp)
               	jne	<addr>
               	cmpl	$0x3f, 0x28(%rsp)
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	0x18(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x8, %ecx
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	movq	%rax, %rsi
               	shlq	%rdx
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rdx
               	shlq	%rax
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	leaq	-0x5(%rcx), %r9
               	cmpl	$0x5, %ecx
               	cmovaeq	%r8, %rax
               	cmovaeq	%r9, %rcx
               	shlq	%rcx
               	incl	%esi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	cmpl	$0x5, %ecx
               	jb	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incq	%rax
               	testq	%rax, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	cmpq	%rdx, 0x18(%rsp)
               	jne	<addr>
               	cmpq	%rax, 0x20(%rsp)
               	jne	<addr>
               	cmpl	$-0x4, 0x28(%rsp)
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rsi
               	leaq	0x18(%rsp), %rdi
               	callq	<addr>
               	movl	$0x4, %ecx
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	movq	%rax, %rsi
               	shlq	%rdx
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rdx
               	shlq	%rax
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	leaq	-0x3(%rcx), %r9
               	cmpl	$0x3, %ecx
               	cmovaeq	%r8, %rax
               	cmovaeq	%r9, %rcx
               	shlq	%rcx
               	incl	%esi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	cmpl	$0x3, %ecx
               	jb	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incq	%rax
               	testq	%rax, %rax
               	sete	%cl
               	movzbq	%cl, %rcx
               	addq	%rcx, %rdx
               	cmpq	%rdx, 0x18(%rsp)
               	jne	<addr>
               	cmpq	%rax, 0x20(%rsp)
               	jne	<addr>
               	cmpl	$-0x1, 0x28(%rsp)
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x38, %rsp
               	retq
