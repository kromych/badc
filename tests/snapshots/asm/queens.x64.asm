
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
               	movq	%rdi, %r14
               	movslq	%esi, %rbp
               	xorl	%ebx, %ebx
               	leal	0x1(%rbp), %r13d
               	movq	%rbx, %r15
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x8, %ebx
               	jge	<addr>
               	xorl	%eax, %eax
               	cmpl	%ebp, %eax
               	jge	<addr>
               	movl	%ebp, %esi
               	subl	%eax, %esi
               	movslq	(%r14,%rax,4), %rdx
               	movq	%rbx, %rcx
               	subq	%rdx, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	testl	%ecx, %ecx
               	cmovlq	%rdi, %rcx
               	cmpl	%ebx, %edx
               	je	<addr>
               	cmpl	%ecx, %esi
               	je	<addr>
               	incq	%rax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	movl	%ebx, (%r14,%rbp,4)
               	movq	%r14, %rdi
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
