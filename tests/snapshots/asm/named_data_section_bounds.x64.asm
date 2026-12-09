
named_data_section_bounds.x64:	file format elf64-x86-64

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
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rax # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, %rdx
               	movq	%rcx, %rsi
               	cmpq	%rdi, %rax
               	jae	<addr>
               	movl	0x8(%rax), %r8d
               	movq	(%rax), %r9
               	movl	$0x3e8, %r10d           # imm = 0x3E8
               	cmpb	$0x0, 0x1(%r9)
               	cmoveq	%rcx, %r10
               	addl	%r10d, %r8d
               	addl	%r8d, %esi
               	addq	$0x10, %rax
               	incl	%edx
               	nopl	(%rax)
               	cmpq	%rdi, %rax
               	jb	<addr>
               	cmpl	$0x3, %edx
               	jne	<addr>
               	cmpl	$0x141, %esi            # imm = 0x141
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	movq	%rdx, %rsi
               	sarq	$0x3f, %rsi
               	shrq	$0x3e, %rsi
               	addq	%rsi, %rdx
               	sarq	$0x2, %rdx
               	cmpq	$0x2, %rdx
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	cmpq	%rax, %rdx
               	jb	<addr>
               	cmpq	%rcx, %rdx
               	jae	<addr>
               	cmpq	%rax, %rsi
               	jb	<addr>
               	cmpq	%rcx, %rsi
               	jae	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	movl	<rip>, %ecx # <addr>
               	addl	%ecx, %eax
               	xorl	%ecx, %ecx
               	movl	$0x4, %edx
               	cmpl	$0x3, %eax
               	movq	%rdx, %rax
               	cmoveq	%rcx, %rax
               	retq
