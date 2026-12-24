
libc_math_ilogb_zero_and_nan.x64:	file format elf64-x86-64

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
               	subq	$0x50, %rsp
               	pushq	%rbx
               	subq	$0x10, %rsp
               	movq	$0x0, 0x40(%rsp)
               	movss	<rip>, %xmm0
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	movsd	%xmm1, 0x48(%rsp)
               	movl	$0x0, 0x50(%rsp)
               	movss	%xmm0, 0x58(%rsp)
               	movq	$0x0, 0x20(%rsp)
               	movq	$0x0, 0x28(%rsp)
               	movabsq	$-0x4000000000000000, %rax # imm = 0xC000000000000000
               	movq	%rax, 0x30(%rsp)
               	movq	$0x7fff, 0x38(%rsp)     # imm = 0x7FFF
               	movsd	0x40(%rsp), %xmm0
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	setne	%bl
               	movzbq	%bl, %rbx
               	movsd	0x48(%rsp), %xmm0
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	setne	%al
               	movzbq	%al, %rax
               	shll	%eax
               	orl	%eax, %ebx
               	movss	0x50(%rsp), %xmm0
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	setne	%al
               	movzbq	%al, %rax
               	shll	$0x2, %eax
               	orl	%eax, %ebx
               	movss	0x58(%rsp), %xmm0
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	setne	%al
               	movzbq	%al, %rax
               	shll	$0x3, %eax
               	orl	%eax, %ebx
               	leaq	0x20(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	setne	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ebx
               	leaq	0x30(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$-0x80000000, %rax      # imm = 0x80000000
               	setne	%al
               	movzbq	%al, %rax
               	shll	$0x5, %eax
               	orl	%ebx, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	addq	$0x50, %rsp
               	retq
