
overaligned_vla.x64:	file format elf64-x86-64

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

<touch>:
               	movb	%sil, (%rdi)
               	movl	<rip>, %eax # <addr>
               	addl	%esi, %eax
               	movl	%eax, <rip> # <addr>
               	retq

<element_aligned>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	xorl	%r15d, %r15d
               	movl	$0x1, %ebx
               	jmp	<addr>
               	orl	%edx, %r15d
               	movq	-0x20(%rbp), %r10
               	movq	%r10, %rsp
               	incq	%rbx
               	cmpl	$0x4, %ebx
               	jg	<addr>
               	movq	%rsp, %r10
               	movq	%r10, -0x20(%rbp)
               	leaq	(%rbx,%rbx,2), %rax
               	leaq	0x1(%rax), %r12
               	movq	%r12, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r13
               	subq	%r11, %r13
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r13, %rsp
               	movq	%r13, %rdi
               	movq	%r12, %rdx
               	movl	$0x5a, %esi
               	callq	<addr>
               	leaq	0x3(%rbx), %rax
               	shlq	$0x6, %rax
               	leaq	0x30(%rax), %rcx
               	movq	%rax, -0x18(%rbp)
               	movq	%rcx, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rax
               	subq	%r11, %rax
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rax, %rsp
               	leaq	0x3f(%rax), %r14
               	andq	$-0x40, %r14
               	movq	%r14, %rdi
               	movq	%rbx, %rsi
               	movq	-0x18(%rbp), %rdx
               	callq	<addr>
               	movq	%r14, %rdi
               	movq	%rbx, %rsi
               	callq	<addr>
               	movl	$0x70, %eax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rax
               	subq	%r11, %rax
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rax, %rsp
               	leaq	0x1f(%rax), %rdi
               	andq	$-0x20, %rdi
               	leal	0x1(%rbx), %esi
               	movl	$0x60, %edx
               	callq	<addr>
               	leal	0x40(%r14), %eax
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	setne	%dl
               	movzbq	%dl, %rdx
               	orl	%r15d, %edx
               	leaq	0x3(%rbx), %rax
               	movl	%eax, %ecx
               	shll	$0x6, %ecx
               	movq	%rcx, %r10
               	movq	-0x18(%rbp), %rcx
               	cmpl	%r10d, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	orl	%ecx, %edx
               	decq	%rax
               	shlq	$0x6, %rax
               	addq	%r14, %rax
               	movsbq	0x3f(%rax), %rax
               	cmpl	%ebx, %eax
               	movl	$0x1, %r15d
               	jne	<addr>
               	xorl	%eax, %eax
               	nopl	(%rax,%rax)
               	cmpq	%r12, %rax
               	jae	<addr>
               	movsbq	(%r13,%rax), %rcx
               	cmpl	$0x5a, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpq	%r12, %rax
               	jb	<addr>
               	movl	$0x1, %eax
               	testl	%eax, %eax
               	sete	%r15b
               	movzbq	%r15b, %r15
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%r15, %rax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<declaration_aligned>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	xorl	%r14d, %r14d
               	movl	$0x1, %ebx
               	jmp	<addr>
               	orl	%edx, %r14d
               	movq	-0x20(%rbp), %r10
               	movq	%r10, %rsp
               	incq	%rbx
               	cmpl	$0x4, %ebx
               	jg	<addr>
               	movq	%rsp, %r10
               	movq	%r10, -0x20(%rbp)
               	leaq	(%rbx,%rbx,4), %rax
               	leaq	0x1(%rax), %r12
               	movq	%r12, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r13
               	subq	%r11, %r13
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r13, %rsp
               	movq	%r13, %rdi
               	movq	%r12, %rdx
               	movl	$0x5a, %esi
               	callq	<addr>
               	leaq	0x3(%rbx), %r15
               	leaq	0x70(%r15), %rax
               	movq	%rax, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rax
               	subq	%r11, %rax
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	nop
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rax, %rsp
               	leaq	0x7f(%rax), %rdi
               	andq	$-0x80, %rdi
               	movq	%rdi, -0x18(%rbp)
               	movq	%rbx, %rsi
               	movq	%r15, %rdx
               	nop
               	callq	<addr>
               	movq	%rbx, %rsi
               	movq	-0x18(%rbp), %rdi
               	callq	<addr>
               	leal	0x3(%rbx), %eax
               	cmpl	%eax, %r15d
               	setne	%dl
               	movzbq	%dl, %rdx
               	orl	%r14d, %edx
               	movq	-0x18(%rbp), %r10
               	movsbq	0x2(%r10,%rbx), %rax
               	cmpl	%ebx, %eax
               	movl	$0x1, %r14d
               	jne	<addr>
               	xorl	%eax, %eax
               	nopl	(%rax,%rax)
               	cmpq	%r12, %rax
               	jae	<addr>
               	movsbq	(%r13,%rax), %rcx
               	cmpl	$0x5a, %ecx
               	jne	<addr>
               	incq	%rax
               	cmpq	%r12, %rax
               	jb	<addr>
               	movl	$0x1, %eax
               	testl	%eax, %eax
               	sete	%r14b
               	movzbq	%r14b, %r14
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%r14, %rax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rax
               	movl	$0x3, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0x3, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
