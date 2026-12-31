
range_unproved_comparisons_stay.x64:	file format elf64-x86-64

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
               	movq	$0x100, <rip> # imm = 0x100
                                                # <addr>
               	movq	$0x100, <rip> # imm = 0x100
                                                # <addr>
               	xorl	%eax, %eax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	testb	$-0x1, %cl
               	jne	<addr>
               	testq	%rcx, %rcx
               	jne	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rcx # <addr>
               	cmpl	$0x2, %ecx
               	je	<addr>
               	cmpq	$0x2, %rcx
               	ja	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x5, %edx
               	movq	%rdx, 0x8(%rsp)
               	leaq	0x8(%rsp), %rcx
               	movq	%rcx, <rip> # <addr>
               	cmpq	$0x64, 0x8(%rsp)
               	jge	<addr>
               	movq	$0x100, (%rcx)          # imm = 0x100
               	cmpq	$0x64, 0x8(%rsp)
               	jge	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	addq	$-0x11, %rcx
               	cmpq	$-0x11, %rcx
               	jbe	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	shlq	$0x37, %rcx
               	testq	%rcx, %rcx
               	jl	<addr>
               	movq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq
               	addq	$0x18, %rsp
               	retq
