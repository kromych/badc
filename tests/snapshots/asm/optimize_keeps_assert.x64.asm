
optimize_keeps_assert.x64:	file format elf64-x86-64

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

<__c5_assert_fail>:
               	pushq	%rax
               	movq	%rdx, %r8
               	movq	<rip>, %rax # <addr>
               	movq	(%rax), %rax
               	movq	%rdi, %rdx
               	movq	%rsi, %rcx
               	movq	%rax, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x7, %r9d
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	ud2

<main>:
               	pushq	%rax
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x7, %ecx
               	callq	<addr>
               	ud2
