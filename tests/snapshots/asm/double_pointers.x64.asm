
double_pointers.x64:	file format elf64-x86-64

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
               	pushq	%rbx
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rax, %rbx
               	movl	$0x4, %edi
               	callq	<addr>
               	movq	%rax, (%rbx)
               	movl	$0x7b, (%rax)
               	movq	(%rbx), %rax
               	cmpl	$0x7b, (%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	retq
               	cmpl	$0x7b, (%rax)
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
