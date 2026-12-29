
struct_array_init_from_lvalue.x64:	file format elf64-x86-64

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
               	subq	$0x38, %rsp
               	xorl	%esi, %esi
               	movl	$0x8, %eax
               	leaq	(%rsp), %rcx
               	movq	%rax, (%rsp)
               	movq	$0x3, 0x8(%rsp)
               	leaq	0x10(%rsp), %rdx
               	movq	$0x2, 0x10(%rsp)
               	movq	$0x1, 0x18(%rsp)
               	addq	$0x10, %rdx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rdx)
               	movq	0x10(%rsp), %rcx
               	orq	(%rsp), %rcx
               	cmpq	$0xa, %rcx
               	je	<addr>
               	addq	$0x38, %rsp
               	retq
               	movq	%rsi, %rax
               	addq	$0x38, %rsp
               	retq
