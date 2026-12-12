
stores_overwritten_before_a_read.x64:	file format elf64-x86-64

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

<observe>:
               	movl	(%rdi), %eax
               	movl	%eax, <rip> # <addr>
               	retq

<alias_read>:
               	movl	$0x1, (%rdi)
               	movl	(%rsi), %eax
               	movl	$0x2, (%rdi)
               	retq

<through_call>:
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movl	$0x3, (%rbx)
               	movq	%rbx, %rdi
               	callq	<addr>
               	movl	$0x4, (%rbx)
               	popq	%rbx
               	retq

<via_volatile>:
               	movl	$0x5, (%rdi)
               	movl	(%rdi), %eax
               	movl	$0x6, (%rdi)
               	retq

<partial>:
               	movl	$0xffffffff, %eax       # imm = 0xFFFFFFFF
               	movq	%rax, (%rdi)
               	retq

<overwrite>:
               	leal	0x2(%rsi), %eax
               	movl	%eax, (%rdi)
               	retq

<fields>:
               	movq	%rsi, %rax
               	andq	0x8(%rdi), %rax
               	orq	$0x100, %rax            # imm = 0x100
               	xorq	$0x5, %rax
               	movq	%rax, 0x8(%rdi)
               	movl	$0x3, (%rdi)
               	retq

<main>:
               	subq	$0x28, %rsp
               	movl	$0x0, (%rsp)
               	leaq	(%rsp), %rdi
               	leaq	(%rsp), %rsi
               	callq	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x2, (%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, (%rsp)
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	cmpl	$0x5, %eax
               	jne	<addr>
               	cmpl	$0x6, (%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x8(%rsp), %rdi
               	callq	<addr>
               	cmpl	$-0x1, 0x8(%rsp)
               	jne	<addr>
               	cmpl	$0x0, 0xc(%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	movl	$0x28, %esi
               	callq	<addr>
               	cmpl	$0x2a, (%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movl	$0xff00, %esi           # imm = 0xFF00
               	callq	<addr>
               	cmpq	$0xf105, 0x18(%rsp)     # imm = 0xF105
               	jne	<addr>
               	cmpl	$0x3, 0x10(%rsp)
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
