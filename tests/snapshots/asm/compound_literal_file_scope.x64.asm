
compound_literal_file_scope.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x1, (%rax)
               	jne	<addr>
               	cmpl	$0x4, 0x4(%rax)
               	jne	<addr>
               	cmpl	$0x4, 0x8(%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x2, (%rax)
               	jne	<addr>
               	cmpl	$0x8, 0x4(%rax)
               	jne	<addr>
               	cmpl	$0x8, 0x8(%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x0, (%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	0x8(%rax), %rcx
               	cmpb	$0x72, (%rcx)
               	jne	<addr>
               	movq	0x8(%rax), %rcx
               	cmpb	$0x6f, 0x1(%rcx)
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpq	$0x0, 0x10(%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x0, (%rax)
               	jne	<addr>
               	cmpl	$0x0, 0x4(%rax)
               	jne	<addr>
               	cmpl	$0x0, 0x8(%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	xorl	%eax, %eax
               	retq
