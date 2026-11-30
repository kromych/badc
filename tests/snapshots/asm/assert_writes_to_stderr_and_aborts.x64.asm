
assert_writes_to_stderr_and_aborts.x64:	file format elf64-x86-64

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
               	movl	$0xe, %r9d
               	movb	$0x0, %al
               	callq	<addr>
               	callq	<addr>
               	ud2

<on_abort>:
               	pushq	%rax
               	xorl	%eax, %eax
               	movl	$0x3, %ecx
               	cmpl	$0x6, %edi
               	movq	%rcx, %rdi
               	cmoveq	%rax, %rdi
               	callq	<addr>
               	ud2

<main>:
               	pushq	%rax
               	movl	$0x6, %edi
               	leaq	-<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$-0x1, %rax
               	jne	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0xe, %ecx
               	callq	<addr>
               	ud2
