
x86_cache_and_state_intrinsics.x64:	file format elf64-x86-64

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
               	xorl	%ecx, %ecx
               	movl	$0x5, 0x8(%rsp)
               	leaq	0x8(%rsp), %r10
               	clflushopt	(%r10)
               	leaq	0x8(%rsp), %r10
               	prefetchw	(%r10)
               	movl	0x8(%rsp), %eax
               	movl	$0x1, %edx
               	cmpl	$0x5, %eax
               	cmovneq	%rdx, %rcx
               	fxsave	<rip> # <addr>
               	movzbq	<rip>, %rax # <addr>
               	shll	$0x8, %eax
               	movzbq	<rip>, %rdx # <addr>
               	orl	%edx, %eax
               	cmpl	$0x37f, %eax            # imm = 0x37F
               	jne	<addr>
               	movzbq	<rip>, %rax # <addr>
               	shll	$0x8, %eax
               	movzbq	<rip>, %rdx # <addr>
               	orl	%edx, %eax
               	shll	$0x8, %eax
               	movzbq	<rip>, %rdx # <addr>
               	orl	%edx, %eax
               	shll	$0x8, %eax
               	movzbq	<rip>, %rdx # <addr>
               	orl	%edx, %eax
               	andl	$0xffc0, %eax           # imm = 0xFFC0
               	cmpl	$0x1f80, %eax           # imm = 0x1F80
               	jne	<addr>
               	movzbq	<rip>, %rax # <addr>
               	shll	$0x8, %eax
               	movzbq	<rip>, %rdx # <addr>
               	orl	%edx, %eax
               	shll	$0x8, %eax
               	movzbq	<rip>, %rdx # <addr>
               	orl	%edx, %eax
               	shll	$0x8, %eax
               	movzbq	<rip>, %rdx # <addr>
               	orl	%edx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	orq	$0x2, %rcx
               	fxrstor	<rip> # <addr>
               	leaq	(%rsp), %rax
               	stmxcsr	(%rax)
               	movl	(%rsp), %eax
               	andl	$0xffc0, %eax           # imm = 0xFFC0
               	movq	%rcx, %rdx
               	orq	$0x4, %rdx
               	cmpl	$0x1f80, %eax           # imm = 0x1F80
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	addq	$0x18, %rsp
               	retq
