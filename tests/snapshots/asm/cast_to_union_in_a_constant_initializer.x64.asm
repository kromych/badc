
cast_to_union_in_a_constant_initializer.x64:	file format elf64-x86-64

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
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpb	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x8, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x8, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x67, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x9, 0x8(%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	xorl	%eax, %eax
               	movl	$0x4, %ecx
               	cmpl	$0xb, <rip> # <addr>
               	cmovneq	%rcx, %rax
               	retq
               	movl	$0x2, %eax
               	retq
