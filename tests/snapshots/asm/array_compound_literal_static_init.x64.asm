
array_compound_literal_static_init.x64:	file format elf64-x86-64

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
               	cmpl	$0x1, 0x8(%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	(%rax), %rax
               	cmpb	$0x61, (%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x2aa, 0x8(%rax)       # imm = 0x2AA
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	(%rax), %rcx
               	cmpb	$0x69, (%rcx)
               	jne	<addr>
               	movq	(%rax), %rcx
               	cmpb	$0x66, 0x1(%rcx)
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpl	$0x28b, 0x18(%rax)      # imm = 0x28B
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	movq	0x10(%rax), %rax
               	cmpb	$0x6e, 0x1(%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$-0x1, 0x28(%rax)
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpq	$0x0, 0x20(%rax)
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x7, 0x8(%rax)
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x0, 0x18(%rax)
               	jne	<addr>
               	cmpq	$0x0, 0x10(%rax)
               	je	<addr>
               	movl	$0xa, %eax
               	retq
               	cmpl	$0x0, 0x28(%rax)
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	xorl	%eax, %eax
               	retq
