
queens.x64:	file format elf64-x86-64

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

<solve>:
               	cmpl	$0x8, %esi
               	je	<addr>
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	movslq	%esi, %r14
               	xorl	%ebx, %ebx
               	leal	0x1(%r14), %r13d
               	movq	%rbx, %r15
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x8, %ebx
               	jge	<addr>
               	xorl	%eax, %eax
               	cmpl	%r14d, %eax
               	jge	<addr>
               	movl	%r14d, %edx
               	subl	%eax, %edx
               	movslq	(%rbp,%rax,4), %rsi
               	movq	%rbx, %rcx
               	subq	%rsi, %rcx
               	movq	%rcx, %rsi
               	negq	%rsi
               	testl	%ecx, %ecx
               	cmovlq	%rsi, %rcx
               	cmpl	%ebx, (%rbp,%rax,4)
               	je	<addr>
               	cmpl	%ecx, %edx
               	je	<addr>
               	incq	%rax
               	nopw	(%rax,%rax)
               	cmpl	%r14d, %eax
               	jl	<addr>
               	movl	%ebx, (%rbp,%r14,4)
               	movq	%rbp, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	addl	%eax, %r15d
               	jmp	<addr>
               	movq	%r15, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	retq
               	movl	$0x1, %eax
               	retq

<main>:
               	subq	$0x28, %rsp
               	leaq	(%rsp), %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	cmpl	$0x5c, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
