
int128_unary.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	shlq	$0x24, %rcx
               	movq	%rax, %rdx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	%rcx, %rsi
               	negq	%rsi
               	movabsq	$-0x1000000000, %r11    # imm = 0xFFFFFFF000000000
               	cmpq	%r11, %rsi
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	testq	%rdx, %rdx
               	je	<addr>
               	movq	%rax, %rdx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	testq	%rdx, %rdx
               	jne	<addr>
               	movl	$0x7, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	je	<addr>
               	movabsq	$0x1000000000, %r11     # imm = 0x1000000000
               	movq	%rcx, %rdx
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	je	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	je	<addr>
               	movq	<rip>, %rdx # <addr>
               	testq	%rdx, %rdx
               	setne	%dil
               	movzbq	%dil, %rdi
               	movq	%rdx, %rsi
               	negq	%rsi
               	movq	%rdi, %rdx
               	negq	%rdx
               	movq	%rdx, %r8
               	sarq	$0x4, %r8
               	shrq	$0x4, %rsi
               	movq	%rdx, %rdi
               	shlq	$0x3c, %rdi
               	orq	%rdi, %rsi
               	movq	$-0x1, %rdi
               	cmpq	%rdi, %rsi
               	jne	<addr>
               	cmpl	%edi, %r8d
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	cmpq	%rdx, %rcx
               	jb	<addr>
               	movl	$0xa, %eax
               	retq
               	retq
               	movl	$0xd, %eax
               	retq
               	movl	$0xc, %eax
               	retq
               	movl	$0x6, %eax
               	retq
