
divisions_that_round_down.x64:	file format elf64-x86-64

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

<div_i1>:
               	movq	%rdi, %rax
               	retq

<mod_i1>:
               	xorl	%eax, %eax
               	retq

<pos_i1>:
               	xorl	%eax, %eax
               	retq

<div_i2>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rdx
               	shrq	$0x3f, %rdx
               	leaq	(%rdi,%rdx), %rcx
               	movq	%rcx, %rax
               	sarq	%rax
               	andl	$0x1, %ecx
               	subl	%edx, %ecx
               	testl	%ecx, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	subl	%ecx, %eax
               	retq

<mod_i2>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	leal	(%rdi,%rcx), %eax
               	andl	$0x1, %eax
               	subl	%ecx, %eax
               	testl	%eax, %eax
               	setl	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	andl	$0x2, %ecx
               	addl	%ecx, %eax
               	retq

<pos_i2>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0x1, %rax
               	subq	%rcx, %rax
               	movl	$0x1, %ecx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	retq

<div_i8>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rdx
               	shrq	$0x3d, %rdx
               	leaq	(%rdi,%rdx), %rcx
               	movq	%rcx, %rax
               	sarq	$0x3, %rax
               	andl	$0x7, %ecx
               	subl	%edx, %ecx
               	testl	%ecx, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	subl	%ecx, %eax
               	retq

<mod_i8>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x3d, %rcx
               	leal	(%rdi,%rcx), %eax
               	andl	$0x7, %eax
               	subl	%ecx, %eax
               	testl	%eax, %eax
               	setl	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	andl	$0x8, %ecx
               	addl	%ecx, %eax
               	retq

<pos_i8>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x3d, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0x7, %rax
               	subq	%rcx, %rax
               	leaq	0x8(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	retq

<div_i10>:
               	movslq	%edi, %rdi
               	imulq	$0x66666667, %rdi, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addl	%ecx, %eax
               	imull	$0xa, %eax, %ecx
               	subl	%ecx, %edi
               	testl	%edi, %edi
               	setl	%cl
               	movzbq	%cl, %rcx
               	subl	%ecx, %eax
               	retq

<mod_i10>:
               	movslq	%edi, %rdi
               	imulq	$0x66666667, %rdi, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addl	%ecx, %eax
               	imull	$0xa, %eax, %eax
               	subl	%eax, %edi
               	testl	%edi, %edi
               	setl	%al
               	movzbq	%al, %rax
               	negl	%eax
               	andl	$0xa, %eax
               	addl	%edi, %eax
               	retq

<pos_i10>:
               	movslq	%edi, %rdi
               	imulq	$0x66666667, %rdi, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rcx, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rdi
               	leaq	0xa(%rdi), %rax
               	testl	%edi, %edi
               	cmovgeq	%rdi, %rax
               	retq

<div_i30>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rdx
               	shrq	$0x22, %rdx
               	leaq	(%rdi,%rdx), %rcx
               	movq	%rcx, %rax
               	sarq	$0x1e, %rax
               	andl	$0x3fffffff, %ecx       # imm = 0x3FFFFFFF
               	subl	%edx, %ecx
               	testl	%ecx, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	subl	%ecx, %eax
               	retq

<mod_i30>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x22, %rcx
               	leal	(%rdi,%rcx), %eax
               	andl	$0x3fffffff, %eax       # imm = 0x3FFFFFFF
               	subl	%ecx, %eax
               	testl	%eax, %eax
               	setl	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	andl	$0x40000000, %ecx       # imm = 0x40000000
               	addl	%ecx, %eax
               	retq

<pos_i30>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x22, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0x3fffffff, %rax       # imm = 0x3FFFFFFF
               	subq	%rcx, %rax
               	leaq	0x40000000(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	retq

<div_im8>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rdx
               	shrq	$0x3d, %rdx
               	leaq	(%rdi,%rdx), %rcx
               	movq	%rcx, %rax
               	sarq	$0x3, %rax
               	negl	%eax
               	andl	$0x7, %ecx
               	subl	%edx, %ecx
               	testl	%ecx, %ecx
               	setne	%dl
               	movzbq	%dl, %rdx
               	xorl	$-0x8, %ecx
               	testl	%ecx, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %edx
               	subl	%edx, %eax
               	retq

<mod_im8>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x3d, %rcx
               	leal	(%rdi,%rcx), %eax
               	andl	$0x7, %eax
               	subl	%ecx, %eax
               	testl	%eax, %eax
               	setne	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	xorl	$-0x8, %edx
               	testl	%edx, %edx
               	setl	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %ecx
               	negl	%ecx
               	andl	$-0x8, %ecx
               	addl	%ecx, %eax
               	retq

<pos_im8>:
               	movslq	%edi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x3d, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0x7, %rax
               	subq	%rcx, %rax
               	leaq	-0x8(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	retq

<div_im10>:
               	movslq	%edi, %rdi
               	imulq	$0x66666667, %rdi, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addl	%ecx, %eax
               	negl	%eax
               	imull	$-0xa, %eax, %ecx
               	subl	%ecx, %edi
               	testl	%edi, %edi
               	setne	%cl
               	movzbq	%cl, %rcx
               	xorl	$-0xa, %edi
               	testl	%edi, %edi
               	setl	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %ecx
               	subl	%ecx, %eax
               	retq

<mod_im10>:
               	movslq	%edi, %rdi
               	imulq	$0x66666667, %rdi, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addl	%ecx, %eax
               	negl	%eax
               	imull	$-0xa, %eax, %eax
               	subl	%eax, %edi
               	testl	%edi, %edi
               	setne	%al
               	movzbq	%al, %rax
               	movl	%edi, %ecx
               	xorl	$-0xa, %ecx
               	testl	%ecx, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	negl	%eax
               	andl	$-0xa, %eax
               	addl	%edi, %eax
               	retq

<pos_im10>:
               	movslq	%edi, %rdi
               	imulq	$0x66666667, %rdi, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rcx, %rax
               	negq	%rax
               	imulq	$-0xa, %rax, %rax
               	subq	%rax, %rdi
               	leaq	-0xa(%rdi), %rax
               	testl	%edi, %edi
               	cmovgeq	%rdi, %rax
               	retq

<div_l2>:
               	movq	%rdi, %rdx
               	shrq	$0x3f, %rdx
               	leaq	(%rdi,%rdx), %rcx
               	movq	%rcx, %rax
               	sarq	%rax
               	andl	$0x1, %ecx
               	subl	%edx, %ecx
               	testl	%ecx, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	subq	%rcx, %rax
               	retq

<mod_l2>:
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0x1, %rax
               	subq	%rcx, %rax
               	testl	%eax, %eax
               	setl	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	andq	$0x2, %rcx
               	addq	%rcx, %rax
               	retq

<pos_l2>:
               	movq	%rdi, %rcx
               	shrq	$0x3f, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0x1, %rax
               	subq	%rcx, %rax
               	movl	$0x1, %ecx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	retq

<div_l4096>:
               	movq	%rdi, %rdx
               	sarq	$0x3f, %rdx
               	shrq	$0x34, %rdx
               	leaq	(%rdi,%rdx), %rcx
               	movq	%rcx, %rax
               	sarq	$0xc, %rax
               	andl	$0xfff, %ecx            # imm = 0xFFF
               	subl	%edx, %ecx
               	testl	%ecx, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	subq	%rcx, %rax
               	retq

<mod_l4096>:
               	movq	%rdi, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x34, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0xfff, %rax            # imm = 0xFFF
               	subq	%rcx, %rax
               	testl	%eax, %eax
               	setl	%cl
               	movzbq	%cl, %rcx
               	negl	%ecx
               	andq	$0x1000, %rcx           # imm = 0x1000
               	addq	%rcx, %rax
               	retq

<pos_l4096>:
               	movq	%rdi, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x34, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0xfff, %rax            # imm = 0xFFF
               	subq	%rcx, %rax
               	leaq	0x1000(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	retq

<div_l62>:
               	movq	%rdi, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x2, %rcx
               	leaq	(%rdi,%rcx), %rdx
               	movq	%rdx, %rax
               	sarq	$0x3e, %rax
               	movabsq	$0x3fffffffffffffff, %r11 # imm = 0x3FFFFFFFFFFFFFFF
               	andq	%r11, %rdx
               	subq	%rcx, %rdx
               	testq	%rdx, %rdx
               	setl	%cl
               	movzbq	%cl, %rcx
               	subq	%rcx, %rax
               	retq

<mod_l62>:
               	movq	%rdi, %rax
               	sarq	$0x3f, %rax
               	shrq	$0x2, %rax
               	leaq	(%rdi,%rax), %rcx
               	movabsq	$0x3fffffffffffffff, %r11 # imm = 0x3FFFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	subq	%rax, %rcx
               	testq	%rcx, %rcx
               	setl	%al
               	movzbq	%al, %rax
               	negq	%rax
               	movabsq	$0x4000000000000000, %r11 # imm = 0x4000000000000000
               	andq	%r11, %rax
               	addq	%rcx, %rax
               	retq

<pos_l62>:
               	movq	%rdi, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x2, %rcx
               	leaq	(%rdi,%rcx), %rax
               	movabsq	$0x3fffffffffffffff, %r11 # imm = 0x3FFFFFFFFFFFFFFF
               	andq	%r11, %rax
               	subq	%rcx, %rax
               	movabsq	$0x4000000000000000, %rcx # imm = 0x4000000000000000
               	addq	%rax, %rcx
               	testq	%rax, %rax
               	cmovlq	%rcx, %rax
               	retq

<div_l1000>:
               	movabsq	$0x20c49ba5e353f7cf, %rcx # imm = 0x20C49BA5E353F7CF
               	movq	%rdi, %rax
               	imulq	%rcx
               	sarq	$0x7, %rdx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	addq	%rdx, %rax
               	imull	$0x3e8, %eax, %ecx      # imm = 0x3E8
               	subl	%ecx, %edi
               	testl	%edi, %edi
               	setl	%cl
               	movzbq	%cl, %rcx
               	subq	%rcx, %rax
               	retq

<mod_l1000>:
               	movabsq	$0x20c49ba5e353f7cf, %rcx # imm = 0x20C49BA5E353F7CF
               	movq	%rdi, %rax
               	imulq	%rcx
               	sarq	$0x7, %rdx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	addq	%rdx, %rax
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	subq	%rax, %rdi
               	testl	%edi, %edi
               	setl	%al
               	movzbq	%al, %rax
               	negl	%eax
               	andq	$0x3e8, %rax            # imm = 0x3E8
               	addq	%rdi, %rax
               	retq

<pos_l1000>:
               	movabsq	$0x20c49ba5e353f7cf, %rcx # imm = 0x20C49BA5E353F7CF
               	movq	%rdi, %rax
               	imulq	%rcx
               	sarq	$0x7, %rdx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	addq	%rdx, %rax
               	imulq	$0x3e8, %rax, %rax      # imm = 0x3E8
               	subq	%rax, %rdi
               	leaq	0x3e8(%rdi), %rax
               	testl	%edi, %edi
               	cmovgeq	%rdi, %rax
               	retq

<div_lm16>:
               	movq	%rdi, %rdx
               	sarq	$0x3f, %rdx
               	shrq	$0x3c, %rdx
               	leaq	(%rdi,%rdx), %rcx
               	movq	%rcx, %rax
               	sarq	$0x4, %rax
               	negq	%rax
               	andl	$0xf, %ecx
               	subl	%edx, %ecx
               	testl	%ecx, %ecx
               	setne	%dl
               	movzbq	%dl, %rdx
               	xorl	$-0x10, %ecx
               	testl	%ecx, %ecx
               	setl	%cl
               	movzbq	%cl, %rcx
               	andq	%rcx, %rdx
               	subq	%rdx, %rax
               	retq

<mod_lm16>:
               	movq	%rdi, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x3c, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0xf, %rax
               	subq	%rcx, %rax
               	testl	%eax, %eax
               	setne	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	xorl	$-0x10, %edx
               	testl	%edx, %edx
               	setl	%dl
               	movzbq	%dl, %rdx
               	andq	%rdx, %rcx
               	negq	%rcx
               	andq	$-0x10, %rcx
               	addq	%rcx, %rax
               	retq

<pos_lm16>:
               	movq	%rdi, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x3c, %rcx
               	leal	(%rdi,%rcx), %eax
               	andq	$0xf, %rax
               	subq	%rcx, %rax
               	leaq	-0x10(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	retq

<main>:
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r14d, %r14d
               	movq	$-0x2d, %rbp
               	jmp	<addr>
               	addl	%r14d, %eax
               	leal	(%r12,%rax), %r14d
               	incq	%rbp
               	cmpl	$0x35, %ebp
               	jge	<addr>
               	cmpl	$0x2d, %ebp
               	jge	<addr>
               	movq	%rbp, %rbx
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r8
               	nopw	(%rax,%rax)
               	cmpl	%ebx, %r15d
               	jne	<addr>
               	testl	%r13d, %r13d
               	jne	<addr>
               	testl	%r8d, %r8d
               	jne	<addr>
               	xorl	%r15d, %r15d
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r12
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r8
               	movq	%rbx, %rdx
               	shrq	$0x3f, %rdx
               	leaq	(%rbx,%rdx), %rcx
               	movq	%rcx, %rax
               	andq	$0x1, %rax
               	subq	%rdx, %rax
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	setl	%sil
               	movzbq	%sil, %rsi
               	testl	%eax, %eax
               	cmovneq	%rsi, %rdx
               	sarq	%rcx
               	subl	%edx, %ecx
               	cmpl	%ecx, %r13d
               	jne	<addr>
               	movl	$0x2, %ecx
               	xorl	%esi, %esi
               	testq	%rdx, %rdx
               	cmoveq	%rsi, %rcx
               	addl	%eax, %ecx
               	cmpl	%ecx, %r12d
               	jne	<addr>
               	movl	$0x1, %ecx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	xorl	%eax, %eax
               	leal	(%r15,%rax), %r12d
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r8
               	movq	%rbx, %rdx
               	shrq	$0x3d, %rdx
               	leaq	(%rbx,%rdx), %rcx
               	movq	%rcx, %rax
               	andq	$0x7, %rax
               	subq	%rdx, %rax
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	setl	%sil
               	movzbq	%sil, %rsi
               	testl	%eax, %eax
               	cmovneq	%rsi, %rdx
               	sarq	$0x3, %rcx
               	subl	%edx, %ecx
               	cmpl	%ecx, %r15d
               	jne	<addr>
               	movl	$0x8, %ecx
               	xorl	%esi, %esi
               	testq	%rdx, %rdx
               	cmoveq	%rsi, %rcx
               	addl	%eax, %ecx
               	cmpl	%ecx, %r13d
               	jne	<addr>
               	leaq	0x8(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	xorl	%eax, %eax
               	addl	%eax, %r12d
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r8
               	imulq	$0x66666667, %rbx, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rax, %rcx
               	imulq	$0xa, %rcx, %rdx
               	movq	%rbx, %rax
               	subq	%rdx, %rax
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	setl	%sil
               	movzbq	%sil, %rsi
               	testl	%eax, %eax
               	cmovneq	%rsi, %rdx
               	subl	%edx, %ecx
               	cmpl	%ecx, %r15d
               	jne	<addr>
               	movl	$0xa, %ecx
               	xorl	%esi, %esi
               	testq	%rdx, %rdx
               	cmoveq	%rsi, %rcx
               	addl	%eax, %ecx
               	cmpl	%ecx, %r13d
               	jne	<addr>
               	leaq	0xa(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	xorl	%eax, %eax
               	addl	%eax, %r12d
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r8
               	movq	%rbx, %rdx
               	shrq	$0x22, %rdx
               	leaq	(%rbx,%rdx), %rcx
               	movq	%rcx, %rax
               	andq	$0x3fffffff, %rax       # imm = 0x3FFFFFFF
               	subq	%rdx, %rax
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	setl	%sil
               	movzbq	%sil, %rsi
               	testl	%eax, %eax
               	cmovneq	%rsi, %rdx
               	sarq	$0x1e, %rcx
               	subl	%edx, %ecx
               	cmpl	%ecx, %r15d
               	jne	<addr>
               	movl	$0x40000000, %ecx       # imm = 0x40000000
               	xorl	%esi, %esi
               	testq	%rdx, %rdx
               	cmoveq	%rsi, %rcx
               	addl	%eax, %ecx
               	cmpl	%ecx, %r13d
               	jne	<addr>
               	leaq	0x40000000(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	xorl	%eax, %eax
               	addl	%r12d, %eax
               	leal	(%r14,%rax), %r12d
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r14
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r8
               	movq	%rbx, %rdx
               	shrq	$0x3d, %rdx
               	leaq	(%rbx,%rdx), %rcx
               	movq	%rcx, %rax
               	andq	$0x7, %rax
               	subq	%rdx, %rax
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	setl	%sil
               	movzbq	%sil, %rsi
               	cmpl	$0x1, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	testl	%eax, %eax
               	cmovneq	%rsi, %rdx
               	sarq	$0x3, %rcx
               	negl	%ecx
               	subl	%edx, %ecx
               	cmpl	%ecx, %r14d
               	jne	<addr>
               	movq	$-0x8, %rcx
               	xorl	%esi, %esi
               	testq	%rdx, %rdx
               	cmoveq	%rsi, %rcx
               	addl	%eax, %ecx
               	cmpl	%ecx, %r15d
               	jne	<addr>
               	leaq	-0x8(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	xorl	%r14d, %r14d
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r15
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r8
               	imulq	$0x66666667, %rbx, %rax # imm = 0x66666667
               	sarq	$0x22, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rcx, %rax
               	movq	%rax, %rcx
               	negq	%rcx
               	imulq	$-0xa, %rcx, %rdx
               	movq	%rbx, %rax
               	subq	%rdx, %rax
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	setl	%sil
               	movzbq	%sil, %rsi
               	cmpl	$0x1, %esi
               	setne	%sil
               	movzbq	%sil, %rsi
               	testl	%eax, %eax
               	cmovneq	%rsi, %rdx
               	subl	%edx, %ecx
               	cmpl	%ecx, %r15d
               	jne	<addr>
               	movq	$-0xa, %rcx
               	xorl	%esi, %esi
               	testq	%rdx, %rdx
               	cmoveq	%rsi, %rcx
               	addl	%eax, %ecx
               	cmpl	%ecx, %r13d
               	jne	<addr>
               	leaq	-0xa(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	cmpl	%eax, %r8d
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r13, %rcx
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r15, %rcx
               	movq	%r14, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %r14d
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r13, %rcx
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r13, %rcx
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r13, %rcx
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r12, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r13, %rcx
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %r15d
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movslq	-0xb4(%rax,%rbp,4), %rbx
               	jmp	<addr>
               	movq	$-0x2d, %rbp
               	jmp	<addr>
               	addl	%r12d, %eax
               	addl	%eax, %r14d
               	incq	%rbp
               	cmpl	$0x36, %ebp
               	jge	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x2d, %ebp
               	jge	<addr>
               	imulq	$0x3e5, %rbp, %rbx      # imm = 0x3E5
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%rbx, %rdx
               	shrq	$0x3f, %rdx
               	leaq	(%rbx,%rdx), %rcx
               	movq	%rcx, %rax
               	andq	$0x1, %rax
               	subq	%rdx, %rax
               	xorl	%r15d, %r15d
               	testl	%eax, %eax
               	setl	%dl
               	movzbq	%dl, %rdx
               	testl	%eax, %eax
               	cmoveq	%r15, %rdx
               	sarq	%rcx
               	subq	%rdx, %rcx
               	cmpq	%rcx, %r13
               	jne	<addr>
               	movl	$0x2, %ecx
               	xorl	%esi, %esi
               	testq	%rdx, %rdx
               	cmoveq	%rsi, %rcx
               	addq	%rax, %rcx
               	cmpq	%rcx, %r12
               	jne	<addr>
               	movl	$0x1, %ecx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	cmpq	%rax, %r8
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r12
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%rbx, %rdx
               	sarq	$0x3f, %rdx
               	shrq	$0x34, %rdx
               	leaq	(%rbx,%rdx), %rcx
               	movq	%rcx, %rax
               	andq	$0xfff, %rax            # imm = 0xFFF
               	subq	%rdx, %rax
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	setl	%sil
               	movzbq	%sil, %rsi
               	testl	%eax, %eax
               	cmovneq	%rsi, %rdx
               	sarq	$0xc, %rcx
               	subq	%rdx, %rcx
               	cmpq	%rcx, %r13
               	jne	<addr>
               	movl	$0x1000, %ecx           # imm = 0x1000
               	xorl	%esi, %esi
               	testq	%rdx, %rdx
               	cmoveq	%rsi, %rcx
               	addq	%rax, %rcx
               	cmpq	%rcx, %r12
               	jne	<addr>
               	leaq	0x1000(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	cmpq	%rax, %r8
               	jne	<addr>
               	xorl	%eax, %eax
               	leal	(%r15,%rax), %r12d
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%rbx, %rdx
               	sarq	$0x3f, %rdx
               	shrq	$0x2, %rdx
               	leaq	(%rbx,%rdx), %rcx
               	movabsq	$0x3fffffffffffffff, %rax # imm = 0x3FFFFFFFFFFFFFFF
               	andq	%rcx, %rax
               	subq	%rdx, %rax
               	xorl	%edx, %edx
               	testq	%rax, %rax
               	setl	%sil
               	movzbq	%sil, %rsi
               	testq	%rax, %rax
               	cmovneq	%rsi, %rdx
               	sarq	$0x3e, %rcx
               	subq	%rdx, %rcx
               	cmpq	%rcx, %r15
               	jne	<addr>
               	movabsq	$0x4000000000000000, %rcx # imm = 0x4000000000000000
               	xorl	%esi, %esi
               	testq	%rdx, %rdx
               	cmoveq	%rsi, %rcx
               	addq	%rax, %rcx
               	cmpq	%rcx, %r13
               	jne	<addr>
               	movabsq	$0x4000000000000000, %rcx # imm = 0x4000000000000000
               	addq	%rax, %rcx
               	testq	%rax, %rax
               	cmovlq	%rcx, %rax
               	cmpq	%rax, %r8
               	jne	<addr>
               	xorl	%eax, %eax
               	addl	%eax, %r12d
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r8
               	movabsq	$0x20c49ba5e353f7cf, %rcx # imm = 0x20C49BA5E353F7CF
               	movq	%rbx, %rax
               	imulq	%rcx
               	sarq	$0x7, %rdx
               	movq	%rdx, %rax
               	shrq	$0x3f, %rax
               	leaq	(%rdx,%rax), %rsi
               	imulq	$0x3e8, %rsi, %rax      # imm = 0x3E8
               	movq	%rbx, %rcx
               	subq	%rax, %rcx
               	xorl	%edi, %edi
               	testl	%ecx, %ecx
               	setl	%al
               	movzbq	%al, %rax
               	testl	%ecx, %ecx
               	cmovneq	%rax, %rdi
               	subq	%rdi, %rsi
               	cmpq	%rsi, %r15
               	jne	<addr>
               	movl	$0x3e8, %eax            # imm = 0x3E8
               	xorl	%edx, %edx
               	testq	%rdi, %rdi
               	cmoveq	%rdx, %rax
               	addq	%rcx, %rax
               	cmpq	%rax, %r13
               	jne	<addr>
               	leaq	0x3e8(%rcx), %rax
               	testl	%ecx, %ecx
               	cmovgeq	%rcx, %rax
               	cmpq	%rax, %r8
               	jne	<addr>
               	xorl	%eax, %eax
               	addl	%eax, %r12d
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r15
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r13
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r8
               	movq	%rbx, %rcx
               	sarq	$0x3f, %rcx
               	shrq	$0x3c, %rcx
               	leaq	(%rbx,%rcx), %rdx
               	movq	%rdx, %rax
               	andq	$0xf, %rax
               	subq	%rcx, %rax
               	xorl	%esi, %esi
               	testl	%eax, %eax
               	setl	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0x1, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testl	%eax, %eax
               	cmovneq	%rcx, %rsi
               	sarq	$0x4, %rdx
               	movq	%rdx, %rcx
               	negq	%rcx
               	subq	%rsi, %rcx
               	cmpq	%rcx, %r15
               	jne	<addr>
               	movq	$-0x10, %rcx
               	xorl	%edx, %edx
               	testq	%rsi, %rsi
               	cmoveq	%rdx, %rcx
               	addq	%rax, %rcx
               	cmpq	%rcx, %r13
               	jne	<addr>
               	leaq	-0x10(%rax), %rcx
               	testl	%eax, %eax
               	cmovlq	%rcx, %rax
               	cmpq	%rax, %r8
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r13, %rcx
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r13, %rcx
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r13, %rcx
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r12, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rbx, %rsi
               	movq	%r12, %rcx
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %r15d
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	-0x168(%rax,%rbp,8), %rbx
               	jmp	<addr>
               	testl	%r14d, %r14d
               	setne	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
