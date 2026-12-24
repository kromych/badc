
compound_literal_alignment.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	movq	<rip>, %rax # <addr>
               	testb	$0xf, %al
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	testb	$0xf, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	testb	$0xf, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	testb	$0xf, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpq	$0x1, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x2, 0x8(%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x3, (%rax)
               	jne	<addr>
               	cmpq	$0x4, 0x8(%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x5, (%rax)
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x6, (%rax)
               	jne	<addr>
               	cmpq	$0x9, 0x18(%rax)
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x7, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x9, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0xb, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpq	$0xd, (%rax)
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	testb	$0xf, %al
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
