
const_through_a_pointer_typedef.x64:	file format elf64-x86-64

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

<fb>:
               	movl	$0x2, %eax
               	retq

<h1>:
               	leal	0x2(%rdi), %eax
               	retq

<main>:
               	pushq	%rbx
               	callq	*<rip> # <addr>
               	movq	%rax, %rbx
               	callq	*<rip> # <addr>
               	addq	%rax, %rbx
               	callq	*<rip> # <addr>
               	addq	%rbx, %rax
               	cmpq	$0x6, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x61, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x62, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x5, (%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	retq
               	movl	$0x1, %edi
               	callq	*<rip> # <addr>
               	cmpl	$0x3, %eax
               	jne	<addr>
               	movl	$0x2, %edi
               	callq	*<rip> # <addr>
               	cmpl	$0x4, %eax
               	jne	<addr>
               	cmpb	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rax
               	movq	%rax, <rip> # <addr>
               	cmpb	$0x7a, <rip>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x79, (%rax)
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
               	movl	$0x4, %eax
               	jmp	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	retq
