
rotate_variable_count.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	xorl	%r9d, %r9d
               	leaq	<rip>, %r10
               	movl	$0x1, %esi
               	movl	%esi, (%rsp)
               	jmp	<addr>
               	movq	(%r10,%r9,8), %rdi
               	movslq	(%rsp), %rcx
               	movq	%rdi, %r11
               	rorq	%cl, %r11
               	movl	(%rsp), %r8d
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jge	<addr>
               	shlxq	%rax, %rsi, %rdx
               	andq	%rdi, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movl	%eax, %edx
               	subl	%r8d, %edx
               	andq	$0x3f, %rdx
               	shlxq	%rdx, %rsi, %rdx
               	orq	%rdx, %rcx
               	jmp	<addr>
               	nopl	(%rax)
               	cmpq	%rcx, %r11
               	jne	<addr>
               	movl	(%rsp), %eax
               	incl	%eax
               	movl	%eax, (%rsp)
               	movl	(%rsp), %eax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	incq	%r9
               	cmpl	$0x6, %r9d
               	jb	<addr>
               	movabsq	$0x123456789abcdef, %rdi # imm = 0x123456789ABCDEF
               	movq	%rdi, 0x8(%rsp)
               	movq	0x8(%rsp), %r8
               	shrq	$0x7, %r8
               	movq	0x8(%rsp), %rax
               	shlq	$0x39, %rax
               	orq	%rax, %r8
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x40, %eax
               	jge	<addr>
               	movl	$0x1, %esi
               	shlxq	%rax, %rsi, %rdx
               	andq	%rdi, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	leal	%cs:-0x7(%rax), %edx
               	andq	$0x3f, %rdx
               	shlxq	%rdx, %rsi, %rdx
               	orq	%rdx, %rcx
               	jmp	<addr>
               	cmpq	%rcx, %r8
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
