
logical_op_normalize.x64:	file format elf64-x86-64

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

<or_ll>:
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	testq	%rdi, %rdi
               	cmoveq	%rcx, %rax
               	retq

<or_rr>:
               	testq	%rsi, %rsi
               	setne	%al
               	movzbq	%al, %rax
               	retq

<main>:
               	subq	$0x20, %rsp
               	pushq	%rbx
               	movslq	<rip>, %rbx # <addr>
               	movq	%rbx, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	movq	%rax, %rcx
               	cmpl	$0x1, %ecx
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	movq	%rcx, 0x18(%rsp)
               	movq	%rbx, %rsi
               	xorl	%edi, %edi
               	callq	<addr>
               	movq	0x18(%rsp), %rcx
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	leaq	<rip>, %rax
               	movslq	%ecx, %rcx
               	cmpl	$0x14, (%rax,%rcx,4)
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	testq	%rbx, %rbx
               	jne	<addr>
               	movl	$0x8, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x20, %rsp
               	retq
