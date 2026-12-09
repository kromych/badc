
designator_completes_a_union.x64:	file format elf64-x86-64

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
               	leaq	(%rsp), %rcx
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movsd	<rip>, %xmm0 # <addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	cmpq	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x18, %rsp
               	retq
               	movsd	(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rcx)
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	movsd	<rip>, %xmm0
               	ucomisd	<rip>, %xmm0
               	movq	%rcx, %r10
               	cmovpq	%rax, %r10
               	cmoveq	%r10, %rax
               	imull	$0x14, %eax, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0xb, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	cmpq	$0x6, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x8, <rip> # <addr>
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xa, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
