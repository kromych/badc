
local_address_through_phi.x64:	file format elf64-x86-64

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

<fill>:
               	leaq	<rip>, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rdi)
               	movl	0x8(%rax), %r10d
               	movl	%r10d, 0x8(%rdi)
               	movzbq	0xc(%rax), %r10
               	movb	%r10b, 0xc(%rdi)
               	movl	$0xd, %eax
               	retq

<keep>:
               	movq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	retq

<dir_length>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rdi
               	movl	$0x3f, %esi
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	movb	$0x0, 0xd(%rsp)
               	testq	%rdi, %rdi
               	je	<addr>
               	callq	<addr>
               	movq	%rax, %rdi
               	callq	<addr>
               	addq	$0x48, %rsp
               	retq
               	movq	$-0x1, %rax
               	jmp	<addr>

<main>:
               	pushq	%rax
               	leaq	<rip>, %rdi
               	callq	<addr>
               	cmpl	$0xd, %eax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	xorl	%eax, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %eax
               	jmp	<addr>
