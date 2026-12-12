
inline_asm_section_label.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rax # <addr>
               	cmpb	$0x74, (%rax)
               	jne	<addr>
               	cmpb	$0x61, 0x1(%rax)
               	jne	<addr>
               	cmpb	$0x67, 0x2(%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpb	$0x0, 0x3(%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	cmpq	$0x10, %rdx
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$0x63, (%rcx)
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	0x8(%rax), %rax
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpl	$0x7, (%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movl	$0x2a, %eax
               	retq
