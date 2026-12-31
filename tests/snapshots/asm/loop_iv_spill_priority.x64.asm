
loop_iv_spill_priority.x64:	file format elf64-x86-64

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

<hot>:
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ecx, %ecx
               	movl	%cs:(%rdi), %eax
               	leal	0x1(%rax), %r9d
               	movl	0x4(%rdi), %eax
               	leal	0x2(%rax), %r10d
               	movl	0x8(%rdi), %eax
               	leal	0x3(%rax), %r11d
               	movl	0xc(%rdi), %eax
               	leal	0x4(%rax), %ebx
               	movl	0x10(%rdi), %eax
               	leal	0x5(%rax), %ebp
               	movl	0x14(%rdi), %eax
               	leal	0x6(%rax), %r14d
               	movl	0x18(%rdi), %eax
               	leal	0x7(%rax), %r15d
               	movl	0x1c(%rdi), %eax
               	leal	0x8(%rax), %r13d
               	movq	%rcx, %rax
               	movq	%rcx, %rdx
               	andq	$0x7, %rdx
               	movl	(%rdi,%rdx,4), %esi
               	leal	0x1(%rcx), %edx
               	imull	%edx, %esi
               	addl	%esi, %eax
               	movl	%eax, %esi
               	shll	%esi
               	xorl	%esi, %eax
               	leal	(%rax,%rcx), %r8d
               	movq	%rdx, %rax
               	andq	$0x7, %rax
               	movl	(%rdi,%rax,4), %esi
               	leal	0x2(%rcx), %eax
               	imull	%eax, %esi
               	addl	%r8d, %esi
               	movl	%esi, %r8d
               	shll	%r8d
               	xorl	%r8d, %esi
               	leal	(%rsi,%rdx), %r8d
               	movq	%rax, %rdx
               	andq	$0x7, %rdx
               	movl	(%rdi,%rdx,4), %esi
               	leal	0x3(%rcx), %edx
               	imull	%edx, %esi
               	addl	%r8d, %esi
               	movl	%esi, %r8d
               	shll	%r8d
               	xorl	%r8d, %esi
               	addl	%eax, %esi
               	movq	%rdx, %rax
               	andq	$0x7, %rax
               	movl	(%rdi,%rax,4), %eax
               	addl	$0x4, %ecx
               	imull	%ecx, %eax
               	addl	%esi, %eax
               	movl	%eax, %esi
               	shll	%esi
               	xorl	%esi, %eax
               	addl	%edx, %eax
               	cmpl	$0x3e8, %ecx            # imm = 0x3E8
               	jb	<addr>
               	xorl	%r9d, %eax
               	xorl	%r10d, %eax
               	xorl	%r11d, %eax
               	xorl	%ebx, %eax
               	xorl	%ebp, %eax
               	xorl	%r14d, %eax
               	xorl	%r15d, %eax
               	xorl	%r13d, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	retq

<main>:
               	subq	$0x28, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	movl	$0x3e8, %esi            # imm = 0x3E8
               	callq	<addr>
               	andl	$0xff, %eax
               	addq	$0x28, %rsp
               	retq
