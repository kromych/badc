
int128_shift.x64:	file format elf64-x86-64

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
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %r10 # <addr>
               	xorl	%ecx, %ecx
               	movq	<rip>, %r9 # <addr>
               	orq	%rcx, %r9
               	movabsq	$-0x8000000000000000, %rbx # imm = 0x8000000000000000
               	movl	$0x1, %r14d
               	leaq	<rip>, %rax # <addr>
               	movq	%rcx, %rdx
               	shlq	$0x2, %rdx
               	addq	%rdx, %rax
               	movl	(%rax), %edx
               	movq	%rdx, %rsi
               	andq	$0x7f, %rsi
               	movq	%rdx, %rax
               	andq	$0x3f, %rax
               	movl	$0x3f, %edi
               	subq	%rax, %rdi
               	shrq	$0x6, %rsi
               	negq	%rsi
               	movq	%rsi, %r11
               	notq	%r11
               	shlxq	%rax, %r9, %r8
               	shrxq	%rdi, %r9, %rbp
               	shrq	%rbp
               	shlxq	%rax, %r10, %rdi
               	orq	%rbp, %rdi
               	movq	%r8, %rax
               	andq	%r11, %rax
               	andq	%r11, %rdi
               	andq	%rsi, %r8
               	orq	%r8, %rdi
               	leaq	<rip>, %r8 # <addr>
               	movq	(%r8,%rcx,8), %r8
               	leaq	<rip>, %r11 # <addr>
               	movq	(%r11,%rcx,8), %r11
               	leal	0x14(%rcx), %ebp
               	cmpq	%r8, %rax
               	jne	<addr>
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movq	%rdx, %rax
               	andq	$0x3f, %rax
               	movl	$0x3f, %r8d
               	subq	%rax, %r8
               	movq	%rsi, %rdi
               	notq	%rdi
               	shrxq	%rax, %r10, %r11
               	shlxq	%r8, %r10, %rbp
               	shlq	%rbp
               	shrxq	%rax, %r9, %r8
               	orq	%rbp, %r8
               	andq	%rdi, %r8
               	movq	%r11, %rax
               	andq	%rsi, %rax
               	orq	%rax, %r8
               	andq	%rdi, %r11
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rcx,8), %rax
               	leaq	<rip>, %rbp # <addr>
               	movq	(%rbp,%rcx,8), %rbp
               	leal	0x1e(%rcx), %r15d
               	cmpq	%rax, %r8
               	jne	<addr>
               	cmpq	%rbp, %r11
               	jne	<addr>
               	andq	$0x3f, %rdx
               	movl	$0x3f, %eax
               	subq	%rdx, %rax
               	sarxq	%rdx, %rbx, %r8
               	shlxq	%rax, %rbx, %rax
               	shlq	%rax
               	shrxq	%rdx, %r14, %rdx
               	orq	%rax, %rdx
               	andq	%rdi, %rdx
               	movq	%r8, %rax
               	andq	%rsi, %rax
               	orq	%rax, %rdx
               	andq	%rdi, %r8
               	orq	%rsi, %r8
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rcx,8), %rsi
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rcx,8), %rdi
               	leal	0x28(%rcx), %eax
               	cmpq	%rsi, %rdx
               	jne	<addr>
               	cmpq	%rdi, %r8
               	jne	<addr>
               	incq	%rcx
               	nopw	(%rax,%rax)
               	cmpl	$0x6, %ecx
               	jl	<addr>
               	movabsq	$0x11223344556677, %r8  # imm = 0x11223344556677
               	movq	%r9, %rax
               	cmpq	%r8, %r9
               	jne	<addr>
               	movabsq	$-0x7766554433221101, %r8 # imm = 0x8899AABBCCDDEEFF
               	movq	%r10, %rax
               	cmpq	%r8, %r10
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	movq	%r10, %rax
               	shlq	%rax
               	movabsq	$0x1133557799bbddfe, %r8 # imm = 0x1133557799BBDDFE
               	cmpq	%r8, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	movq	%r9, %rax
               	shlq	$0x3f, %rax
               	movq	%r10, %rcx
               	shlq	$0x3f, %rcx
               	movabsq	$0x89119a22ab33b, %r8   # imm = 0x89119A22AB33B
               	orq	%r8, %rcx
               	movabsq	$-0x8000000000000000, %r8 # imm = 0x8000000000000000
               	cmpq	%r8, %rax
               	jne	<addr>
               	movabsq	$-0x7ff76ee65dd54cc5, %r8 # imm = 0x80089119A22AB33B
               	movq	%rcx, %rax
               	cmpq	%r8, %rcx
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	movq	%r10, %rax
               	shrq	%rax
               	movabsq	$0x444cd55de66ef77f, %r8 # imm = 0x444CD55DE66EF77F
               	cmpq	%r8, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	shrq	$0x3f, %r10
               	cmpl	$0x1, %r10d
               	jne	<addr>
               	xorl	%eax, %eax
               	movl	<rip>, %ecx # <addr>
               	movq	%rcx, %rdx
               	andq	$0x7f, %rdx
               	andq	$0x3f, %rcx
               	movl	$0x3f, %edi
               	subq	%rcx, %rdi
               	shrq	$0x6, %rdx
               	negq	%rdx
               	movq	%rdx, %r8
               	notq	%r8
               	shrxq	%rcx, %r9, %rsi
               	shlxq	%rdi, %r9, %rdi
               	shlq	%rdi
               	shrxq	%rcx, %rax, %rcx
               	orq	%rdi, %rcx
               	andq	%r8, %rcx
               	andq	%rsi, %rdx
               	orq	%rdx, %rcx
               	andq	%r8, %rsi
               	movq	<rip>, %rdx # <addr>
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	movl	$0x9, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	movq	%r15, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
               	movq	%rbp, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	retq
