
unroll_const_trip_index_literal.x64:	file format elf64-x86-64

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

<bank_init>:
               	movq	%rsi, 0x20(%rdi)
               	movq	$0x1, (%rdi)
               	movq	$0x0, 0x28(%rdi)
               	movabsq	$0x100000001, %rax      # imm = 0x100000001
               	movq	%rsi, 0x50(%rdi)
               	movq	%rax, 0x30(%rdi)
               	movq	$0x0, 0x58(%rdi)
               	movabsq	$0x200000001, %rax      # imm = 0x200000001
               	movq	%rsi, 0x80(%rdi)
               	movq	%rax, 0x60(%rdi)
               	movq	$0x0, 0x88(%rdi)
               	movabsq	$0x300000001, %rax      # imm = 0x300000001
               	movq	%rsi, 0xb0(%rdi)
               	movq	%rax, 0x90(%rdi)
               	movq	$0x0, 0xb8(%rdi)
               	movabsq	$0x400000001, %rax      # imm = 0x400000001
               	movq	%rsi, 0xe0(%rdi)
               	movq	%rax, 0xc0(%rdi)
               	movq	$0x0, 0xe8(%rdi)
               	movabsq	$0x500000001, %rax      # imm = 0x500000001
               	movq	%rsi, 0x110(%rdi)
               	movq	%rax, 0xf0(%rdi)
               	movq	$0x0, 0x118(%rdi)
               	movabsq	$0x600000001, %rax      # imm = 0x600000001
               	movq	%rsi, 0x140(%rdi)
               	movq	%rax, 0x120(%rdi)
               	movq	$0x0, 0x148(%rdi)
               	movabsq	$0x700000001, %rax      # imm = 0x700000001
               	movq	%rsi, 0x170(%rdi)
               	movq	%rax, 0x150(%rdi)
               	movq	$0x0, 0x178(%rdi)
               	movabsq	$0x2000000002, %rax     # imm = 0x2000000002
               	movq	%rsi, 0x1a0(%rdi)
               	movq	%rax, 0x180(%rdi)
               	movq	$0x0, 0x1a8(%rdi)
               	movq	$0xb00, 0x190(%rdi)     # imm = 0xB00
               	movabsq	$0x2100000002, %rax     # imm = 0x2100000002
               	movq	%rsi, 0x1d0(%rdi)
               	movq	%rax, 0x1b0(%rdi)
               	movq	$0x0, 0x1d8(%rdi)
               	movq	$0x1600, 0x1c0(%rdi)    # imm = 0x1600
               	movabsq	$0x2200000002, %rax     # imm = 0x2200000002
               	movq	%rsi, 0x200(%rdi)
               	movq	%rax, 0x1e0(%rdi)
               	movq	$0x0, 0x208(%rdi)
               	movq	$0x2100, 0x1f0(%rdi)    # imm = 0x2100
               	retq

<main>:
               	pushq	%rax
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x30, %rax, %rcx
               	addq	%rdx, %rcx
               	cmpl	$0x1, (%rcx)
               	jne	<addr>
               	cmpq	%rsi, 0x20(%rcx)
               	jne	<addr>
               	nop
               	cmpl	%eax, 0x4(%rcx)
               	jne	<addr>
               	cmpq	$0x0, 0x28(%rcx)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%edx, %edx
               	imulq	$0x30, %rax, %rcx
               	addq	%r8, %rcx
               	cmpl	$0x2, 0x180(%rcx)
               	jne	<addr>
               	cmpq	%r9, 0x1a0(%rcx)
               	jne	<addr>
               	movl	0x184(%rcx), %esi
               	leal	0x20(%rax), %r10d
               	cmpl	%r10d, %esi
               	jne	<addr>
               	cmpq	$0x0, 0x1a8(%rcx)
               	jne	<addr>
               	movq	0x190(%rcx), %rcx
               	movslq	(%rdi,%rax,4), %rsi
               	shlq	$0x8, %rsi
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	addq	%rcx, %rdx
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	cmpq	$0x4200, %rdx           # imm = 0x4200
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	<rip>, %r8d # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%r8d, %eax
               	jge	<addr>
               	movslq	(%rdi,%rax,4), %rsi
               	shlq	$0x8, %rsi
               	addq	%rsi, %rcx
               	incq	%rax
               	cmpl	%r8d, %eax
               	jl	<addr>
               	cmpq	%rdx, %rcx
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %eax
               	popq	%r11
               	retq
