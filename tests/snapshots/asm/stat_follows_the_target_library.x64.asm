
stat_follows_the_target_library.x64:	file format elf64-x86-64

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
               	subq	$0x1c8, %rsp            # imm = 0x1C8
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x10, %rsp
               	movq	%rsi, %rbp
               	cmpl	$0x1, %edi
               	jle	<addr>
               	movq	0x8(%rbp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movq	%rax, %rbx
               	testq	%rbx, %rbx
               	jne	<addr>
               	movl	$0x1, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
               	movq	%rbx, %rdi
               	xorl	%esi, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	%r10, 0x28(%rsp)
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %rdi
               	leaq	0x30(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %r10
               	movq	%r10, 0x20(%rsp)
               	movq	0x8(%rbp), %rdi
               	leaq	0xc0(%rsp), %rsi
               	callq	<addr>
               	movq	0x30(%rsp), %rcx
               	cmpq	0xc0(%rsp), %rcx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movq	0x38(%rsp), %rcx
               	cmpq	0xc8(%rsp), %rcx
               	sete	%sil
               	movzbq	%sil, %rsi
               	movq	0x60(%rsp), %rdi
               	movq	0x28(%rsp), %rcx
               	cmpq	%rcx, %rdi
               	sete	%dil
               	movzbq	%dil, %rdi
               	xorl	%r9d, %r9d
               	testq	%rdi, %rdi
               	je	<addr>
               	cmpq	%rcx, 0xf0(%rsp)
               	sete	%r9b
               	movzbq	%r9b, %r9
               	movl	0x48(%rsp), %ecx
               	cmpl	0xd8(%rsp), %ecx
               	sete	%dil
               	movzbq	%dil, %rdi
               	andl	$0xf000, %ecx           # imm = 0xF000
               	cmpl	$0x8000, %ecx           # imm = 0x8000
               	sete	%cl
               	movzbq	%cl, %rcx
               	movq	%rdi, (%rsp)
               	movq	%rcx, 0x8(%rsp)
               	movq	%rdx, %rcx
               	movq	%rsi, %r8
               	movq	%rax, %rdx
               	leaq	<rip>, %rdi
               	movq	0x20(%rsp), %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	movl	$0x0, (%rax)
               	leaq	<rip>, %rdi
               	leaq	0x150(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %rbp
               	callq	<addr>
               	cmpl	$0x2, (%rax)
               	sete	%dl
               	movzbq	%dl, %rdx
               	movq	%rbp, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	leaq	0x150(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %rsi
               	movl	0x168(%rsp), %eax
               	andl	$0xf000, %eax           # imm = 0xF000
               	cmpl	$0x4000, %eax           # imm = 0x4000
               	sete	%dl
               	movzbq	%dl, %rdx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x1c8, %rsp            # imm = 0x1C8
               	retq
