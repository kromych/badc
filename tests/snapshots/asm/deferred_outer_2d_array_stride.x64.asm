
deferred_outer_2d_array_stride.x64:	file format elf64-x86-64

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
               	cmpb	$0x41, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x42, (%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x43, (%rax)
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x44, (%rax)
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	cmpl	$0xc, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	cmpl	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	xorl	%eax, %eax
               	retq
