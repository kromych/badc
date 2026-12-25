
param_array_qualifier.x64:	file format elf64-x86-64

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
               	subq	$0x28, %rsp
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	movl	0x8(%rcx), %r10d
               	movl	%r10d, 0x8(%rax)
               	movq	%rax, 0x18(%rsp)
               	movq	0x18(%rsp), %rax
               	movl	(%rax), %eax
               	movq	0x18(%rsp), %rcx
               	movl	0x4(%rcx), %ecx
               	addl	%ecx, %eax
               	movq	0x18(%rsp), %rcx
               	movl	0x8(%rcx), %ecx
               	addl	%ecx, %eax
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
