
scanf_family_stores_c99_conversions_alike.x64:	file format elf64-x86-64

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

<v_string>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xc8(%rbp), %rcx
               	movl	$0x10, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0xd0(%rbp), %rdi
               	movq	-0xc8(%rbp), %rsi
               	leaq	-0x18(%rbp), %rdx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<v_stream>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xc8(%rbp), %rcx
               	movl	$0x10, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0xd0(%rbp), %rdi
               	movq	-0xc8(%rbp), %rsi
               	leaq	-0x18(%rbp), %rdx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<v_wide>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xc8(%rbp), %rcx
               	movl	$0x10, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0xd0(%rbp), %rdi
               	movq	-0xc8(%rbp), %rsi
               	leaq	-0x18(%rbp), %rdx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<main>:
               	subq	$0x140, %rsp            # imm = 0x140
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	xorl	%r15d, %r15d
               	leaq	<rip>, %rax # <addr>
               	movq	%r15, %rcx
               	shlq	$0x5, %rcx
               	leaq	(%rax,%rcx), %r14
               	movq	(%r14), %rsi
               	leaq	0x60(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	movq	0x8(%r14), %rsi
               	leaq	0xe0(%rsp), %rdi
               	movl	$0x20, %edx
               	callq	<addr>
               	xorl	%ebx, %ebx
               	cmpl	$0x2, %ebx
               	je	<addr>
               	cmpl	$0x3, %ebx
               	je	<addr>
               	nopl	(%rax)
               	cmpl	$0x6, %ebx
               	jne	<addr>
               	callq	<addr>
               	movq	%rax, %r13
               	movabsq	$-0x5555555555555556, %rax # imm = 0xAAAAAAAAAAAAAAAA
               	movq	%rax, 0x50(%rsp)
               	movq	%rax, 0x58(%rsp)
               	testq	%r13, %r13
               	je	<addr>
               	cmpl	$0x6, %ebx
               	jne	<addr>
               	movq	%r13, %rsi
               	leaq	0x60(%rsp), %rdi
               	nop
               	callq	<addr>
               	testq	%r13, %r13
               	je	<addr>
               	movq	%r13, %rdi
               	callq	<addr>
               	cmpl	$0x3, %ebx
               	jl	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x5, %ebx
               	jl	<addr>
               	cmpl	$0x6, %ebx
               	jl	<addr>
               	movq	%r13, %rdi
               	leaq	0xe0(%rsp), %rsi
               	leaq	0x50(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %r12
               	testq	%r13, %r13
               	je	<addr>
               	movq	%r13, %rdi
               	callq	<addr>
               	leaq	0x40(%rsp), %rax
               	leaq	0x50(%rsp), %rdi
               	movl	(%rdi), %r10d
               	movl	%r10d, (%rax)
               	leaq	0x48(%rsp), %rax
               	movq	(%rdi), %r10
               	movq	%r10, (%rax)
               	movslq	0x14(%r14), %rax
               	movq	%rax, %r13
               	negq	%r13
               	testl	%eax, %eax
               	cmovgeq	%rax, %r13
               	movl	0x14(%r14), %eax
               	cmpl	$-0x4, %eax
               	jne	<addr>
               	movss	0x40(%rsp), %xmm0
               	ucomiss	%xmm0, %xmm0
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	movslq	%r13d, %rsi
               	movzbq	0x50(%rsp,%rsi), %rcx
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0xaa, %ecx
               	movl	$0x1, %ecx
               	je	<addr>
               	xorl	%edx, %edx
               	testl	%r13d, %r13d
               	setne	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0x4, %ebx
               	cmovlq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	leal	-0x1(%r13), %edx
               	movslq	%edx, %rdx
               	movzbq	0x50(%rsp,%rdx), %rcx
               	testl	%ecx, %ecx
               	sete	%dl
               	movzbq	%dl, %rdx
               	xorl	%ecx, %ecx
               	nopl	(%rax)
               	testq	%rdx, %rdx
               	je	<addr>
               	movzbq	0x50(%rsp,%rsi), %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	0x10(%r14), %edx
               	nopl	(%rax,%rax)
               	cmpl	%edx, %r12d
               	jne	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	jmp	<addr>
               	nop
               	cmpl	$-0x8, %eax
               	jne	<addr>
               	movsd	0x48(%rsp), %xmm0
               	ucomisd	%xmm0, %xmm0
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	jmp	<addr>
               	movq	0x18(%r14), %rsi
               	movslq	%r13d, %rdx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	nop
               	jmp	<addr>
               	leaq	0x60(%rsp), %rdi
               	leaq	0xe0(%rsp), %rsi
               	leaq	0x50(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %r12
               	jmp	<addr>
               	cmpl	$0x4, %ebx
               	jl	<addr>
               	leaq	0x60(%rsp), %rdi
               	leaq	0xe0(%rsp), %rsi
               	leaq	0x50(%rsp), %rdx
               	movb	$0x0, %al
               	nop
               	callq	<addr>
               	movq	%rax, %r12
               	jmp	<addr>
               	movq	0x8(%r14), %rsi
               	movq	%r13, %rdi
               	leaq	0x50(%rsp), %rdx
               	movb	$0x0, %al
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movq	%rax, %r12
               	jmp	<addr>
               	cmpl	$0x1, %ebx
               	jl	<addr>
               	cmpl	$0x2, %ebx
               	jl	<addr>
               	movq	0x8(%r14), %rsi
               	movq	%r13, %rdi
               	leaq	0x50(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %r12
               	jmp	<addr>
               	movq	(%r14), %rdi
               	movq	0x8(%r14), %rsi
               	leaq	0x50(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %r12
               	jmp	<addr>
               	movq	(%r14), %rdi
               	movq	0x8(%r14), %rsi
               	leaq	0x50(%rsp), %rdx
               	movb	$0x0, %al
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movq	%rax, %r12
               	jmp	<addr>
               	testq	%r13, %r13
               	je	<addr>
               	movq	(%r14), %rdi
               	movq	%r13, %rsi
               	nopl	(%rax)
               	callq	<addr>
               	jmp	<addr>
               	xorl	%r13d, %r13d
               	jmp	<addr>
               	incl	%ebx
               	cmpl	$0x7, %ebx
               	jl	<addr>
               	incq	%r15
               	cmpl	$0x26, %r15d
               	jb	<addr>
               	movl	$0x0, 0x30(%rsp)
               	movl	$0x0, 0x38(%rsp)
               	movq	$0x0, 0x40(%rsp)
               	movl	$0x0, 0x48(%rsp)
               	leaq	0xc0(%rsp), %rdi
               	leaq	<rip>, %rsi
               	leaq	0x30(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	0xc0(%rsp), %rdi
               	leaq	<rip>, %rsi
               	leaq	0x40(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x1, %rax
               	jne	<addr>
               	movq	0x40(%rsp), %rax
               	leaq	0x30(%rsp), %rdx
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0x64, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0x38(%rsp), %rcx
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x1, %rax
               	jne	<addr>
               	movl	0x30(%rsp), %eax
               	cmpl	$0x2a, %eax
               	jne	<addr>
               	movl	0x38(%rsp), %eax
               	cmpl	$0x4, %eax
               	je	<addr>
               	movl	$0x65, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0x140(%rsp), %rdx
               	leaq	0x48(%rsp), %rcx
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x2, %rax
               	jne	<addr>
               	leaq	0x140(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	0x48(%rsp), %eax
               	cmpl	$0x71, %eax
               	je	<addr>
               	movl	$0x66, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0x140(%rsp), %rdx
               	leaq	0x48(%rsp), %rcx
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x2, %rax
               	jne	<addr>
               	leaq	0x140(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	0x48(%rsp), %eax
               	cmpl	$0x71, %eax
               	je	<addr>
               	movl	$0x67, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	movq	$0x0, 0x58(%rsp)
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	leaq	0x30(%rsp), %rdx
               	leaq	0xc0(%rsp), %rcx
               	leaq	0x58(%rsp), %r8
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x3, %rax
               	jne	<addr>
               	movl	0x30(%rsp), %eax
               	cmpl	$0xc, %eax
               	jne	<addr>
               	leaq	0xc0(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movsd	0x58(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x68, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	callq	<addr>
               	movq	%rax, %rbx
               	testq	%rbx, %rbx
               	je	<addr>
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jge	<addr>
               	movl	$0x69, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi
               	leaq	0x30(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x1, %rax
               	jne	<addr>
               	movl	0x30(%rsp), %eax
               	cmpl	$0xc, %eax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x61, %rax
               	je	<addr>
               	movl	$0x6a, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	leal	0x1(%r15), %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
