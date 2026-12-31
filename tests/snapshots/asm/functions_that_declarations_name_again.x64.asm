
functions_that_declarations_name_again.x64:	file format elf64-x86-64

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

<two_names_twice>:
               	shll	%edi
               	leal	0x1(%rdi), %eax
               	retq

<two_names_low>:
               	movl	$0x1, %eax
               	movl	$0x2, %ecx
               	cmpl	$0x10, %edi
               	cmovaeq	%rcx, %rax
               	retq

<two_names_first>:
               	movl	(%rdi), %eax
               	incl	%eax
               	retq

<two_names_lone>:
               	leal	0x5(%rdi), %eax
               	retq

<two_names_once>:
               	leal	-0x5(%rdi), %eax
               	retq

<two_names_held>:
               	leal	(%rdi,%rdi,2), %eax
               	retq

<two_names_taken>:
               	leal	(%rdi,%rdi,4), %eax
               	retq

<through>:
               	pushq	%rax
               	movq	%rdi, %rax
               	movq	%rsi, %rdi
               	popq	%r11
               	jmpq	*%rax

<two_names_inner>:
               	imull	$0x7, %edi, %eax
               	retq

<two_names_code>:
               	leal	(%rdi,%rdi,8), %eax
               	retq

<two_names_soft>:
               	imull	$0xb, %edi, %eax
               	retq

<main>:
               	subq	$0x28, %rsp
               	movl	$0x4, 0x10(%rsp)
               	movl	$0x6, 0x8(%rsp)
               	movl	0x10(%rsp), %edi
               	callq	<addr>
               	cmpl	$0x9, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	andl	$0x7, %edi
               	callq	<addr>
               	incl	%eax
               	cmpl	$0x2, %eax
               	jne	<addr>
               	movl	0x10(%rsp), %eax
               	imull	$0xa, %eax, %edi
               	callq	<addr>
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x8(%rsp), %rdi
               	callq	<addr>
               	cmpl	$0x7, %eax
               	jne	<addr>
               	movl	0x10(%rsp), %eax
               	movl	%eax, 0x18(%rsp)
               	leaq	0x18(%rsp), %rdi
               	callq	<addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	callq	<addr>
               	cmpl	$0x9, %eax
               	jne	<addr>
               	movl	0x10(%rsp), %eax
               	subl	$0x5, %eax
               	cmpl	$-0x1, %eax
               	jne	<addr>
               	movl	$0x9, %edi
               	callq	<addr>
               	cmpl	$0x4, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	movl	0x10(%rsp), %ecx
               	subl	$0x4, %ecx
               	movslq	%ecx, %rcx
               	movq	(%rax,%rcx,8), %rax
               	movl	0x10(%rsp), %edi
               	callq	*%rax
               	cmpl	$0xc, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %esi
               	leaq	-<rip>, %rdi # <addr>
               	callq	<addr>
               	cmpl	$0x14, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	0x10(%rsp), %edi
               	callq	<addr>
               	cmpl	$0x1c, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	-<rip>, %rax # <addr>
               	movl	0x10(%rsp), %edi
               	callq	*%rax
               	cmpl	$0x24, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	-<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	0x10(%rsp), %edi
               	callq	<addr>
               	cmpl	$0x2c, %eax
               	jne	<addr>
               	movl	0x10(%rsp), %eax
               	leal	0x1(%rax), %edi
               	callq	<addr>
               	cmpl	$0x37, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
