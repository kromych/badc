
struct_linked_list.x64:	file format elf64-x86-64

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
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movl	$0x0, (%rbx)
               	movq	$0x0, 0x8(%rbx)
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, %rbp
               	movl	$0x1, (%rbp)
               	movq	%rbx, 0x8(%rbp)
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movl	$0x2, (%rbx)
               	movq	%rbp, 0x8(%rbx)
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, %rbp
               	movl	$0x3, (%rbp)
               	movq	%rbx, 0x8(%rbp)
               	movl	$0x10, %edi
               	callq	<addr>
               	movl	$0x4, (%rax)
               	movq	%rbp, 0x8(%rax)
               	xorl	%ecx, %ecx
               	testq	%rax, %rax
               	je	<addr>
               	addl	(%rax), %ecx
               	movq	0x8(%rax), %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
