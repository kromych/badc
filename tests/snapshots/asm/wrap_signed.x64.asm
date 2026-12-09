
wrap_signed.x64:	file format elf64-x86-64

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

<wrap_up>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	testl	%edi, %edi
               	jle	<addr>
               	movslq	%edi, %rdx
               	addq	%rdx, %rcx
               	incl	%eax
               	incl	%edi
               	testl	%edi, %edi
               	jg	<addr>
               	movl	%eax, (%rsi)
               	movq	%rcx, %rax
               	retq

<le_max>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%esi, %edi
               	jg	<addr>
               	movslq	%edi, %rdx
               	addq	%rdx, %rcx
               	incl	%eax
               	cmpl	$0x4, %eax
               	je	<addr>
               	incl	%edi
               	nopl	(%rax,%rax)
               	cmpl	%esi, %edi
               	jle	<addr>
               	movq	%rcx, %rax
               	retq

<ne_bound>:
               	xorl	%eax, %eax
               	cmpl	%esi, %edi
               	je	<addr>
               	movslq	%edi, %rcx
               	addq	%rcx, %rax
               	incl	%edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	retq

<step_var>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%esi, %edi
               	jge	<addr>
               	movslq	%edi, %rdx
               	addq	%rdx, %rcx
               	incl	%eax
               	cmpl	$0x3, %eax
               	je	<addr>
               	addl	$0x4, %edi
               	nopl	(%rax)
               	cmpl	%esi, %edi
               	jl	<addr>
               	movq	%rcx, %rax
               	retq

<wrap_down>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	testl	%edi, %edi
               	jge	<addr>
               	movslq	%edi, %rdx
               	addq	%rdx, %rcx
               	incl	%eax
               	decl	%edi
               	testl	%edi, %edi
               	jl	<addr>
               	movl	%eax, (%rsi)
               	movq	%rcx, %rax
               	retq

<two_back_edges>:
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	cmpl	%esi, %edi
               	jge	<addr>
               	incl	%eax
               	cmpl	$0x5, %eax
               	je	<addr>
               	testb	$0x1, %al
               	je	<addr>
               	incl	%edi
               	cmpl	%esi, %edi
               	jl	<addr>
               	jmp	<addr>
               	movslq	%edi, %rdi
               	addq	%rdi, %rdx
               	addl	$0x2, %edi
               	cmpl	%esi, %edi
               	jl	<addr>
               	movl	%edi, (%rcx)
               	movq	%rdx, %rax
               	retq

<other_guard>:
               	leal	0x1(%rdi), %eax
               	movslq	%eax, %rax
               	retq

<guard_then_join>:
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	cmpl	$0x64, %edi
               	cmovlq	%rcx, %rax
               	leal	0x1(%rdi), %ecx
               	movslq	%ecx, %rcx
               	addq	%rcx, %rax
               	retq

<sum_nonzero>:
               	leal	(%rdi,%rsi), %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	xorl	%eax, %eax
               	retq

<pre_inc>:
               	leal	0x1(%rdi), %eax
               	movslq	%eax, %rax
               	retq

<step_by>:
               	leal	0x2(%rdi), %eax
               	movslq	%eax, %rax
               	retq

<neg>:
               	movl	%edi, %eax
               	negl	%eax
               	movslq	%eax, %rax
               	retq

<main>:
               	subq	$0x28, %rsp
               	movl	$0x7fffffff, 0x10(%rsp) # imm = 0x7FFFFFFF
               	movl	$0x80000000, 0x18(%rsp) # imm = 0x80000000
               	movl	$0x0, (%rsp)
               	movl	$0x0, 0x8(%rsp)
               	movl	0x10(%rsp), %eax
               	leal	-0x2(%rax), %edi
               	leaq	(%rsp), %rsi
               	callq	<addr>
               	movabsq	$0x17ffffffa, %r11      # imm = 0x17FFFFFFA
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	(%rsp), %eax
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %eax
               	leal	-0x1(%rax), %edi
               	movl	0x10(%rsp), %esi
               	movl	$0x4, %edx
               	callq	<addr>
               	cmpq	$-0x2, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %eax
               	leal	-0x1(%rax), %edi
               	movl	0x18(%rsp), %eax
               	leal	0x2(%rax), %esi
               	callq	<addr>
               	cmpq	$-0x2, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %eax
               	leal	-0x5(%rax), %edi
               	movl	0x10(%rsp), %esi
               	movl	$0x4, %edx
               	movl	$0x3, %ecx
               	callq	<addr>
               	cmpq	$0x7ffffffa, %rax       # imm = 0x7FFFFFFA
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x18(%rsp), %eax
               	leal	0x1(%rax), %edi
               	leaq	(%rsp), %rsi
               	callq	<addr>
               	movabsq	$-0xffffffff, %r11      # imm = 0xFFFFFFFF00000001
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	(%rsp), %eax
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %eax
               	leal	-0x2(%rax), %edi
               	movl	0x10(%rsp), %esi
               	movl	$0x5, %edx
               	leaq	0x8(%rsp), %rcx
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x8(%rsp), %eax
               	cmpl	$0x80000003, %eax       # imm = 0x80000003
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	xorl	%esi, %esi
               	callq	<addr>
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	callq	<addr>
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x18(%rsp), %edi
               	movl	0x18(%rsp), %esi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	movl	$0x1, %esi
               	callq	<addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	callq	<addr>
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	movl	$0x2, %esi
               	callq	<addr>
               	cmpq	$-0x7fffffff, %rax      # imm = 0x80000001
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x18(%rsp), %edi
               	callq	<addr>
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
