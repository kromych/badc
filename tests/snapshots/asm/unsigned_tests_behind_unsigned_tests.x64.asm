
unsigned_tests_behind_unsigned_tests.x64:	file format elf64-x86-64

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

<at_least_4>:
               	cmpq	$0x4, %rdi
               	jb	<addr>
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %rax
               	shlq	$0x4, %rax
               	orq	$0xe, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	orq	$0x40, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xa, %rdx
               	orq	%rdx, %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	testl	%edi, %edi
               	sete	%al
               	movzbq	%al, %rax
               	testl	%edi, %edi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	leal	0x1(%rdi), %ecx
               	cmpl	%edi, %ecx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rdi), %rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<at_least_4_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	cmpq	$0x4, %rdi
               	cmovbq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<above_3>:
               	cmpq	$0x3, %rdi
               	jbe	<addr>
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %rax
               	shlq	$0x4, %rax
               	orq	$0xe, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	orq	$0x40, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xa, %rdx
               	orq	%rdx, %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	testl	%edi, %edi
               	sete	%al
               	movzbq	%al, %rax
               	testl	%edi, %edi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	leal	0x1(%rdi), %ecx
               	cmpl	%edi, %ecx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rdi), %rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<above_3_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	cmpq	$0x3, %rdi
               	cmovbeq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<below_4>:
               	cmpq	$0x4, %rdi
               	jae	<addr>
               	testl	%edi, %edi
               	sete	%al
               	movzbq	%al, %rax
               	testl	%edi, %edi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	leal	0x1(%rdi), %ecx
               	cmpl	%edi, %ecx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rdi), %rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %rax
               	shlq	$0x4, %rax
               	orq	$0xe, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	orq	$0x40, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xa, %rdx
               	orq	%rdx, %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	shrq	$0x3f, %rdi
               	shlq	$0xf, %rdi
               	orq	%rdi, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<below_4_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	cmpq	$0x4, %rdi
               	cmovaeq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<above_a_negative>:
               	cmpq	$-0x3, %rdi
               	jbe	<addr>
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %rax
               	shlq	$0x4, %rax
               	orq	$0xe, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	orq	$0x40, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xa, %rdx
               	orq	%rdx, %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rcx
               	cmpq	%rdi, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rdi), %rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	leaq	-0x4(%rdi), %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	leaq	0x3(%rdi), %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	shrq	$0x3f, %rdi
               	shlq	$0xf, %rdi
               	orq	%rdi, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<above_a_negative_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	cmpq	$-0x3, %rdi
               	cmovbeq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<at_least_2_63>:
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	movq	%rdi, %rax
               	cmpq	%r11, %rdi
               	jb	<addr>
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %rax
               	shlq	$0x4, %rax
               	orq	$0xe, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	orq	$0x40, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xa, %rdx
               	orq	%rdx, %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rcx
               	cmpq	%rdi, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rdi), %rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	leaq	-0x4(%rdi), %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	leaq	0x3(%rdi), %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	shrq	$0x3f, %rdi
               	shlq	$0xf, %rdi
               	orq	%rdi, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<at_least_2_63_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	movq	%rdi, %rdx
               	cmpq	%r11, %rdi
               	cmovbq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<less>:
               	cmpq	%rsi, %rdi
               	jae	<addr>
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rcx
               	cmpq	%rdi, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rdi), %rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	leaq	-0x4(%rdi), %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	leaq	0x3(%rdi), %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	orq	$0x200, %rax            # imm = 0x200
               	orq	$0x400, %rax            # imm = 0x400
               	orq	$0x800, %rax            # imm = 0x800
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %r8
               	shlq	$0x4, %r8
               	orq	%r8, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rdi), %rdx
               	cmpq	$0x3, %rdx
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x6, %rdx
               	orq	%rdx, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xa, %rdx
               	orq	%rdx, %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	shrq	$0x3f, %rdi
               	shlq	$0xf, %rdi
               	orq	%rdi, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<less_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	cmpq	%rsi, %rdi
               	cmovaeq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<at_most>:
               	cmpq	%rsi, %rdi
               	ja	<addr>
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %r8
               	shlq	$0x4, %r8
               	orq	%r8, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rdi), %rdx
               	cmpq	$0x3, %rdx
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x6, %rdx
               	orq	%rdx, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	orq	$0x200, %rax            # imm = 0x200
               	cmpq	%rsi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xa, %rdx
               	orq	%rdx, %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	cmpq	$0x3, %rdi
               	seta	%al
               	movzbq	%al, %rax
               	shlq	$0x2, %rax
               	orq	$0x2, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %r8
               	shlq	$0x4, %r8
               	orq	%r8, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rdi), %rdx
               	cmpq	$0x3, %rdx
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x6, %rdx
               	orq	%rdx, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	orq	$0x400, %rax            # imm = 0x400
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	shrq	$0x3f, %rdi
               	shlq	$0xf, %rdi
               	orq	%rdi, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<at_most_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	cmpq	%rsi, %rdi
               	cmovaq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<equal>:
               	cmpq	%rsi, %rdi
               	jne	<addr>
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %r8
               	shlq	$0x4, %r8
               	orq	%r8, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rdi), %rdx
               	cmpq	$0x3, %rdx
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x6, %rdx
               	orq	%rdx, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	orq	$0x200, %rax            # imm = 0x200
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %r8
               	shlq	$0x4, %r8
               	orq	%r8, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rdi), %rdx
               	cmpq	$0x3, %rdx
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x6, %rdx
               	orq	%rdx, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	orq	$0x400, %rax            # imm = 0x400
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	shrq	$0x3f, %rdi
               	shlq	$0xf, %rdi
               	orq	%rdi, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<equal_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	cmpq	%rsi, %rdi
               	cmovneq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<not_zero>:
               	testq	%rdi, %rdi
               	je	<addr>
               	cmpq	$0x3, %rdi
               	seta	%al
               	movzbq	%al, %rax
               	shlq	$0x2, %rax
               	orq	$0x2, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %r8
               	shlq	$0x4, %r8
               	orq	%r8, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rdi), %rdx
               	cmpq	$0x3, %rdx
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x6, %rdx
               	orq	%rdx, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xa, %rdx
               	orq	%rdx, %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	cmpq	%rsi, %rdi
               	setne	%al
               	movzbq	%al, %rax
               	shlq	$0xa, %rax
               	orq	$0x261, %rax            # imm = 0x261
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<not_zero_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	testq	%rdi, %rdi
               	cmoveq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<not_all_ones>:
               	cmpq	$-0x1, %rdi
               	je	<addr>
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rcx
               	cmpq	%rdi, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rdi), %rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	leaq	-0x4(%rdi), %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	leaq	0x3(%rdi), %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	cmpq	%rsi, %rdi
               	setbe	%al
               	movzbq	%al, %rax
               	shlq	$0x9, %rax
               	orq	$0x5e, %rax
               	cmpq	%rsi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	orq	$0x2000, %rax           # imm = 0x2000
               	orq	$0x4000, %rax           # imm = 0x4000
               	shrq	$0x3f, %rdi
               	shlq	$0xf, %rdi
               	orq	%rdi, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<not_all_ones_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	cmpq	$-0x1, %rdi
               	cmoveq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<next_not_zero>:
               	leaq	0x1(%rdi), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	%rdx
               	orq	%rdx, %rax
               	cmpq	$0x3, %rdi
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x2, %rdx
               	orq	%rdx, %rax
               	cmpq	$0x4, %rdi
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x3, %rdx
               	orq	%rdx, %rax
               	cmpq	%rdi, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rdi), %rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	leaq	-0x4(%rdi), %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	leaq	0x3(%rdi), %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	cmpq	%rsi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	cmpq	%rsi, %rdi
               	setbe	%al
               	movzbq	%al, %rax
               	shlq	$0x9, %rax
               	orq	$0x5e, %rax
               	cmpq	%rsi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	testq	%rsi, %rsi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	leaq	-0x1(%rsi), %rcx
               	cmpq	%rsi, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	orq	$0x2000, %rax           # imm = 0x2000
               	orq	$0x4000, %rax           # imm = 0x4000
               	shrq	$0x3f, %rdi
               	shlq	$0xf, %rdi
               	orq	%rdi, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<next_not_zero_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rcx
               	movabsq	$0x10000000000, %rdx    # imm = 0x10000000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmoveq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq

<signed_less>:
               	cmpq	%rsi, %rdi
               	jge	<addr>
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %r8
               	shlq	$0x4, %r8
               	orq	%r8, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rdi), %rdx
               	cmpq	$0x3, %rdx
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x6, %rdx
               	orq	%rdx, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	orq	$0x400, %rax            # imm = 0x400
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	retq
               	testq	%rdi, %rdi
               	sete	%al
               	movzbq	%al, %rax
               	testq	%rdi, %rdi
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	cmpq	$0x3, %rdi
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	cmpq	$0x4, %rdi
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	leaq	0x1(%rdi), %rdx
               	cmpq	$-0x1, %rdi
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %r8
               	shlq	$0x4, %r8
               	orq	%r8, %rax
               	cmpq	%rdi, %rdx
               	seta	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x5, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rdi), %rdx
               	cmpq	$0x3, %rdx
               	setae	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x6, %rdx
               	orq	%rdx, %rax
               	leaq	-0x4(%rdi), %rdx
               	cmpq	$0xa, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rax
               	leaq	0x3(%rdi), %rdx
               	cmpq	$0x7, %rdx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x9, %rdx
               	orq	%rdx, %rax
               	cmpq	%rsi, %rdi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xa, %rdx
               	orq	%rdx, %rax
               	testq	%rsi, %rsi
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xb, %rdx
               	orq	%rdx, %rax
               	leaq	-0x1(%rsi), %rdx
               	cmpq	%rsi, %rdx
               	setb	%dl
               	movzbq	%dl, %rdx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rax
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	testq	%rdi, %rdi
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	shrq	$0x3f, %rdi
               	shlq	$0xf, %rdi
               	orq	%rdi, %rax
               	leaq	0x1(%rsi), %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %r11    # imm = 0x10000000000
               	orq	%r11, %rax
               	retq

<signed_less_ref>:
               	subq	$0x18, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x8(%rsp)
               	movq	(%rsp), %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x3, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$0x4, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	incq	%rcx
               	movq	(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	seta	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	decq	%rcx
               	cmpq	$0x3, %rcx
               	setae	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x6, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	subq	$0x4, %rcx
               	cmpq	$0xa, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	$0x7, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x9, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xa, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xb, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	decq	%rcx
               	movq	0x8(%rsp), %rdx
               	cmpq	%rdx, %rcx
               	setb	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xc, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	cmpq	$-0x1, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xd, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shlq	$0xe, %rcx
               	orq	%rcx, %rax
               	movq	(%rsp), %rcx
               	shrq	$0x3f, %rcx
               	shlq	$0xf, %rcx
               	orq	%rcx, %rax
               	movq	0x8(%rsp), %rcx
               	incq	%rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x10, %rcx
               	orq	%rcx, %rax
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	orq	%rax, %rcx
               	cmpq	%rsi, %rdi
               	cmovgeq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<set>:
               	movq	$0x1, <rip> # <addr>
               	retq

<reread>:
               	pushq	%rbx
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x4, %rax
               	jae	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
               	cmpq	$0x2, %rax
               	setb	%bl
               	movzbq	%bl, %rbx
               	movl	$0x1, %edi
               	callq	<addr>
               	shll	%ebx
               	cmpq	$0x2, <rip> # <addr>
               	setb	%al
               	movzbq	%al, %rax
               	addl	%ebx, %eax
               	popq	%rbx
               	retq

<main>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r10d, %r10d
               	movq	%r10, 0x38(%rsp)
               	movq	0x38(%rsp), %rbp
               	xorl	%ebx, %ebx
               	movq	0x38(%rsp), %r14
               	imulq	$0x18, %r14, %r14
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x190, %ebx            # imm = 0x190
               	jge	<addr>
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0xccccccd, %rbx, %rax  # imm = 0xCCCCCCD
               	shrq	$0x20, %rax
               	movq	(%rcx,%rax,8), %r15
               	imulq	$0x14, %rax, %rax
               	movq	%rbx, %rdx
               	subq	%rax, %rdx
               	movq	(%rcx,%rdx,8), %r13
               	leaq	<rip>, %rax # <addr>
               	addq	%r14, %rax
               	movq	%r15, %rdi
               	movq	%r13, %rsi
               	callq	*0x8(%rax)
               	movq	%rax, %r12
               	leaq	<rip>, %rax # <addr>
               	addq	%r14, %rax
               	movq	%r15, %rdi
               	movq	%r13, %rsi
               	callq	*0x10(%rax)
               	movq	%rax, %r9
               	cmpq	%r9, %r12
               	je	<addr>
               	leaq	<rip>, %rax # <addr>
               	addq	%r14, %rax
               	movq	(%rax), %rsi
               	movq	%r15, %rdx
               	movq	%r12, %r8
               	movq	%r13, %rcx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	incl	%ebp
               	jmp	<addr>
               	addq	$0x1, %cs:0x38(%rsp)
               	movq	0x38(%rsp), %rax
               	cmpl	$0xc, %eax
               	jl	<addr>
               	movq	$0x4, <rip> # <addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	incl	%ebp
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	testl	%ebp, %ebp
               	setne	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
