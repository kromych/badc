
const_array_copy_member_fold.x64:	file format elf64-x86-64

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
               	movb	$0x8, <rip> # <addr>
               	movzbq	<rip>, %rax # <addr>
               	movzbq	<rip>, %rcx # <addr>
               	movzbq	<rip>, %rdx # <addr>
               	cmpl	$0x4, %eax
               	jne	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x1, %edx
               	jne	<addr>
               	movl	$0x1, 0x8(%rsp)
               	leaq	<rip>, %rcx # <addr>
               	movslq	0x8(%rsp), %rax
               	shlq	$0x2, %rax
               	addq	%rcx, %rax
               	movzbq	(%rax), %rcx
               	movzbq	0x2(%rax), %rdx
               	cmpl	$0x3c, %ecx
               	jne	<addr>
               	cmpl	$0x1, %edx
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	movzbq	<rip>, %rax # <addr>
               	movzbq	<rip>, %rcx # <addr>
               	movzbq	<rip>, %rdx # <addr>
               	movzbq	<rip>, %rsi # <addr>
               	cmpl	$0x7, %eax
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x5, %ecx
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%edx, %edx
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x1, %esi
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	addq	$0x18, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	jmp	<addr>
