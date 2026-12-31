
stdio_memory_streams.x64:	file format elf64-x86-64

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
               	subq	$0x80, %rsp
               	pushq	%rbx
               	movq	$0x0, 0x28(%rsp)
               	movq	$0x63, 0x30(%rsp)
               	leaq	0x28(%rsp), %rdi
               	leaq	0x30(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %rbx
               	testq	%rbx, %rbx
               	jne	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi
               	leaq	<rip>, %rdx
               	movl	$0x2a, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	cmpq	$0x6, 0x30(%rsp)
               	jne	<addr>
               	movq	0x28(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	xorl	%ecx, %ecx
               	movq	%rcx, 0x18(%rsp)
               	movq	%rbx, %rsi
               	movl	$0x78, %edi
               	callq	<addr>
               	movq	0x18(%rsp), %rcx
               	incl	%ecx
               	cmpl	$0x2710, %ecx           # imm = 0x2710
               	jl	<addr>
               	movq	%rbx, %rdi
               	movl	$0x2, %esi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	cmpq	$0x2, 0x30(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	cmpq	$0x6, 0x30(%rsp)
               	jne	<addr>
               	movq	0x28(%rsp), %rdi
               	movl	(%rdi), %eax
               	xorl	$0x650a6261, %eax       # imm = 0x650A6261
               	movzwq	0x4(%rdi), %rcx
               	xorl	$0x646e, %ecx           # imm = 0x646E
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	callq	<addr>
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	movzbq	0x8(%rax), %r10
               	movb	%r10b, 0x8(%rdi)
               	movl	$0x0, 0x38(%rsp)
               	leaq	0x40(%rsp), %rax
               	movq	$0x0, (%rax)
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %rdx
               	callq	<addr>
               	movq	%rax, %rbx
               	testq	%rbx, %rbx
               	je	<addr>
               	movq	%rbx, %rdi
               	leaq	<rip>, %rsi
               	leaq	0x38(%rsp), %rdx
               	leaq	0x40(%rsp), %rcx
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x2, %rax
               	jne	<addr>
               	cmpl	$0xc, 0x38(%rsp)
               	jne	<addr>
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movabsq	$0x2323232323232323, %rax # imm = 0x2323232323232323
               	movq	%rax, 0x60(%rsp)
               	movq	%rax, 0x68(%rsp)
               	leaq	0x60(%rsp), %rdi
               	movl	$0x10, %esi
               	leaq	<rip>, %rdx
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x60(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x60(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	leaq	0x70(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movl	$0x10, %esi
               	leaq	<rip>, %rdx
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x70(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	leaq	0x48(%rsp), %rax
               	movq	$0x0, (%rax)
               	xorl	%edi, %edi
               	movl	$0x20, %esi
               	leaq	<rip>, %rdx
               	callq	<addr>
               	movq	%rax, %rbx
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rbx, %rcx
               	leaq	0x48(%rsp), %rdi
               	movl	$0x1, %esi
               	movl	$0x7, %edx
               	callq	<addr>
               	cmpq	$0x7, %rax
               	jne	<addr>
               	leaq	0x48(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x80, %rsp
               	retq
