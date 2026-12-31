
pattern_match_posix.x64:	file format elf64-x86-64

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

<main>:
               	subq	$0x58, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	leaq	<rip>, %rax # <addr>
               	imulq	$0x18, %rbx, %rcx
               	leaq	(%rax,%rcx), %rbp
               	movq	(%rbp), %rdi
               	movq	0x8(%rbp), %rsi
               	movl	0x10(%rbp), %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	0x14(%rbp), %eax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0x37, %ebx
               	jl	<addr>
               	xorl	%ebp, %ebp
               	jmp	<addr>
               	leaq	0x20(%rsp), %rdi
               	callq	<addr>
               	incq	%rbp
               	cmpl	$0x2f, %ebp
               	jge	<addr>
               	leaq	<rip>, %rax # <addr>
               	imulq	$0x30, %rbp, %rcx
               	leaq	(%rax,%rcx), %rbx
               	movq	(%rbx), %rsi
               	movl	0x8(%rbx), %edx
               	leaq	0x20(%rsp), %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movabsq	$-0x100000002, %rax     # imm = 0xFFFFFFFEFFFFFFFE
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	0x10(%rbx), %rsi
               	movl	0x18(%rbx), %r8d
               	leaq	0x20(%rsp), %rdi
               	movl	$0x2, %edx
               	leaq	0x10(%rsp), %rcx
               	callq	<addr>
               	movslq	%eax, %rax
               	xorl	%ecx, %ecx
               	movl	$0x1, %edx
               	testq	%rax, %rax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	cmpl	0x1c(%rbx), %eax
               	jne	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	%cs:0x10(%rsp), %eax
               	cmpl	0x20(%rbx), %eax
               	jne	<addr>
               	movl	0x14(%rsp), %eax
               	cmpl	0x24(%rbx), %eax
               	jne	<addr>
               	movl	0x18(%rsp), %eax
               	cmpl	0x28(%rbx), %eax
               	jne	<addr>
               	movl	%cs:0x1c(%rsp), %eax
               	cmpl	0x2c(%rbx), %eax
               	je	<addr>
               	leaq	0x20(%rsp), %rdi
               	callq	<addr>
               	leal	0x38(%rbp), %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x20(%rsp), %rdi
               	callq	<addr>
               	leal	0x38(%rbp), %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x58, %rsp
               	retq
               	leal	0x38(%rbp), %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x58, %rsp
               	retq
               	leal	0x1(%rbx), %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x58, %rsp
               	retq
