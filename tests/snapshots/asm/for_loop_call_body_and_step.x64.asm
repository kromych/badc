
for_loop_call_body_and_step.x64:	file format elf64-x86-64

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

<driver>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	incl	%ecx
               	incl	%eax
               	cmpl	$0x7, %eax
               	jl	<addr>
               	imull	$0x6, %ecx, %eax
               	retq

<main>:
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	incl	%ecx
               	incl	%eax
               	cmpl	$0x7, %eax
               	jl	<addr>
               	imull	$0x6, %ecx, %eax
               	retq
