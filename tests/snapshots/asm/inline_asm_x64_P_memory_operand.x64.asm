
inline_asm_x64_P_memory_operand.x64:	file format elf64-x86-64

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
               	subq	$0x78, %rsp
               	movl	$0x5, (%rsp)
               	movl	$0x7, %eax
               	leaq	(%rsp), %rcx
               	xchgl	%eax, (%rcx)
               	cmpl	$0x5, %eax
               	jne	<addr>
               	movl	(%rsp), %eax
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x78, %rsp
               	retq
               	leaq	0x30(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rcx), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movups	0x30(%rcx), %xmm14
               	movups	%xmm14, 0x30(%rax)
               	leaq	0x30(%rsp), %rax
               	prefetchw	(%rax)
               	leaq	0x30(%rsp), %rax
               	clflush	(%rax)
               	movsbq	0x30(%rsp), %rax
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x78, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rcx), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movq	0x20(%rcx), %r10
               	movq	%r10, 0x20(%rax)
               	addq	$0x18, %rax
               	movq	%rax, %rcx
               	movq	(%rcx), %rax
               	cmpq	$0x21, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x78, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpq	$0x14, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x78, %rsp
               	retq
               	movl	$0x2a, %eax
               	addq	$0x78, %rsp
               	retq
