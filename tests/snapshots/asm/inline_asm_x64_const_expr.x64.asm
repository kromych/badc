
inline_asm_x64_const_expr.x64:	file format elf64-x86-64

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
               	leaq	(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	xorl	%eax, %eax
               	leaq	(%rsp), %rcx
               	leaq	(%rsp), %rdx
               	addq	(%rcx), %rax
               	adcq	0x8(%rcx), %rax
               	adcq	0x10(%rcx), %rax
               	adcq	0x18(%rcx), %rax
               	adcq	$0x0, %rax
               	cmpq	$0xa, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	movq	$0x64, 0x18(%rsp)
               	xorl	%eax, %eax
               	leaq	(%rsp), %rcx
               	leaq	(%rsp), %rdx
               	addq	(%rcx), %rax
               	adcq	0x8(%rcx), %rax
               	adcq	0x10(%rcx), %rax
               	adcq	0x18(%rcx), %rax
               	adcq	$0x0, %rax
               	cmpq	$0x6a, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x19, %rax
               	cmpq	$0x19, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
