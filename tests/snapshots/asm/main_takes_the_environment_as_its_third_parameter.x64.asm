
main_takes_the_environment_as_its_third_parameter.x64:	file format elf64-x86-64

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
               	subq	$0x118, %rsp            # imm = 0x118
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdx, %rbx
               	testq	%rbx, %rbx
               	je	<addr>
               	cmpq	$0x0, (%rbx)
               	jne	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	addq	$0x8, %rbx
               	movq	(%rbx), %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	0x1(%rax), %rdi
               	movl	$0x3d, %esi
               	nop
               	callq	<addr>
               	movq	%rax, %rbp
               	testq	%rbp, %rbp
               	je	<addr>
               	movq	(%rbx), %rsi
               	cmpb	$0x3d, (%rsi)
               	je	<addr>
               	movq	%rbp, %rcx
               	subq	%rsi, %rcx
               	nop
               	cmpq	$0x100, %rcx            # imm = 0x100
               	jae	<addr>
               	movq	%rcx, 0x18(%rsp)
               	movq	%rcx, %rdx
               	leaq	0x20(%rsp), %rdi
               	callq	<addr>
               	movq	0x18(%rsp), %rcx
               	leaq	0x20(%rsp), %rdi
               	movb	$0x0, 0x20(%rsp,%rcx)
               	callq	<addr>
               	movq	%rax, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	leaq	0x1(%rbp), %rsi
               	nopl	(%rax,%rax)
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x118, %rsp            # imm = 0x118
               	retq
