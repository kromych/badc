
c4.x64:	file format elf64-x86-64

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

<next>:
               	subq	$0x18, %rsp
               	jmp	<addr>
               	addq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movsbq	(%rax), %rax
               	movq	%rax, <rip> # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	leaq	0x1(%rax), %rdx
               	movq	%rdx, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0xa, %rax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rcx # <addr>
               	subq	%rcx, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	<rip>, %rax # <addr>
               	jae	<addr>
               	leaq	<rip>, %rcx
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	(%rax), %rax
               	leaq	(%rax,%rax,4), %rax
               	leaq	(%rcx,%rax), %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	nopl	(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x7, (%rax)
               	jg	<addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	(%rax), %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	<rip>, %rax # <addr>
               	jb	<addr>
               	jmp	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	<rip>, %rax # <addr>
               	jb	<addr>
               	jmp	<addr>
               	nop
               	cmpq	$0x23, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x0, (%rax)
               	je	<addr>
               	cmpb	$0xa, (%rax)
               	je	<addr>
               	addq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x0, (%rax)
               	jne	<addr>
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x61, %rax
               	jl	<addr>
               	cmpq	$0x7a, <rip> # <addr>
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x41, %rax
               	jl	<addr>
               	cmpq	$0x5a, %rax
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x5f, %rax
               	je	<addr>
               	cmpq	$0x30, %rax
               	jl	<addr>
               	cmpq	$0x39, %rax
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x2f, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x2f, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x0, (%rax)
               	je	<addr>
               	cmpb	$0xa, (%rax)
               	je	<addr>
               	addq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x0, (%rax)
               	jne	<addr>
               	jmp	<addr>
               	cmpq	$0x27, %rax
               	je	<addr>
               	nopl	(%rax)
               	cmpq	$0x22, %rax
               	je	<addr>
               	cmpq	$0x3d, %rax
               	je	<addr>
               	cmpq	$0x2b, %rax
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x2d, %rax
               	je	<addr>
               	cmpq	$0x21, %rax
               	je	<addr>
               	nopl	(%rax)
               	cmpq	$0x3c, %rax
               	je	<addr>
               	cmpq	$0x3e, %rax
               	je	<addr>
               	cmpq	$0x7c, %rax
               	je	<addr>
               	nop
               	cmpq	$0x26, %rax
               	je	<addr>
               	cmpq	$0x5e, %rax
               	je	<addr>
               	cmpq	$0x25, %rax
               	je	<addr>
               	nop
               	cmpq	$0x2a, %rax
               	je	<addr>
               	cmpq	$0x5b, <rip> # <addr>
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	nop
               	cmpq	$0x3f, %rax
               	je	<addr>
               	cmpq	$0x7e, %rax
               	je	<addr>
               	cmpq	$0x3b, %rax
               	je	<addr>
               	nop
               	cmpq	$0x7b, %rax
               	je	<addr>
               	cmpq	$0x7d, %rax
               	je	<addr>
               	cmpq	$0x28, %rax
               	je	<addr>
               	cmpq	$0x29, %rax
               	je	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x5d, %rax
               	je	<addr>
               	cmpq	$0x2c, %rax
               	je	<addr>
               	cmpq	$0x3a, <rip> # <addr>
               	jne	<addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0x8f, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0xa4, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0x9f, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0xa1, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0x93, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x26, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x91, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0x94, <rip> # <addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x7c, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x90, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0x92, <rip> # <addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x3d, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x9a, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	cmpb	$0x3e, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x9c, <rip> # <addr>
               	jmp	<addr>
               	movq	$0x98, <rip> # <addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x3d, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x99, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	cmpb	$0x3c, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x9b, <rip> # <addr>
               	jmp	<addr>
               	movq	$0x97, <rip> # <addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x3d, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x96, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x2d, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xa3, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0x9e, <rip> # <addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x2b, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xa2, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0x9d, <rip> # <addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x3d, (%rax)
               	jne	<addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x95, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0x8e, <rip> # <addr>
               	jmp	<addr>
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x0, (%rax)
               	je	<addr>
               	movsbq	(%rax), %rax
               	cmpq	<rip>, %rax # <addr>
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movsbq	-0x1(%rax), %rax
               	movq	%rax, <rip> # <addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x5c, %eax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movsbq	-0x1(%rax), %rax
               	movq	%rax, <rip> # <addr>
               	cmpl	$0x6e, %eax
               	jne	<addr>
               	movq	$0xa, <rip> # <addr>
               	nopw	%cs:(%rax,%rax)
               	nopl	(%rax)
               	cmpq	$0x22, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	movb	%cl, -0x1(%rax)
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x0, (%rax)
               	jne	<addr>
               	addq	$0x1, <rip> # <addr>
               	cmpq	$0x22, <rip> # <addr>
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	$0x80, <rip> # <addr>
               	jmp	<addr>
               	movq	$0xa0, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	subq	$0x30, %rax
               	movq	%rax, <rip> # <addr>
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x30, (%rax)
               	jl	<addr>
               	cmpb	$0x39, (%rax)
               	jg	<addr>
               	imulq	$0xa, <rip>, %rcx # <addr>
               	movq	<rip>, %rax # <addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movsbq	-0x1(%rax), %rax
               	addq	%rcx, %rax
               	subq	$0x30, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x30, (%rax)
               	jge	<addr>
               	movq	$0x80, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x78, (%rax)
               	je	<addr>
               	cmpb	$0x58, (%rax)
               	jne	<addr>
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x30, %eax
               	jl	<addr>
               	cmpq	$0x39, <rip> # <addr>
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x61, %rax
               	jl	<addr>
               	cmpq	$0x66, %rax
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x41, %rax
               	jl	<addr>
               	nopl	(%rax)
               	cmpq	$0x46, %rax
               	jg	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	$0x4, %rax
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rdx
               	andq	$0xf, %rdx
               	addq	%rdx, %rax
               	movl	$0x9, %edx
               	xorl	%esi, %esi
               	cmpq	$0x41, %rcx
               	cmovlq	%rsi, %rdx
               	addq	%rdx, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movsbq	(%rax), %rax
               	movq	%rax, <rip> # <addr>
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	jmp	<addr>
               	cmpb	$0x37, (%rax)
               	jg	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	$0x3, %rax
               	movq	<rip>, %rcx # <addr>
               	incq	%rcx
               	movq	%rcx, <rip> # <addr>
               	movsbq	-0x1(%rcx), %rcx
               	addq	%rcx, %rax
               	subq	$0x30, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x30, (%rax)
               	jge	<addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	leaq	-0x1(%rax), %rcx
               	movq	%rcx, 0x8(%rsp)
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x61, (%rax)
               	jl	<addr>
               	cmpb	$0x7a, (%rax)
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	nop
               	cmpb	$0x41, (%rax)
               	jl	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x5a, (%rax)
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpb	$0x30, (%rax)
               	jl	<addr>
               	cmpb	$0x39, (%rax)
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x5f, (%rax)
               	jne	<addr>
               	imulq	$0x93, <rip>, %rdx # <addr>
               	movq	<rip>, %rax # <addr>
               	incq	%rax
               	movq	%rax, <rip> # <addr>
               	movsbq	-0x1(%rax), %rax
               	addq	%rdx, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x61, (%rax)
               	jl	<addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	shlq	$0x6, %rax
               	movq	<rip>, %rdx # <addr>
               	subq	%rcx, %rdx
               	addq	%rdx, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	addq	$0x48, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x0, (%rax)
               	je	<addr>
               	movq	<rip>, %rdx # <addr>
               	cmpq	0x8(%rax), %rdx
               	jne	<addr>
               	movq	0x10(%rax), %rdi
               	movq	<rip>, %rdx # <addr>
               	subq	%rcx, %rdx
               	movq	%rcx, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	0x8(%rsp), %rcx
               	testq	%rax, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	(%rax), %rax
               	movq	%rax, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movq	%rcx, 0x10(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, 0x8(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x85, (%rax)
               	movq	$0x85, <rip> # <addr>
               	addq	$0x18, %rsp
               	retq
               	addq	$0x18, %rsp
               	retq

<expr>:
               	subq	$0x18, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	nopl	(%rax)
               	cmpq	$0x80, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, (%rax)
               	callq	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	%rbp, %rax
               	jl	<addr>
               	movq	<rip>, %rbx # <addr>
               	cmpq	$0x8e, %rax
               	jne	<addr>
               	nopl	(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0xa, (%rax)
               	je	<addr>
               	cmpq	$0x9, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x8e, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%rbx, <rip> # <addr>
               	movl	$0xc, %ecx
               	movl	$0xb, %edx
               	testq	%rbx, %rbx
               	cmovneq	%rdx, %rcx
               	movq	%rcx, (%rax)
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x8f, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x4, (%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rbx
               	movq	%rbx, <rip> # <addr>
               	movl	$0x8e, %edi
               	callq	<addr>
               	cmpq	$0x3a, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x18, %rax
               	movq	%rax, (%rbx)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x2, (%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rbx
               	movq	%rbx, <rip> # <addr>
               	movl	$0x8f, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, (%rbx)
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nop
               	cmpq	$0x90, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x5, (%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rbx
               	movq	%rbx, <rip> # <addr>
               	movl	$0x91, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, (%rbx)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x91, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x4, (%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rbx
               	movq	%rbx, <rip> # <addr>
               	movl	$0x92, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, (%rbx)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x92, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x93, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xe, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0x93, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x94, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xf, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x94, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x95, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x10, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nop
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x95, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x97, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x11, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0x96, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x97, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x12, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x97, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x9b, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x13, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0x98, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x9b, %edi
               	nopl	(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x14, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nop
               	cmpq	$0x99, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x9b, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x15, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0x9a, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x9b, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x16, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x9b, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x9d, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x17, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0x9c, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x9d, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x18, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	nop
               	cmpq	$0x9d, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x9f, %edi
               	callq	<addr>
               	movq	%rbx, <rip> # <addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x2, %rbx
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x8, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1b, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x19, (%rax)
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x9e, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x9f, %edi
               	callq	<addr>
               	cmpq	$0x2, %rbx
               	jle	<addr>
               	nop
               	cmpq	<rip>, %rbx # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1a, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x8, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1c, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax)
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	movq	%rbx, <rip> # <addr>
               	cmpq	$0x2, %rbx
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x8, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1b, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1a, (%rax)
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1a, (%rax)
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nop
               	cmpq	$0x9f, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0xa2, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1b, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nop
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0xa2, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1c, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpq	$0xa1, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0xa2, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1d, (%rax)
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0xa2, %rax
               	je	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0xa3, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0xa, (%rax)
               	jne	<addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xa, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0x1, %eax
               	movq	%rax, (%rcx)
               	movq	<rip>, %rcx # <addr>
               	addq	$0x8, %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0x8, %edx
               	cmpq	$0x2, <rip> # <addr>
               	cmovleq	%rax, %rdx
               	movq	%rdx, (%rcx)
               	movq	<rip>, %rcx # <addr>
               	addq	$0x8, %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0x19, %edx
               	movl	$0x1a, %esi
               	cmpq	$0xa2, <rip> # <addr>
               	cmovneq	%rsi, %rdx
               	movq	%rdx, (%rcx)
               	movq	<rip>, %rcx # <addr>
               	addq	$0x8, %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0xc, %edx
               	movl	$0xb, %esi
               	cmpq	$0x0, <rip> # <addr>
               	cmovneq	%rsi, %rdx
               	movq	%rdx, (%rcx)
               	movq	<rip>, %rcx # <addr>
               	addq	$0x8, %rcx
               	movq	%rcx, <rip> # <addr>
               	movq	$0xd, (%rcx)
               	movq	<rip>, %rcx # <addr>
               	addq	$0x8, %rcx
               	movq	%rcx, <rip> # <addr>
               	movq	%rax, (%rcx)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movl	$0x8, %ecx
               	movl	$0x1, %edx
               	cmpq	$0x2, <rip> # <addr>
               	cmovleq	%rdx, %rcx
               	movq	%rcx, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movl	$0x1a, %ecx
               	movl	$0x19, %edx
               	cmpq	$0xa2, <rip> # <addr>
               	cmovneq	%rdx, %rcx
               	movq	%rcx, (%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	%rbp, %rax
               	jge	<addr>
               	jmp	<addr>
               	cmpq	$0x9, (%rax)
               	jne	<addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x9, (%rax)
               	jmp	<addr>
               	nop
               	cmpq	$0xa4, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0x8e, %edi
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x5d, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	cmpq	$0x2, %rbx
               	jle	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x8, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1b, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x19, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	leaq	-0x2(%rbx), %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0xa, %edx
               	movl	$0x9, %esi
               	testq	%rcx, %rcx
               	cmovneq	%rsi, %rdx
               	jmp	<addr>
               	cmpq	$0x2, %rbx
               	jge	<addr>
               	jmp	<addr>
               	movq	%rdx, (%rax)
               	movq	<rip>, %rax # <addr>
               	nop
               	cmpq	%rbp, %rax
               	jge	<addr>
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
               	cmpq	$0x22, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, (%rax)
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x22, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	cmpq	$0x22, <rip> # <addr>
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	andq	$-0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x2, <rip> # <addr>
               	jmp	<addr>
               	nop
               	cmpq	$0x8c, %rax
               	jne	<addr>
               	callq	<addr>
               	cmpq	$0x28, <rip> # <addr>
               	jne	<addr>
               	nop
               	callq	<addr>
               	movq	$0x1, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x8a, %rax
               	jne	<addr>
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	nopl	(%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	addq	$0x2, <rip> # <addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	je	<addr>
               	cmpq	$0x29, <rip> # <addr>
               	jne	<addr>
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0x1, %eax
               	movq	%rax, (%rcx)
               	movq	<rip>, %rcx # <addr>
               	addq	$0x8, %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0x8, %edx
               	cmpq	$0x0, <rip> # <addr>
               	cmoveq	%rax, %rdx
               	movq	%rdx, (%rcx)
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	cmpq	$0x86, %rax
               	jne	<addr>
               	nopl	(%rax)
               	callq	<addr>
               	movq	$0x0, <rip> # <addr>
               	jmp	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x85, %rax
               	jne	<addr>
               	movq	<rip>, %rbx # <addr>
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x28, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	xorl	%ecx, %ecx
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x29, <rip> # <addr>
               	je	<addr>
               	movq	%rcx, 0x18(%rsp)
               	movl	$0x8e, %edi
               	callq	<addr>
               	movq	0x18(%rsp), %rcx
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpq	$0x2c, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, 0x18(%rsp)
               	callq	<addr>
               	movq	0x18(%rsp), %rcx
               	nopl	(%rax)
               	cmpq	$0x29, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, 0x18(%rsp)
               	callq	<addr>
               	movq	0x18(%rsp), %rcx
               	movq	0x18(%rbx), %rax
               	nopl	(%rax)
               	cmpq	$0x82, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	0x28(%rbx), %rdx
               	movq	%rdx, (%rax)
               	testq	%rcx, %rcx
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x7, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%rcx, (%rax)
               	movq	0x20(%rbx), %rax
               	movq	%rax, <rip> # <addr>
               	nop
               	jmp	<addr>
               	cmpq	$0x81, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x3, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	0x28(%rbx), %rdx
               	movq	%rdx, (%rax)
               	jmp	<addr>
               	movq	0x18(%rbx), %rax
               	cmpq	$0x80, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	0x28(%rbx), %rcx
               	movq	%rcx, (%rax)
               	movq	$0x1, <rip> # <addr>
               	jmp	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x84, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x0, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	subq	0x28(%rbx), %rcx
               	movq	%rcx, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	0x20(%rbx), %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	$0xa, %edx
               	movl	$0x9, %esi
               	testq	%rcx, %rcx
               	cmovneq	%rsi, %rdx
               	movq	%rdx, (%rax)
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x83, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	0x28(%rbx), %rcx
               	movq	%rcx, (%rax)
               	nop
               	jmp	<addr>
               	cmpq	$0x28, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x8a, %rax
               	je	<addr>
               	cmpq	$0x86, %rax
               	jne	<addr>
               	movl	$0x1, %ebx
               	xorl	%eax, %eax
               	cmpq	$0x8a, <rip> # <addr>
               	cmovneq	%rax, %rbx
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	nopw	(%rax,%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	addq	$0x2, %rbx
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	je	<addr>
               	cmpq	$0x29, <rip> # <addr>
               	jne	<addr>
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movl	$0xa2, %edi
               	callq	<addr>
               	movq	%rbx, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x8e, %edi
               	callq	<addr>
               	cmpq	$0x29, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	jmp	<addr>
               	nopl	(%rax)
               	cmpq	$0x9f, %rax
               	jne	<addr>
               	callq	<addr>
               	movl	$0xa2, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	nop
               	cmpq	$0x1, %rax
               	jle	<addr>
               	subq	$0x2, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movl	$0xa, %ecx
               	movl	$0x9, %edx
               	cmpq	$0x0, <rip> # <addr>
               	cmovneq	%rdx, %rcx
               	movq	%rcx, (%rax)
               	jmp	<addr>
               	cmpq	$0x94, %rax
               	jne	<addr>
               	callq	<addr>
               	movl	$0xa2, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0xa, (%rax)
               	je	<addr>
               	cmpq	$0x9, (%rax)
               	jne	<addr>
               	addq	$-0x8, <rip> # <addr>
               	addq	$0x2, <rip> # <addr>
               	jmp	<addr>
               	cmpq	$0x21, %rax
               	jne	<addr>
               	callq	<addr>
               	movl	$0xa2, %edi
               	nopl	(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x0, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x11, (%rax)
               	movq	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x7e, %rax
               	jne	<addr>
               	callq	<addr>
               	movl	$0xa2, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$-0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xf, (%rax)
               	movq	$0x1, <rip> # <addr>
               	jmp	<addr>
               	cmpq	$0x9d, %rax
               	jne	<addr>
               	callq	<addr>
               	movl	$0xa2, %edi
               	nop
               	callq	<addr>
               	movq	$0x1, <rip> # <addr>
               	jmp	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x9e, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1, (%rax)
               	cmpq	$0x80, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	negq	%rcx
               	movq	%rcx, (%rax)
               	callq	<addr>
               	movq	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$-0x1, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movl	$0xa2, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x1b, (%rax)
               	jmp	<addr>
               	cmpq	$0xa2, %rax
               	je	<addr>
               	cmpq	$0xa3, %rax
               	jne	<addr>
               	movq	<rip>, %rbx # <addr>
               	nopl	(%rax)
               	callq	<addr>
               	movl	$0xa2, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0xa, (%rax)
               	jne	<addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xa, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movl	$0x1, %ecx
               	movq	%rcx, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movl	$0x8, %edx
               	cmpq	$0x2, <rip> # <addr>
               	cmovgq	%rdx, %rcx
               	movq	%rcx, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movl	$0x19, %ecx
               	movl	$0x1a, %edx
               	cmpq	$0xa2, %rbx
               	cmovneq	%rdx, %rcx
               	movq	%rcx, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movl	$0xc, %ecx
               	movl	$0xb, %edx
               	cmpq	$0x0, <rip> # <addr>
               	cmovneq	%rdx, %rcx
               	movq	%rcx, (%rax)
               	jmp	<addr>
               	nopl	(%rax)
               	cmpq	$0x9, (%rax)
               	jne	<addr>
               	movq	$0xd, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x9, (%rax)
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	nop
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	nop
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	nopl	(%rax)
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	nopl	(%rax,%rax)
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	nopl	(%rax)
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2

<stmt>:
               	subq	$0x18, %rsp
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x89, %rax
               	jne	<addr>
               	callq	<addr>
               	nopl	(%rax)
               	cmpq	$0x28, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	movl	$0x8e, %edi
               	callq	<addr>
               	nopl	(%rax)
               	cmpq	$0x29, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x4, (%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rcx
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, (%rsp)
               	callq	<addr>
               	movq	(%rsp), %rcx
               	cmpq	$0x87, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x18, %rax
               	movq	%rax, (%rcx)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x2, (%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rcx
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, (%rsp)
               	callq	<addr>
               	movq	(%rsp), %rcx
               	movq	%rcx, (%rsp)
               	callq	<addr>
               	movq	(%rsp), %rcx
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, (%rcx)
               	addq	$0x18, %rsp
               	retq
               	nop
               	cmpq	$0x8d, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %r10
               	movq	%r10, 0x8(%rsp)
               	cmpq	$0x28, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	movl	$0x8e, %edi
               	callq	<addr>
               	nop
               	cmpq	$0x29, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x4, (%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %rcx
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, (%rsp)
               	callq	<addr>
               	movq	(%rsp), %rcx
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x2, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	0x8(%rsp), %r11
               	movq	%r11, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, (%rcx)
               	jmp	<addr>
               	cmpq	$0x8b, %rax
               	jne	<addr>
               	nopl	(%rax)
               	callq	<addr>
               	cmpq	$0x3b, <rip> # <addr>
               	je	<addr>
               	movl	$0x8e, %edi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x8, (%rax)
               	nopw	%cs:(%rax,%rax)
               	nopl	(%rax)
               	cmpq	$0x3b, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x7b, %rax
               	jne	<addr>
               	callq	<addr>
               	cmpq	$0x7d, <rip> # <addr>
               	je	<addr>
               	callq	<addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x7d, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	jmp	<addr>
               	cmpq	$0x3b, %rax
               	jne	<addr>
               	callq	<addr>
               	nop
               	jmp	<addr>
               	movl	$0x8e, %edi
               	callq	<addr>
               	cmpq	$0x3b, <rip> # <addr>
               	jne	<addr>
               	nopl	(%rax)
               	callq	<addr>
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	nopl	(%rax)
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rdi
               	callq	<addr>
               	ud2

<main>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	leaq	-0x1(%rdi), %r15
               	leaq	0x8(%rsi), %r13
               	testq	%r15, %r15
               	jle	<addr>
               	movq	(%r13), %rax
               	cmpb	$0x2d, (%rax)
               	jne	<addr>
               	cmpb	$0x73, 0x1(%rax)
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	decq	%r15
               	addq	$0x8, %r13
               	testq	%r15, %r15
               	jle	<addr>
               	movq	(%r13), %rax
               	cmpb	$0x2d, (%rax)
               	jne	<addr>
               	cmpb	$0x64, 0x1(%rax)
               	jne	<addr>
               	movq	$0x1, <rip> # <addr>
               	decq	%r15
               	addq	$0x8, %r13
               	cmpq	$0x1, %r15
               	jge	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	(%r13), %rdi
               	xorl	%esi, %esi
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rax, %rbx
               	testq	%rbx, %rbx
               	jge	<addr>
               	movq	(%r13), %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x40000, %edi          # imm = 0x40000
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi
               	movl	$0x40000, %esi          # imm = 0x40000
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x40000, %edi          # imm = 0x40000
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi
               	movl	$0x40000, %esi          # imm = 0x40000
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x40000, %edi          # imm = 0x40000
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi
               	movl	$0x40000, %esi          # imm = 0x40000
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x40000, %edi          # imm = 0x40000
               	callq	<addr>
               	movq	%rax, %r12
               	testq	%r12, %r12
               	jne	<addr>
               	leaq	<rip>, %rdi
               	movl	$0x40000, %esi          # imm = 0x40000
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	movl	$0x40000, %edx          # imm = 0x40000
               	callq	<addr>
               	movq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	movl	$0x40000, %edx          # imm = 0x40000
               	callq	<addr>
               	movq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	movl	$0x40000, %edx          # imm = 0x40000
               	callq	<addr>
               	leaq	<rip>, %rax
               	movq	%rax, <rip> # <addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x86, (%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x87, (%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x88, (%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x89, (%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x8a, (%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x8b, (%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x8c, (%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x8d, (%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x82, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1e, 0x28(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x82, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1f, 0x28(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x82, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x20, 0x28(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x82, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x21, 0x28(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x82, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x22, 0x28(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x82, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x23, 0x28(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x82, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x24, 0x28(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x82, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x25, 0x28(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x82, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x26, 0x28(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x86, (%rax)
               	callq	<addr>
               	movq	<rip>, %r10 # <addr>
               	movq	%r10, 0x38(%rsp)
               	movl	$0x40000, %edi          # imm = 0x40000
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi
               	movl	$0x40000, %esi          # imm = 0x40000
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	movq	%rbx, %rdi
               	movl	$0x3ffff, %edx          # imm = 0x3FFFF
               	callq	<addr>
               	testq	%rax, %rax
               	jg	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	$0x1, <rip> # <addr>
               	callq	<addr>
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %ebp
               	nopw	(%rax,%rax)
               	cmpq	$0x8a, %rax
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x3b, %rax
               	je	<addr>
               	cmpq	$0x7d, %rax
               	je	<addr>
               	movq	%rbp, %rbx
               	nopw	%cs:(%rax,%rax)
               	nopw	(%rax,%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	addq	$0x2, %rbx
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	je	<addr>
               	cmpq	$0x85, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x0, 0x18(%rax)
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, 0x20(%rax)
               	cmpq	$0x28, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x81, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rcx # <addr>
               	addq	$0x8, %rcx
               	movq	%rcx, 0x28(%rax)
               	callq	<addr>
               	xorl	%r14d, %r14d
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	movq	%rbx, %r14
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x29, %rax
               	je	<addr>
               	movl	$0x1, %ebx
               	nopl	(%rax,%rax)
               	cmpq	$0x8a, %rax
               	jne	<addr>
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	nopl	(%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	addq	$0x2, %rbx
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	je	<addr>
               	cmpq	$0x85, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x84, 0x18(%rax)
               	je	<addr>
               	movq	0x18(%rax), %rcx
               	movq	%rcx, 0x30(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x84, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	0x20(%rax), %rcx
               	movq	%rcx, 0x38(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	0x28(%rax), %rcx
               	movq	%rcx, 0x40(%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x1(%r14), %rbx
               	movq	%r14, 0x28(%rax)
               	callq	<addr>
               	cmpq	$0x2c, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	jmp	<addr>
               	nop
               	cmpq	$0x86, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	nopl	(%rax)
               	callq	<addr>
               	cmpq	$0x7b, <rip> # <addr>
               	jne	<addr>
               	incq	%r14
               	movq	%r14, <rip> # <addr>
               	nopl	(%rax)
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x8a, %rax
               	je	<addr>
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x86, %rax
               	jne	<addr>
               	movl	$0x1, %ebp
               	xorl	%eax, %eax
               	cmpq	$0x8a, <rip> # <addr>
               	cmovneq	%rax, %rbp
               	callq	<addr>
               	cmpq	$0x3b, <rip> # <addr>
               	je	<addr>
               	movq	%rbp, %rbx
               	nopl	(%rax,%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	addq	$0x2, %rbx
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x9f, <rip> # <addr>
               	je	<addr>
               	cmpq	$0x85, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x84, 0x18(%rax)
               	je	<addr>
               	movq	0x18(%rax), %rcx
               	movq	%rcx, 0x30(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x84, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	0x20(%rax), %rcx
               	movq	%rcx, 0x38(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	%rbx, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	0x28(%rax), %rcx
               	movq	%rcx, 0x40(%rax)
               	movq	<rip>, %rax # <addr>
               	incq	%r14
               	movq	%r14, 0x28(%rax)
               	callq	<addr>
               	cmpq	$0x2c, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	nopl	(%rax)
               	cmpq	$0x3b, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x8a, %rax
               	je	<addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x6, (%rax)
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	%r14, %rdx
               	subq	<rip>, %rdx # <addr>
               	movq	%rdx, (%rax)
               	cmpq	$0x7d, <rip> # <addr>
               	je	<addr>
               	callq	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x7d, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	movq	%rax, <rip> # <addr>
               	movq	$0x8, (%rax)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	addq	$0x48, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x0, (%rax)
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x84, 0x18(%rax)
               	jne	<addr>
               	movq	0x30(%rax), %rcx
               	movq	%rcx, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	0x38(%rax), %rcx
               	movq	%rcx, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	0x40(%rax), %rcx
               	movq	%rcx, 0x28(%rax)
               	nop
               	jmp	<addr>
               	cmpq	$0x2c, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	nopl	(%rax)
               	cmpq	$0x3b, %rax
               	jne	<addr>
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x83, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, 0x28(%rax)
               	addq	$0x8, <rip> # <addr>
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x86, %rax
               	jne	<addr>
               	callq	<addr>
               	xorl	%ebp, %ebp
               	jmp	<addr>
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x88, %rax
               	jne	<addr>
               	callq	<addr>
               	cmpq	$0x7b, <rip> # <addr>
               	je	<addr>
               	nopl	(%rax,%rax)
               	callq	<addr>
               	cmpq	$0x7b, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	xorl	%ebx, %ebx
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x7d, %rax
               	je	<addr>
               	cmpq	$0x85, %rax
               	jne	<addr>
               	callq	<addr>
               	nopl	(%rax)
               	cmpq	$0x8e, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x80, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %r14 # <addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	$0x80, 0x18(%rax)
               	movq	<rip>, %rax # <addr>
               	movq	$0x1, 0x20(%rax)
               	movq	<rip>, %rax # <addr>
               	leaq	0x1(%r14), %rbx
               	movq	%r14, 0x28(%rax)
               	cmpq	$0x2c, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x7d, %rax
               	jne	<addr>
               	jmp	<addr>
               	movq	%rbx, %r14
               	jmp	<addr>
               	callq	<addr>
               	jmp	<addr>
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	movq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	0x38(%rsp), %r10
               	movq	0x28(%r10), %r14
               	testq	%r14, %r14
               	jne	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x40000, %eax          # imm = 0x40000
               	addq	%rax, %r12
               	leaq	-0x8(%r12), %rax
               	movq	$0x26, (%rax)
               	addq	$-0x8, %rax
               	movq	$0xd, (%rax)
               	leaq	-0x8(%rax), %rcx
               	movq	%r15, (%rcx)
               	addq	$-0x8, %rcx
               	movq	%r13, (%rcx)
               	leaq	-0x8(%rcx), %rbx
               	movq	%rax, (%rbx)
               	xorl	%r13d, %r13d
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopl	(%rax,%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	leaq	<rip>, %rax
               	leaq	(%r15,%r15,4), %rcx
               	leaq	(%rax,%rcx), %rdx
               	movq	%r13, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	cmpq	$0x7, %r15
               	jg	<addr>
               	movq	(%r14), %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	testq	%r15, %r15
               	jne	<addr>
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %rax
               	shlq	$0x3, %rax
               	leaq	(%r12,%rax), %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x1, %r15
               	jne	<addr>
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	cmpq	$0x2, %r15
               	jne	<addr>
               	movq	(%r14), %r14
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopl	(%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x3, %r15
               	jne	<addr>
               	addq	$-0x8, %rbx
               	leaq	0x8(%r14), %rax
               	movq	%rax, (%rbx)
               	movq	-0x8(%rax), %r14
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x4, %r15
               	jne	<addr>
               	nopl	(%rax)
               	testq	%rbp, %rbp
               	je	<addr>
               	addq	$0x8, %r14
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	movq	(%r14), %r14
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x5, %r15
               	jne	<addr>
               	nopw	(%rax,%rax)
               	testq	%rbp, %rbp
               	je	<addr>
               	movq	(%r14), %r14
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	addq	$0x8, %r14
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x6, %r15
               	jne	<addr>
               	leaq	-0x8(%rbx), %rax
               	movq	%r12, (%rax)
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %rcx
               	shlq	$0x3, %rcx
               	movq	%rax, %rbx
               	subq	%rcx, %rbx
               	movq	%rax, %r12
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x7, %r15
               	jne	<addr>
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %rax
               	shlq	$0x3, %rax
               	addq	%rax, %rbx
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x8, %r15
               	jne	<addr>
               	leaq	0x8(%r12), %rax
               	movq	-0x8(%rax), %r12
               	leaq	0x8(%rax), %rbx
               	movq	-0x8(%rbx), %r14
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x9, %r15
               	jne	<addr>
               	movq	(%rbp), %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0xa, %r15
               	jne	<addr>
               	movsbq	(%rbp), %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0xb, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	movq	-0x8(%rbx), %rax
               	movq	%rbp, (%rax)
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	nopl	(%rax)
               	jmp	<addr>
               	cmpq	$0xc, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	movq	-0x8(%rbx), %rax
               	movb	%bpl, (%rax)
               	movsbq	%bpl, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0xd, %r15
               	jne	<addr>
               	addq	$-0x8, %rbx
               	movq	%rbp, (%rbx)
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopl	(%rax,%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0xe, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	orq	-0x8(%rbx), %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nop
               	cmpq	$0xf, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	xorq	-0x8(%rbx), %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopl	(%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x10, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	andq	-0x8(%rbx), %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nop
               	cmpq	$0x11, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	cmpq	%rbp, -0x8(%rbx)
               	sete	%bpl
               	movzbq	%bpl, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x12, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	cmpq	%rbp, -0x8(%rbx)
               	setne	%bpl
               	movzbq	%bpl, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x13, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	cmpq	%rbp, -0x8(%rbx)
               	setl	%bpl
               	movzbq	%bpl, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x14, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	cmpq	%rbp, -0x8(%rbx)
               	setg	%bpl
               	movzbq	%bpl, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x15, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	cmpq	%rbp, -0x8(%rbx)
               	setle	%bpl
               	movzbq	%bpl, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x16, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	cmpq	%rbp, -0x8(%rbx)
               	setge	%bpl
               	movzbq	%bpl, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x17, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	movq	-0x8(%rbx), %rax
               	shlxq	%rbp, %rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	nop
               	jmp	<addr>
               	cmpq	$0x18, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	movq	-0x8(%rbx), %rax
               	sarxq	%rbp, %rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x19, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	addq	-0x8(%rbx), %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopl	(%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x1a, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	movq	-0x8(%rbx), %rax
               	negq	%rbp
               	addq	%rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	nopl	(%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x1b, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	imulq	-0x8(%rbx), %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	cmpq	$0x1c, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	movq	-0x8(%rbx), %rax
               	cqto
               	idivq	%rbp
               	movq	%rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nopl	(%rax)
               	cmpq	$0x1d, %r15
               	jne	<addr>
               	addq	$0x8, %rbx
               	movq	-0x8(%rbx), %rcx
               	movq	%rcx, %rax
               	cqto
               	idivq	%rbp
               	movq	%rdx, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x1e, %r15
               	jne	<addr>
               	movq	0x8(%rbx), %rdi
               	movq	(%rbx), %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpq	$0x1f, %r15
               	jne	<addr>
               	movq	0x10(%rbx), %rdi
               	movq	0x8(%rbx), %rsi
               	movq	(%rbx), %rdx
               	callq	<addr>
               	movq	%rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpq	$0x20, %r15
               	jne	<addr>
               	movq	(%rbx), %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nop
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x21, %r15
               	jne	<addr>
               	movq	0x8(%r14), %rax
               	shlq	$0x3, %rax
               	addq	%rbx, %rax
               	movq	-0x8(%rax), %rdi
               	movq	-0x10(%rax), %rsi
               	movq	-0x18(%rax), %rdx
               	movq	-0x20(%rax), %rcx
               	movq	-0x28(%rax), %r8
               	movq	-0x30(%rax), %r9
               	movb	$0x0, %al
               	nop
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x22, %r15
               	jne	<addr>
               	movq	(%rbx), %rdi
               	nopl	(%rax)
               	callq	<addr>
               	movq	%rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	cmpq	$0x23, %r15
               	jne	<addr>
               	movq	(%rbx), %rdi
               	nopl	(%rax)
               	callq	<addr>
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	nop
               	jmp	<addr>
               	cmpq	$0x24, %r15
               	jne	<addr>
               	movq	0x10(%rbx), %rdi
               	movq	0x8(%rbx), %rsi
               	movq	(%rbx), %rdx
               	callq	<addr>
               	movq	%rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	nopl	(%rax)
               	cmpq	$0x25, %r15
               	jne	<addr>
               	movq	0x10(%rbx), %rdi
               	movq	0x8(%rbx), %rsi
               	movq	(%rbx), %rdx
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	%rax, %rbp
               	addq	$0x8, %r14
               	movq	-0x8(%r14), %r15
               	incq	%r13
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	jmp	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	jmp	<addr>
               	cmpq	$0x26, %r15
               	jne	<addr>
               	movq	(%rbx), %rsi
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	(%rbx), %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	%r15, %rsi
               	movq	%r13, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$-0x1, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
