
long_double_abi_storage.x64:	file format elf64-x86-64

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
               	subq	$0x28, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	subq	$0x10, %rsp
               	xorl	%ebx, %ebx
               	leaq	<rip>, %rax # <addr>
               	movq	(%rax,%rbx,8), %rbp
               	movq	%rbp, %xmm0
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x30(%rsp)
               	movq	0x30(%rsp), %rax
               	movq	%rax, 0x20(%rsp)
               	movq	0x38(%rsp), %rax
               	movq	%rax, 0x28(%rsp)
               	leaq	0x20(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	movq	%xmm0, %rax
               	cmpq	%rbp, %rax
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0xc, %ebx
               	jb	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x30(%rsp)
               	movq	0x30(%rsp), %rax
               	movq	%rax, 0x20(%rsp)
               	movq	0x38(%rsp), %rax
               	movq	%rax, 0x28(%rsp)
               	leaq	0x20(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	movq	%xmm0, %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x28, %rsp
               	retq
               	movabsq	$0xfffffffffffff, %r11  # imm = 0xFFFFFFFFFFFFF
               	andq	%r11, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x4, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x28, %rsp
               	retq
               	movsd	<rip>, %xmm0 # <addr>
               	subq	$0x8, %rsp
               	movsd	%xmm0, (%rsp)
               	fldl	(%rsp)
               	addq	$0x8, %rsp
               	fstpt	0x30(%rsp)
               	movq	0x30(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	movq	0x38(%rsp), %rax
               	movq	%rax, <rip> # <addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8340(%rax), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0 # <addr>
               	jp	<addr>
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x28, %rsp
               	retq
               	movabsq	$-0x8000000000000000, %rax # imm = 0x8000000000000000
               	movq	%rax, 0x20(%rsp)
               	movq	$0x3fff, 0x28(%rsp)     # imm = 0x3FFF
               	movzbq	0x27(%rsp), %rax
               	movzbq	0x28(%rsp), %rcx
               	movzbq	0x29(%rsp), %rdx
               	cmpl	$0x80, %eax
               	jne	<addr>
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	cmpl	$0x3f, %edx
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x28, %rsp
               	retq
               	leal	0xa(%rbx), %eax
               	addq	$0x10, %rsp
               	popq	%rbx
               	popq	%rbp
               	addq	$0x28, %rsp
               	retq
