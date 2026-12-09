
local_field_displacement.x64:	file format elf64-x86-64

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

<write_all>:
               	movq	$0xb, (%rdi)
               	movq	$0xc, 0x8(%rdi)
               	movq	$0xd, 0x10(%rdi)
               	movq	$0xe, 0x18(%rdi)
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1000, %rsp           # imm = 0x1000
               	movq	$0x0, (%rsp)
               	subq	$0x20, %rsp
               	movb	$0x1, -0x1000(%rbp)
               	movq	$0x1, -0x1020(%rbp)
               	movq	$0x2, -0x1018(%rbp)
               	movq	$0x3, -0x1010(%rbp)
               	movq	$0x4, -0x1008(%rbp)
               	leaq	-0x1020(%rbp), %rdi
               	movl	$0xa, %esi
               	callq	<addr>
               	movq	-0x1020(%rbp), %rax
               	movq	-0x1018(%rbp), %rcx
               	addl	%ecx, %eax
               	movq	-0x1010(%rbp), %rcx
               	addl	%ecx, %eax
               	movq	-0x1008(%rbp), %rcx
               	addl	%eax, %ecx
               	movsbq	-0x1000(%rbp), %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	leave
               	retq
               	leal	-0x32(%rcx), %eax
               	leave
               	retq
