
narrow_param_entry_extend.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	movl	<rip>, %edx # <addr>
               	movsbq	%dl, %rsi
               	movswq	%dx, %rdi
               	xorl	%eax, %eax
               	movl	%eax, (%rsp)
               	movl	(%rsp), %ecx
               	addl	%eax, %ecx
               	movl	%ecx, (%rsp)
               	incl	%eax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	movl	(%rsp), %eax
               	imull	$0x186a0, %esi, %eax    # imm = 0x186A0
               	imull	$0xa, %edi, %ecx
               	addl	%ecx, %eax
               	addl	%edx, %eax
               	cmpl	$0x6bcd17, %eax         # imm = 0x6BCD17
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %ecx
               	addl	%eax, %ecx
               	movl	%ecx, 0x8(%rsp)
               	incl	%eax
               	nopl	(%rax)
               	cmpl	$0x3, %eax
               	jl	<addr>
               	movl	0x8(%rsp), %eax
               	movl	%edx, %eax
               	andl	$0xff, %eax
               	imull	$0x186a0, %eax, %eax    # imm = 0x186A0
               	andl	$0xffff, %edx           # imm = 0xFFFF
               	addl	%edx, %eax
               	cmpl	$0x696c65, %eax         # imm = 0x696C65
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
