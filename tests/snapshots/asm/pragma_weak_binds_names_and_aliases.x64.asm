
pragma_weak_binds_names_and_aliases.x64:	file format elf64-x86-64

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

<impl>:
               	movl	$0x3, %eax
               	retq

<main>:
               	subq	$0x18, %rsp
               	leaq	<rip>, %rax # <addr>
               	movl	(%rax), %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	%eax, %r11d
               	addl	(%rcx), %r11d
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	addl	%r10d, %eax
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0x5, (%rax)
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0x5, (%rax)
               	jne	<addr>
               	cmpq	%rcx, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2, %eax
               	jmp	<addr>
