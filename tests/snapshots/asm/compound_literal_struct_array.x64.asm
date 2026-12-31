
compound_literal_struct_array.x64:	file format elf64-x86-64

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
               	cmpl	$0x5, (%rax)
               	jne	<addr>
               	cmpl	$0x6, 0x4(%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x1, (%rax)
               	jne	<addr>
               	cmpl	$0x2, 0x4(%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0x3, 0x8(%rax)
               	jne	<addr>
               	cmpl	$0x4, 0xc(%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$0x5, 0x10(%rax)
               	jne	<addr>
               	cmpl	$0x6, 0x14(%rax)
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x1, (%rax)
               	jne	<addr>
               	cmpl	$0x2, 0x4(%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpl	$0x3, 0x8(%rax)
               	jne	<addr>
               	cmpl	$0x4, 0xc(%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x7, (%rax)
               	jne	<addr>
               	cmpl	$0x8, 0x4(%rax)
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpl	$0x9, 0x8(%rax)
               	jne	<addr>
               	cmpl	$0xa, 0xc(%rax)
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x1, (%rax)
               	jne	<addr>
               	cmpl	$0x2, 0x4(%rax)
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	cmpl	$0x0, 0x8(%rax)
               	jne	<addr>
               	cmpl	$0x0, 0xc(%rax)
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	cmpl	$0x0, 0x10(%rax)
               	jne	<addr>
               	cmpl	$0x0, 0x14(%rax)
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x0, (%rax)
               	jne	<addr>
               	cmpl	$0x0, 0x4(%rax)
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	cmpl	$0x0, 0x8(%rax)
               	jne	<addr>
               	cmpl	$0x0, 0xc(%rax)
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	cmpl	$0x9, 0x10(%rax)
               	jne	<addr>
               	cmpl	$0xa, 0x14(%rax)
               	je	<addr>
               	movl	$0xe, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x1, (%rax)
               	jne	<addr>
               	cmpl	$0x2, 0x4(%rax)
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	cmpl	$0x3, 0x8(%rax)
               	jne	<addr>
               	cmpl	$0x4, 0xc(%rax)
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	cmpl	$0x5, 0x10(%rax)
               	jne	<addr>
               	cmpl	$0x6, 0x14(%rax)
               	je	<addr>
               	movl	$0x11, %eax
               	retq
               	cmpl	$0x7, 0x18(%rax)
               	jne	<addr>
               	cmpl	$0x8, 0x1c(%rax)
               	je	<addr>
               	movl	$0x12, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x1, (%rax)
               	jne	<addr>
               	cmpl	$0x2, 0x4(%rax)
               	jne	<addr>
               	cmpb	$0x78, 0x8(%rax)
               	je	<addr>
               	movl	$0x13, %eax
               	retq
               	cmpl	$0x3, 0xc(%rax)
               	jne	<addr>
               	cmpl	$0x4, 0x10(%rax)
               	jne	<addr>
               	cmpb	$0x79, 0x14(%rax)
               	je	<addr>
               	movl	$0x14, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x1, (%rax)
               	jne	<addr>
               	cmpl	$0x2, 0x4(%rax)
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	cmpl	$0x2a, 0x8(%rax)
               	jne	<addr>
               	cmpl	$0x0, 0x10(%rax)
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x1, (%rax)
               	jne	<addr>
               	cmpl	$0x4, 0xc(%rax)
               	je	<addr>
               	movl	$0x17, %eax
               	retq
               	cmpl	$0x5, 0x10(%rax)
               	jne	<addr>
               	cmpl	$0x8, 0x1c(%rax)
               	je	<addr>
               	movl	$0x18, %eax
               	retq
               	cmpl	$0x8, <rip> # <addr>
               	je	<addr>
               	movl	$0x19, %eax
               	retq
               	cmpl	$0x10, <rip> # <addr>
               	je	<addr>
               	movl	$0x1a, %eax
               	retq
               	cmpl	$0x18, <rip> # <addr>
               	je	<addr>
               	movl	$0x1b, %eax
               	retq
               	imull	$0xa, <rip>, %eax # <addr>
               	addl	<rip>, %eax # <addr>
               	imull	$0xa, <rip>, %ecx # <addr>
               	addl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	imull	$0xa, <rip>, %ecx # <addr>
               	addl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	cmpl	$0x66, %eax
               	je	<addr>
               	movl	$0x38, %eax
               	retq
               	xorl	%eax, %eax
               	retq
