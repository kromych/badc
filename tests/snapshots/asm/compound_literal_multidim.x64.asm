
compound_literal_multidim.x64:	file format elf64-x86-64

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
               	movsbq	(%rax), %rcx
               	movsbq	0x1(%rax), %rdx
               	addl	%edx, %ecx
               	movsbq	0x2(%rax), %rdx
               	addl	%edx, %ecx
               	movsbq	0x3(%rax), %rdx
               	addl	%edx, %ecx
               	movsbq	0x4(%rax), %rdx
               	addl	%edx, %ecx
               	movsbq	0x5(%rax), %rax
               	addl	%ecx, %eax
               	cmpl	$0x15, %eax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x6, 0x5(%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0xa, (%rax)
               	jne	<addr>
               	cmpl	$0xd, 0xc(%rax)
               	jne	<addr>
               	cmpl	$0xe, 0x10(%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x15, 0x4(%rax)
               	jne	<addr>
               	cmpl	$0x16, 0x8(%rax)
               	je	<addr>
               	movl	$0xf, %eax
               	retq
               	cmpl	$0x18, <rip> # <addr>
               	je	<addr>
               	movl	$0x10, %eax
               	retq
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x14, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x5, 0x10(%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x9, 0x8(%rax)
               	je	<addr>
               	movl	$0x15, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x6, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x4, (%rax)
               	jne	<addr>
               	cmpl	$0x6, 0x8(%rax)
               	je	<addr>
               	movl	$0x16, %eax
               	retq
               	xorl	%eax, %eax
               	retq
