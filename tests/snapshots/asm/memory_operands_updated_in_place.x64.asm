
memory_operands_updated_in_place.x64:	file format elf64-x86-64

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

<hold>:
               	addl	$0x1, (%rdi)
               	retq

<drop_ref>:
               	movl	(%rdi), %eax
               	decl	%eax
               	movl	%eax, (%rdi)
               	testl	%eax, %eax
               	setle	%al
               	movzbq	%al, %rax
               	retq

<bump>:
               	addb	$0x2c, (%rdi)
               	retq

<retag>:
               	movswq	%si, %rsi
               	subw	%si, 0x4(%rdi)
               	retq

<update>:
               	movq	%rsi, %rax
               	andq	0x8(%rdi), %rax
               	orq	$0x100, %rax            # imm = 0x100
               	xorq	%rdx, %rax
               	movq	%rax, 0x8(%rdi)
               	movzbq	0x6(%rdi), %rax
               	xorl	$0x81, %eax
               	orl	$0x2, %eax
               	movb	%al, 0x6(%rdi)
               	retq

<add_from>:
               	leal	0x2(%rsi), %eax
               	movslq	%eax, %rax
               	movzwq	(%rdi,%rax,2), %rcx
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	addl	%edx, %ecx
               	movw	%cx, (%rdi,%rax,2)
               	retq

<main>:
               	subq	$0x28, %rsp
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	callq	<addr>
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	cmpl	$0x3, 0x10(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0x0, 0x10(%rsp)
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	movb	$-0x6, (%rsp)
               	leaq	(%rsp), %rdi
               	callq	<addr>
               	cmpb	$0x26, (%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	movl	$0xc, %esi
               	callq	<addr>
               	cmpw	$-0x2, 0x14(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x10(%rsp), %rdi
               	movl	$0xff00ff, %esi         # imm = 0xFF00FF
               	movl	$0x5, %edx
               	callq	<addr>
               	cmpq	$0xff01fa, 0x18(%rsp)   # imm = 0xFF01FA
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	cmpb	$-0x72, 0x16(%rsp)
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	xorl	%esi, %esi
               	movl	$0x2, %edx
               	callq	<addr>
               	cmpw	$0x1, 0xc(%rsp)
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
