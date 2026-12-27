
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
               	subq	$0x18, %rsp
               	movq	%rdi, %rax
               	xorl	%ecx, %ecx
               	leaq	(%rsp), %rdx
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rdx)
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
               	movzbq	0x5(%rsi), %rsi
               	shlq	$0x28, %rsi
               	orq	%rsi, %rdx
               	movzbq	0x6(%rsp), %rsi
               	shlq	$0x30, %rsi
               	orq	%rsi, %rdx
               	movzbq	0x7(%rsp), %rsi
               	shlq	$0x38, %rsi
               	orq	%rsi, %rdx
               	movzbq	0x8(%rsp), %rsi
               	orl	%esi, %ecx
               	movzbq	0x9(%rsp), %rsi
               	shll	$0x8, %esi
               	orl	%esi, %ecx
               	movzbq	0xa(%rsp), %rsi
               	shll	$0x10, %esi
               	orl	%esi, %ecx
               	movzbq	0xb(%rsp), %rsi
               	shll	$0x18, %esi
               	orl	%esi, %ecx
               	movzbq	0xc(%rsp), %rsi
               	shlq	$0x20, %rsi
               	orl	%esi, %ecx
               	movzbq	0xd(%rsp), %rsi
               	shlq	$0x28, %rsi
               	orl	%esi, %ecx
               	movzbq	0xe(%rsp), %rsi
               	shlq	$0x30, %rsi
               	orl	%esi, %ecx
               	movzbq	0xf(%rsp), %rsi
               	shlq	$0x38, %rsi
               	orl	%esi, %ecx
               	xorl	%esi, %esi
               	andq	$0x7fff, %rcx           # imm = 0x7FFF
               	leaq	-0x3fff(%rcx), %rdi
               	testq	%rcx, %rcx
               	cmoveq	%rsi, %rdi
               	movq	%rsi, (%rax)
               	movq	%rdx, 0x8(%rax)
               	movl	%edi, %ecx
               	movq	%rcx, 0x10(%rax)
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x48, %rsp
               	leaq	0x10(%rsp), %rdi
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
               	movq	%rdx, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movl	$0xfffffffc, %eax       # imm = 0xFFFFFFFC
               	movq	%rax, 0x38(%rsp)
               	cmpq	%rdx, 0x10(%rsp)
               	jne	<addr>
               	movq	0x18(%rsp), %rax
               	cmpq	0x30(%rsp), %rax
               	jne	<addr>
               	cmpl	$-0x4, 0x20(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x28(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	0x28(%rsp), %r10
               	movq	0x30(%rsp), %r11
               	movl	0x38(%rsp), %r9d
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
               	movq	%rdx, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movl	$0xfffffffc, %eax       # imm = 0xFFFFFFFC
               	movq	%rax, 0x38(%rsp)
               	cmpq	%rdx, %r10
               	jne	<addr>
               	cmpq	0x30(%rsp), %r11
               	jne	<addr>
               	movq	0x8(%rsp), %rax
               	cmpl	$-0x4, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rdi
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
               	movq	%rdx, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movl	$0xfffffffe, %eax       # imm = 0xFFFFFFFE
               	movq	%rax, 0x38(%rsp)
               	cmpq	%rdx, 0x10(%rsp)
               	jne	<addr>
               	movq	0x18(%rsp), %rax
               	cmpq	0x30(%rsp), %rax
               	jne	<addr>
               	cmpl	$-0x2, 0x20(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x8, %edx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rsi
               	shlq	%rcx
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rcx
               	shlq	%rax
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	leaq	-0x5(%rdx), %r9
               	cmpl	$0x5, %edx
               	cmovaeq	%r8, %rax
               	cmovaeq	%r9, %rdx
               	shlq	%rdx
               	incl	%esi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	cmpl	$0x5, %edx
               	jb	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incq	%rax
               	testq	%rax, %rax
               	sete	%dl
               	movzbq	%dl, %rdx
               	addq	%rdx, %rcx
               	movq	%rcx, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movl	$0xfffffffc, %eax       # imm = 0xFFFFFFFC
               	movq	%rax, 0x38(%rsp)
               	cmpq	%rcx, 0x10(%rsp)
               	jne	<addr>
               	movq	0x18(%rsp), %rax
               	cmpq	0x30(%rsp), %rax
               	jne	<addr>
               	cmpl	$-0x4, 0x20(%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	$0x0, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	$0x1, 0x38(%rsp)
               	cmpq	$0x0, 0x10(%rsp)
               	jne	<addr>
               	movq	0x18(%rsp), %rax
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpl	$0x1, 0x20(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x28(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x28(%rsp)
               	jne	<addr>
               	cmpq	$-0x1, 0x30(%rsp)
               	jne	<addr>
               	cmpl	$0x3fff, 0x38(%rsp)     # imm = 0x3FFF
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x28(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x28(%rsp)
               	jne	<addr>
               	movq	0x30(%rsp), %rax
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpl	$-0x3f, 0x38(%rsp)
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x28(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x28(%rsp)
               	jne	<addr>
               	movq	0x30(%rsp), %rax
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpl	$0xffffc002, 0x38(%rsp) # imm = 0xFFFFC002
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x28(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x28(%rsp)
               	movq	0x30(%rsp), %rcx
               	movl	0x38(%rsp), %edx
               	jne	<addr>
               	cmpq	$0x1, %rcx
               	jne	<addr>
               	testl	%edx, %edx
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x8, %eax
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	movq	%rcx, %rsi
               	shlq	%rdx
               	movq	%rcx, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rdx
               	shlq	%rcx
               	movq	%rcx, %r8
               	orq	$0x1, %r8
               	leaq	-0x5(%rax), %r9
               	cmpl	$0x5, %eax
               	cmovaeq	%r8, %rcx
               	cmovaeq	%r9, %rax
               	shlq	%rax
               	incl	%esi
               	cmpl	$0x35, %esi
               	jl	<addr>
               	cmpl	$0x5, %eax
               	jb	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	testb	$0x1, %cl
               	je	<addr>
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%al
               	movzbq	%al, %rax
               	addq	%rax, %rdx
               	movq	%rdx, 0x28(%rsp)
               	movq	%rcx, 0x30(%rsp)
               	movl	$0xfffffffc, %eax       # imm = 0xFFFFFFFC
               	movq	%rax, 0x38(%rsp)
               	movq	%rcx, (%rsp)
               	leaq	0x28(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	(%rsp), %rcx
               	movq	0x30(%rsp), %rax
               	movl	0x38(%rsp), %edx
               	shlq	$0xb, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$-0x4, %edx
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x48, %rsp
               	retq
               	movq	$0x0, 0x28(%rsp)
               	movq	$-0x1, 0x30(%rsp)
               	movq	$0x3f, 0x38(%rsp)
               	leaq	0x28(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x0, 0x28(%rsp)
               	jne	<addr>
               	cmpq	$-0x1, 0x30(%rsp)
               	jne	<addr>
               	cmpl	$0x3f, 0x38(%rsp)
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x48, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x8, %edx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rsi
               	shlq	%rcx
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rcx
               	shlq	%rax
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	leaq	-0x5(%rdx), %r9
               	cmpl	$0x5, %edx
               	cmovaeq	%r8, %rax
               	cmovaeq	%r9, %rdx
               	shlq	%rdx
               	incl	%esi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	cmpl	$0x5, %edx
               	jb	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incq	%rax
               	testq	%rax, %rax
               	sete	%dl
               	movzbq	%dl, %rdx
               	addq	%rdx, %rcx
               	movq	%rcx, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movl	$0xfffffffc, %eax       # imm = 0xFFFFFFFC
               	movq	%rax, 0x38(%rsp)
               	cmpq	%rcx, 0x10(%rsp)
               	jne	<addr>
               	movq	0x18(%rsp), %rax
               	cmpq	0x30(%rsp), %rax
               	jne	<addr>
               	cmpl	$-0x4, 0x20(%rsp)
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x10(%rax), %rsi
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	movl	$0x4, %edx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rsi
               	shlq	%rcx
               	movq	%rax, %rdi
               	shrq	$0x3f, %rdi
               	orq	%rdi, %rcx
               	shlq	%rax
               	movq	%rax, %r8
               	orq	$0x1, %r8
               	leaq	-0x3(%rdx), %r9
               	cmpl	$0x3, %edx
               	cmovaeq	%r8, %rax
               	cmovaeq	%r9, %rdx
               	shlq	%rdx
               	incl	%esi
               	cmpl	$0x40, %esi
               	jl	<addr>
               	cmpl	$0x3, %edx
               	jb	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incq	%rax
               	testq	%rax, %rax
               	sete	%dl
               	movzbq	%dl, %rdx
               	addq	%rdx, %rcx
               	movq	%rcx, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	movq	%rax, 0x38(%rsp)
               	cmpq	%rcx, 0x10(%rsp)
               	jne	<addr>
               	movq	0x18(%rsp), %rax
               	cmpq	0x30(%rsp), %rax
               	jne	<addr>
               	cmpl	$-0x1, 0x20(%rsp)
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
