
inline_asm_memory_operand.x64:	file format elf64-x86-64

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
               	movl	$0xa, 0x8(%rsp)
               	leaq	0x8(%rsp), %rcx
               	movl	$0x14, %edx
               	movl	$0xa, %eax
               	lock
               	cmpxchgl	%edx, (%rcx)
               	cmpl	$0xa, %eax
               	jne	<addr>
               	movl	0x8(%rsp), %eax
               	cmpl	$0x14, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	leaq	0x8(%rsp), %rcx
               	movl	$0x1e, %edx
               	movl	$0x63, %eax
               	lock
               	cmpxchgl	%edx, (%rcx)
               	cmpl	$0x14, %eax
               	jne	<addr>
               	movl	0x8(%rsp), %eax
               	cmpl	$0x14, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x5, 0x10(%rsp)
               	movl	$0x3, %eax
               	leaq	0x10(%rsp), %rcx
               	lock
               	xaddl	%eax, (%rcx)
               	cmpl	$0x5, %eax
               	jne	<addr>
               	movl	0x10(%rsp), %eax
               	cmpl	$0x8, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	movq	$0x64, 0x18(%rsp)
               	leaq	0x18(%rsp), %rcx
               	movl	$0xc8, %edx
               	movl	$0x64, %eax
               	lock
               	cmpxchgq	%rdx, (%rcx)
               	cmpq	$0x64, %rax
               	jne	<addr>
               	movq	0x18(%rsp), %rax
               	cmpq	$0xc8, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
