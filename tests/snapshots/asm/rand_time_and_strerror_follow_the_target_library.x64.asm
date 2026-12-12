
rand_time_and_strerror_follow_the_target_library.x64:	file format elf64-x86-64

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
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	callq	<addr>
               	movq	%rax, %rbx
               	callq	<addr>
               	movq	%rax, %rbp
               	movl	$0x1, %edi
               	callq	<addr>
               	movslq	%ebx, %r14
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	%rax, %r14
               	sete	%r14b
               	movzbq	%r14b, %r14
               	movslq	%ebp, %r15
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	%rax, %r15
               	sete	%dl
               	movzbq	%dl, %rdx
               	movq	%r14, %rsi
               	movq	%rbp, %r8
               	movq	%rbx, %rcx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x2a, %edi
               	callq	<addr>
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	$0x0, 0x28(%rsp)
               	leaq	0x28(%rsp), %rdi
               	callq	<addr>
               	cmpq	$0x5f5e1000, %rax       # imm = 0x5F5E1000
               	setg	%bl
               	movzbq	%bl, %rbx
               	cmpq	0x28(%rsp), %rax
               	sete	%bpl
               	movzbq	%bpl, %rbp
               	callq	<addr>
               	testq	%rax, %rax
               	setge	%r14b
               	movzbq	%r14b, %r14
               	movl	$0xa, %edi
               	movl	$0x4, %esi
               	callq	<addr>
               	movq	%rbx, %rsi
               	movq	%r14, %rcx
               	movq	%rbp, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x1, %al
               	callq	<addr>
               	movl	$0x2, %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movl	$0x22, %edi
               	callq	<addr>
               	movq	%rax, %rbp
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	%rbx, %rsi
               	movq	%rbp, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	movl	$0xd, (%rax)
               	leaq	<rip>, %rdi
               	callq	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
