
a_step_tested_again_after_compares.x64:	file format elf64-x86-64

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

<report>:
               	addl	$0x1, <rip> # <addr>
               	retq

<classify>:
               	testq	%rdi, %rdi
               	je	<addr>
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	xorl	%ebp, %ebp
               	nopw	%cs:(%rax,%rax)
               	movq	%rbx, %r14
               	addq	$0x9, %r14
               	jne	<addr>
               	callq	<addr>
               	movzbq	(%r14), %rax
               	andl	$0x38, %eax
               	testl	%eax, %eax
               	sete	%r15b
               	movzbq	%r15b, %r15
               	nop
               	testq	%r14, %r14
               	jne	<addr>
               	callq	<addr>
               	movzbq	(%r14), %rax
               	andl	$0x7, %eax
               	cmpl	$0x6, %eax
               	sete	%al
               	movzbq	%al, %rax
               	xorq	%r15, %rax
               	leaq	0x64(%rbp), %rcx
               	testq	%rax, %rax
               	cmoveq	%rbp, %rcx
               	leaq	0x1(%rcx), %rbp
               	movq	(%rbx), %rbx
               	testq	%rbx, %rbx
               	jne	<addr>
               	movq	%rbp, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	retq

<main>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rdi
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdi)
               	movups	%xmm14, 0x10(%rdi)
               	movups	%xmm14, 0x20(%rdi)
               	movups	%xmm14, 0x30(%rdi)
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	%rsi, (%rdx)
               	leal	(%rax,%rax,8), %esi
               	movb	%sil, 0x9(%rdx)
               	incq	%rax
               	cmpl	$0x4, %eax
               	jge	<addr>
               	movq	%rax, %rdx
               	shlq	$0x4, %rdx
               	addq	%rdi, %rdx
               	cmpl	$0x3, %eax
               	jge	<addr>
               	leaq	0x1(%rax), %rsi
               	shlq	$0x4, %rsi
               	addq	%rdi, %rsi
               	jmp	<addr>
               	movq	%rcx, %rsi
               	jmp	<addr>
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	cmpl	$0x68, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
