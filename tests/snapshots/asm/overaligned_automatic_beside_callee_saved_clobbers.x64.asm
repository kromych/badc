
overaligned_automatic_beside_callee_saved_clobbers.x64:	file format elf64-x86-64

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

<beside_vla>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x38, %rsp
               	pushq	%rbx
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movq	%rsp, %rbx
               	movl	$0xa, %esi
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, (%rbx)
               	movq	%rax, 0x8(%rbx)
               	movq	%rax, 0x10(%rbx)
               	movq	%rax, 0x18(%rbx)
               	movq	%rax, 0x20(%rbx)
               	movq	%rax, 0x28(%rbx)
               	movq	%rax, 0x30(%rbx)
               	movq	%rax, 0x38(%rbx)
               	movq	%rsi, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rcx
               	subq	%r11, %rcx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rcx, %rsp
               	movabsq	$0x404040404040404, %rax # imm = 0x404040404040404
               	movq	%rax, (%rcx)
               	movw	$0x404, 0x8(%rcx)       # imm = 0x404
               	movq	%rcx, -0x18(%rbp)
               	movq	%rcx, %rdi
               	callq	<addr>
               	movq	-0x18(%rbp), %rcx
               	movq	%rbx, -0x30(%rbp)
               	xorl	%ebx, %ebx
               	xorl	%r12d, %r12d
               	xorl	%r13d, %r13d
               	xorl	%r14d, %r14d
               	xorl	%r15d, %r15d
               	movq	-0x30(%rbp), %rbx
               	movq	%rcx, -0x18(%rbp)
               	movq	%rbx, %rdi
               	movl	$0x1, %esi
               	callq	<addr>
               	movq	-0x18(%rbp), %rcx
               	movq	%rbx, %rax
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpb	$0x3, 0x3f(%rbx)
               	setne	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %eax
               	cmpb	$0x4, 0x9(%rcx)
               	setne	%cl
               	movzbq	%cl, %rcx
               	shll	$0x2, %ecx
               	orl	%ecx, %eax
               	leaq	-0x60(%rbp), %rsp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%rbx
               	leave
               	retq

<output_after_the_writes>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x38, %rsp
               	pushq	%rbx
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	subq	$0x80, %rsp
               	andq	$-0x80, %rsp
               	movq	%rsp, %rbx
               	movl	$0xa, %esi
               	movq	$0x5, 0x40(%rbx)
               	movq	%rbx, %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movq	%rsi, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rcx
               	subq	%r11, %rcx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rcx, %rsp
               	movabsq	$0x606060606060606, %rax # imm = 0x606060606060606
               	movq	%rax, (%rcx)
               	movw	$0x606, 0x8(%rcx)       # imm = 0x606
               	movq	%rcx, -0x18(%rbp)
               	movq	%rcx, %rdi
               	callq	<addr>
               	movq	-0x18(%rbp), %rcx
               	movq	%rbx, -0x30(%rbp)
               	xorl	%ebx, %ebx
               	xorl	%r12d, %r12d
               	xorl	%r13d, %r13d
               	xorl	%r14d, %r14d
               	xorl	%r15d, %r15d
               	movq	$0x4d, %rax
               	movq	-0x30(%rbp), %rbx
               	movq	%rax, 0x40(%rbx)
               	movq	%rbx, %rax
               	leaq	0x10(%rax), %rdx
               	movq	%rbx, -0x30(%rbp)
               	xorl	%ebx, %ebx
               	xorl	%r12d, %r12d
               	xorl	%r13d, %r13d
               	xorl	%r14d, %r14d
               	xorl	%r15d, %r15d
               	movq	$0x4d, %rax
               	movq	%rax, (%rdx)
               	movq	-0x30(%rbp), %rbx
               	leaq	0x40(%rbx), %rax
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	setne	%dl
               	movzbq	%dl, %rdx
               	movq	%rbx, %rax
               	andl	$0x7f, %eax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	shll	%eax
               	orl	%eax, %edx
               	cmpq	$0x4d, 0x40(%rbx)
               	setne	%al
               	movzbq	%al, %rax
               	shll	$0x2, %eax
               	orl	%eax, %edx
               	cmpq	$0x4d, 0x10(%rbx)
               	movl	$0x1, %eax
               	jne	<addr>
               	cmpq	$0x4, 0x18(%rbx)
               	setne	%al
               	movzbq	%al, %rax
               	shll	$0x3, %eax
               	orl	%edx, %eax
               	cmpb	$0x6, 0x9(%rcx)
               	setne	%cl
               	movzbq	%cl, %rcx
               	shll	$0x4, %ecx
               	orl	%ecx, %eax
               	leaq	-0x60(%rbp), %rsp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%rbx
               	leave
               	retq

<byte_register_clobber>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x18, %rsp
               	pushq	%r12
               	pushq	%rbx
               	pushq	%r14
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movq	%rsp, %r12
               	movl	$0xa, %esi
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, (%r12)
               	movq	%rax, 0x8(%r12)
               	movq	%rax, 0x10(%r12)
               	movq	%rax, 0x18(%r12)
               	movq	%rax, 0x20(%r12)
               	movq	%rax, 0x28(%r12)
               	movq	%rax, 0x30(%r12)
               	movq	%rax, 0x38(%r12)
               	movq	%rsi, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %r14
               	subq	%r11, %r14
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%r14, %rsp
               	movabsq	$0x404040404040404, %rax # imm = 0x404040404040404
               	movq	%rax, (%r14)
               	movw	$0x404, 0x8(%r14)       # imm = 0x404
               	movq	%r14, %rdi
               	callq	<addr>
               	movb	$0x1, %bh
               	movq	%r12, %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	movq	%r12, %rax
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpb	$0x3, 0x3f(%r12)
               	setne	%cl
               	movzbq	%cl, %rcx
               	shll	%ecx
               	orl	%ecx, %eax
               	cmpb	$0x4, 0x9(%r14)
               	setne	%cl
               	movzbq	%cl, %rcx
               	shll	$0x2, %ecx
               	orl	%ecx, %eax
               	leaq	-0x30(%rbp), %rsp
               	popq	%r14
               	popq	%rbx
               	popq	%r12
               	leave
               	retq

<byte_register_among_all>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x38, %rsp
               	pushq	%rbx
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movq	%rsp, %rbx
               	movl	$0xa, %esi
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, (%rbx)
               	movq	%rax, 0x8(%rbx)
               	movq	%rax, 0x10(%rbx)
               	movq	%rax, 0x18(%rbx)
               	movq	%rax, 0x20(%rbx)
               	movq	%rax, 0x28(%rbx)
               	movq	%rax, 0x30(%rbx)
               	movq	%rax, 0x38(%rbx)
               	movq	%rsi, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rcx
               	subq	%r11, %rcx
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rcx, %rsp
               	movabsq	$0x404040404040404, %rax # imm = 0x404040404040404
               	movq	%rax, (%rcx)
               	movw	$0x404, 0x8(%rcx)       # imm = 0x404
               	movq	%rcx, -0x18(%rbp)
               	movq	%rcx, %rdi
               	callq	<addr>
               	movq	-0x18(%rbp), %rcx
               	movq	%rbx, -0x30(%rbp)
               	movb	$0x1, %bh
               	xorl	%r12d, %r12d
               	xorl	%r13d, %r13d
               	xorl	%r14d, %r14d
               	xorl	%r15d, %r15d
               	movq	-0x30(%rbp), %rbx
               	movq	%rcx, -0x18(%rbp)
               	movq	%rbx, %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	movq	-0x18(%rbp), %rcx
               	movq	%rbx, %rax
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpb	$0x3, 0x3f(%rbx)
               	setne	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %eax
               	cmpb	$0x4, 0x9(%rcx)
               	setne	%cl
               	movzbq	%cl, %rcx
               	shll	$0x2, %ecx
               	orl	%ecx, %eax
               	leaq	-0x60(%rbp), %rsp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%rbx
               	leave
               	retq

<operand_names_a_candidate>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x28, %rsp
               	pushq	%r12
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbx
               	subq	$0x40, %rsp
               	andq	$-0x40, %rsp
               	movq	%rsp, %r12
               	movl	$0xa, %esi
               	movabsq	$0x303030303030303, %rax # imm = 0x303030303030303
               	movq	%rax, (%r12)
               	movq	%rax, 0x8(%r12)
               	movq	%rax, 0x10(%r12)
               	movq	%rax, 0x18(%r12)
               	movq	%rax, 0x20(%r12)
               	movq	%rax, 0x28(%r12)
               	movq	%rax, 0x30(%r12)
               	movq	%rax, 0x38(%r12)
               	movq	%rsi, %r11
               	addq	$0xf, %r11
               	andq	$-0x10, %r11
               	movq	%rsp, %rdi
               	subq	%r11, %rdi
               	shrq	$0xc, %r11
               	testq	%r11, %r11
               	je	<addr>
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x1, %r11
               	jne	<addr>
               	movq	%rdi, %rsp
               	movabsq	$0x404040404040404, %rax # imm = 0x404040404040404
               	movq	%rax, (%rdi)
               	movw	$0x404, 0x8(%rdi)       # imm = 0x404
               	callq	<addr>
               	movsbq	0x3f(%r12), %rax
               	movl	$0xa, %ecx
               	movq	%rcx, %rbx
               	addq	%rax, %rbx
               	movq	%r12, -0x20(%rbp)
               	xorl	%r12d, %r12d
               	xorl	%r13d, %r13d
               	xorl	%r14d, %r14d
               	xorl	%r15d, %r15d
               	movq	-0x20(%rbp), %r12
               	movq	%r12, %rdi
               	movl	$0x3, %esi
               	callq	<addr>
               	movq	%r12, %rax
               	andl	$0x3f, %eax
               	testl	%eax, %eax
               	setne	%al
               	movzbq	%al, %rax
               	cmpb	$0x3, 0x3f(%r12)
               	setne	%cl
               	movzbq	%cl, %rcx
               	shll	%ecx
               	orl	%ecx, %eax
               	cmpq	$0xd, %rbx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shll	$0x2, %ecx
               	orl	%ecx, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r12
               	leave
               	retq

<main>:
               	pushq	%rax
               	movl	$0xa, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movl	$0xa, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	movl	$0xa, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	movl	$0xa, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	movl	$0xa, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
