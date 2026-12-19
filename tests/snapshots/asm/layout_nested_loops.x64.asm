
layout_nested_loops.x64:	file format elf64-x86-64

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
               	xorl	%edi, %edi
               	movq	%rdi, %rax
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	incl	%ecx
               	cmpl	%edi, %ecx
               	jge	<addr>
               	leal	(%rdi,%rcx), %edx
               	movslq	%edx, %rsi
               	imulq	$0x55555556, %rsi, %rdx # imm = 0x55555556
               	sarq	$0x20, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	leal	(%rdx,%rdx,2), %edx
               	subl	%edx, %esi
               	testl	%esi, %esi
               	je	<addr>
               	cmpl	$0x4, %ecx
               	je	<addr>
               	addl	%ecx, %eax
               	jmp	<addr>
               	addl	%edi, %eax
               	incl	%edi
               	cmpl	$0x6, %edi
               	jl	<addr>
               	retq
