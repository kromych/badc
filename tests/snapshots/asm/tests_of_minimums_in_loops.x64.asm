
tests_of_minimums_in_loops.x64:	file format elf64-x86-64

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

<mixed>:
               	cmpq	%rsi, %rdi
               	jge	<addr>
               	movq	%rdi, %rax
               	movq	%rsi, %rdx
               	cmpq	%rsi, %rax
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %rax
               	setle	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	cmpq	%rdi, %rdx
               	setge	%r9b
               	movzbq	%r9b, %r9
               	shlq	$0x2, %r9
               	orq	%r9, %rcx
               	cmpq	%rsi, %rax
               	setl	%r9b
               	movzbq	%r9b, %r9
               	shlq	$0x3, %r9
               	orq	%r9, %rcx
               	cmpq	%rdi, %rdx
               	setne	%r9b
               	movzbq	%r9b, %r9
               	shlq	$0x4, %r9
               	orq	%r9, %rcx
               	orq	%rcx, %r8
               	movq	%r8, %rcx
               	orq	$0x20, %rcx
               	cmpl	%esi, %eax
               	movq	%r8, %rax
               	cmovleq	%rcx, %rax
               	movq	%rax, %rcx
               	orq	$0x40, %rcx
               	cmpl	%edi, %edx
               	cmovaeq	%rcx, %rax
               	retq
               	cmpq	%rsi, %rdi
               	jle	<addr>
               	movq	%rsi, %rax
               	movq	%rdi, %rdx
               	jmp	<addr>
               	movq	%rsi, %rax
               	jmp	<addr>

<mixed_ref>:
               	subq	$0x38, %rsp
               	movq	%rdi, (%rsp)
               	movq	%rsi, 0x10(%rsp)
               	movq	(%rsp), %rax
               	movq	0x10(%rsp), %rcx
               	cmpq	%rcx, %rax
               	jge	<addr>
               	movq	(%rsp), %rax
               	movq	%rax, 0x20(%rsp)
               	movq	(%rsp), %rax
               	movq	0x10(%rsp), %rcx
               	cmpq	%rcx, %rax
               	jle	<addr>
               	movq	(%rsp), %rax
               	movq	%rax, 0x28(%rsp)
               	movq	0x20(%rsp), %rax
               	movq	0x10(%rsp), %rcx
               	cmpq	%rcx, %rax
               	setbe	%cl
               	movzbq	%cl, %rcx
               	movq	0x20(%rsp), %rax
               	movq	0x10(%rsp), %rdx
               	cmpq	%rdx, %rax
               	setle	%al
               	movzbq	%al, %rax
               	shlq	%rax
               	movq	0x28(%rsp), %rdx
               	movq	(%rsp), %rsi
               	cmpq	%rsi, %rdx
               	setge	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x2, %rdx
               	orq	%rdx, %rax
               	movq	0x20(%rsp), %rdx
               	movq	0x10(%rsp), %rsi
               	cmpq	%rsi, %rdx
               	setl	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x3, %rdx
               	orq	%rdx, %rax
               	movq	0x28(%rsp), %rdx
               	movq	(%rsp), %rsi
               	cmpq	%rsi, %rdx
               	setne	%dl
               	movzbq	%dl, %rdx
               	shlq	$0x4, %rdx
               	orq	%rdx, %rax
               	orq	%rax, %rcx
               	movq	0x20(%rsp), %rax
               	movq	0x10(%rsp), %rdx
               	movq	%rcx, %rsi
               	orq	$0x20, %rsi
               	cmpl	%edx, %eax
               	movq	%rcx, %rax
               	cmovleq	%rsi, %rax
               	movq	0x28(%rsp), %rcx
               	movq	(%rsp), %rdx
               	movq	%rax, %rsi
               	orq	$0x40, %rsi
               	cmpl	%edx, %ecx
               	cmovaeq	%rsi, %rax
               	addq	$0x38, %rsp
               	retq
               	movq	0x10(%rsp), %rax
               	jmp	<addr>
               	movq	0x10(%rsp), %rax
               	jmp	<addr>

<steps>:
               	subq	$0x18, %rsp
               	leaq	(%rsp), %rdx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdx)
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movswq	%ax, %rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	%rax, %rsi
               	andq	$0x1, %rsi
               	jmpq	*(%rsp,%rsi,8)
               	addl	$0x2, %ecx
               	incl	%eax
               	movswq	%ax, %rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	jmp	<addr>
               	incl	%ecx
               	incl	%eax
               	movswq	%ax, %rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	addq	$0x18, %rsp
               	retq

<main>:
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movl	$0x1, %ebx
               	xorl	%ebp, %ebp
               	jmp	<addr>
               	incq	%rbp
               	cmpl	$0x64, %ebp
               	jge	<addr>
               	leaq	<rip>, %rcx # <addr>
               	imulq	$0x1999999a, %rbp, %rax # imm = 0x1999999A
               	shrq	$0x20, %rax
               	movq	(%rcx,%rax,8), %r14
               	imulq	$0xa, %rax, %rax
               	movq	%rbp, %rdx
               	subq	%rax, %rdx
               	movq	(%rcx,%rdx,8), %r15
               	movq	%r14, %rdi
               	movq	%r15, %rsi
               	callq	<addr>
               	movq	%rax, %r13
               	movq	%r14, %rdi
               	movq	%r15, %rsi
               	callq	<addr>
               	cmpl	%eax, %r13d
               	je	<addr>
               	incl	%ebx
               	movq	%r14, %rdi
               	movq	%r15, %rsi
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%r14, %rsi
               	movq	%r15, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	nopl	(%rax)
               	jmp	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	incl	%ebx
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, %rdx
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	incl	%ebx
               	movl	$0x1, %edi
               	callq	<addr>
               	movq	%rax, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x1, %esi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x2, %edi
               	callq	<addr>
               	cmpl	$0x3, %eax
               	je	<addr>
               	incl	%ebx
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x2, %esi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x3, %edi
               	callq	<addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	incl	%ebx
               	movl	$0x3, %edi
               	callq	<addr>
               	movq	%rax, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3, %esi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x4, %edi
               	callq	<addr>
               	cmpl	$0x6, %eax
               	je	<addr>
               	incl	%ebx
               	movl	$0x4, %edi
               	callq	<addr>
               	movq	%rax, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x4, %esi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x5, %edi
               	callq	<addr>
               	cmpl	$0x8, %eax
               	je	<addr>
               	incl	%ebx
               	movl	$0x5, %edi
               	callq	<addr>
               	movq	%rax, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x5, %esi
               	movb	$0x0, %al
               	callq	<addr>
               	testl	%ebx, %ebx
               	setne	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	retq
