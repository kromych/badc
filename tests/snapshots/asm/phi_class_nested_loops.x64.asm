
phi_class_nested_loops.x64:	file format elf64-x86-64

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

<test>:
               	xorl	%eax, %eax
               	movq	%rax, %r8
               	cmpl	%edi, %r8d
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rdx
               	cmpl	%edi, %edx
               	jge	<addr>
               	incl	%ecx
               	incl	%edx
               	cmpl	%edi, %edx
               	jl	<addr>
               	addl	%ecx, %eax
               	incl	%r8d
               	cmpl	%edi, %r8d
               	jl	<addr>
               	retq

<main>:
               	movl	$0x31, %eax
               	retq
