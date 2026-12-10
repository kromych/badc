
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
               	xorl	%r12d, %r12d
               	movl	$0x1, %ebx
               	jmp	<addr>
               	orl	%edx, %r12d
               	movq	-0x20(%rbp), %r10
               	movq	%r10, %rsp
               	incq	%rbx
               	cmpl	$0x4, %ebx
               	jg	<addr>
               	movq	%rsp, %r10
               	movq	%r10, -0x20(%rbp)
               	leaq	(%rbx,%rbx,2), %rax
               	leaq	0x1(%rax), %r14
               	movq	%r14, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r15
               	subq	%r11, %r15
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r15, %rsp
               	movq	%r15, %rdi
               	movq	%r14, %rdx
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
               	leaq	0x3f(%rax), %r13
               	andq	$-0x40, %r13
               	movq	%r13, %rdi
               	movq	%rbx, %rsi
               	movq	-0x18(%rbp), %rdx
               	callq	<addr>
               	movq	%r13, %rdi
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
               	leal	0x40(%r13), %eax
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	setne	%dl
               	movzbq	%dl, %rdx
               	orl	%r12d, %edx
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
               	addq	%r13, %rax
               	movsbq	0x3f(%rax), %rax
               	cmpl	%ebx, %eax
               	movl	$0x1, %r12d
               	jne	<addr>
               	xorl	%eax, %eax
               	cmpq	%r14, %rax
               	jae	<addr>
               	nopl	(%rax)
               	cmpb	$0x5a, (%r15,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpq	%r14, %rax
               	jb	<addr>
               	movl	$0x1, %eax
               	testl	%eax, %eax
               	sete	%r12b
               	movzbq	%r12b, %r12
               	nop
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%r12, %rax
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
               	xorl	%r13d, %r13d
               	movl	$0x1, %ebx
               	jmp	<addr>
               	orl	%edx, %r13d
               	movq	-0x20(%rbp), %r10
               	movq	%r10, %rsp
               	incq	%rbx
               	cmpl	$0x4, %ebx
               	jg	<addr>
               	movq	%rsp, %r10
               	movq	%r10, -0x20(%rbp)
               	leaq	(%rbx,%rbx,4), %rax
               	leaq	0x1(%rax), %r14
               	movq	%r14, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r15
               	subq	%r11, %r15
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r15, %rsp
               	movq	%r15, %rdi
               	movq	%r14, %rdx
               	movl	$0x5a, %esi
               	callq	<addr>
               	leaq	0x3(%rbx), %r12
               	leaq	0x70(%r12), %rax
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
               	leaq	0x7f(%rax), %rdi
               	andq	$-0x80, %rdi
               	movq	%rdi, -0x18(%rbp)
               	movq	%rbx, %rsi
               	movq	%r12, %rdx
               	nop
               	callq	<addr>
               	movq	%rbx, %rsi
               	movq	-0x18(%rbp), %rdi
               	callq	<addr>
               	leal	0x3(%rbx), %eax
               	cmpl	%eax, %r12d
               	setne	%dl
               	movzbq	%dl, %rdx
               	orl	%r13d, %edx
               	movq	-0x18(%rbp), %r10
               	movsbq	0x2(%r10,%rbx), %rax
               	cmpl	%ebx, %eax
               	movl	$0x1, %r13d
               	jne	<addr>
               	xorl	%eax, %eax
               	nopl	(%rax,%rax)
               	cmpq	%r14, %rax
               	jae	<addr>
               	cmpb	$0x5a, (%r15,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpq	%r14, %rax
               	jb	<addr>
               	movl	$0x1, %eax
               	testl	%eax, %eax
               	sete	%r13b
               	movzbq	%r13b, %r13
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%r13, %rax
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
