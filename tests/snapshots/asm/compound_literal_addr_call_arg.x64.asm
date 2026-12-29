
compound_literal_addr_call_arg.x64:	file format elf64-x86-64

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
               	subq	$0x98, %rsp
               	xorl	%eax, %eax
               	movq	%rax, 0x10(%rsp)
               	leaq	0x18(%rsp), %rcx
               	leaq	<rip>, %rdx
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rcx)
               	leaq	0x8(%rsp), %rcx
               	movq	%rcx, <rip> # <addr>
               	leaq	0x10(%rsp), %rdx
               	movq	%rdx, <rip> # <addr>
               	leaq	0x28(%rsp), %rsi
               	leaq	<rip>, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	cmpq	<rip>, %rcx # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	<rip>, %rdx # <addr>
               	jne	<addr>
               	movabsq	$0x1111111111111111, %r11 # imm = 0x1111111111111111
               	movq	%rsi, %rdi
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	%rsi, 0x10(%rsp)
               	testq	%rsi, %rsi
               	jne	<addr>
               	movl	$0xb, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	%rax, 0x10(%rsp)
               	leaq	0x30(%rsp), %rsi
               	leaq	<rip>, %rdi
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%rsi)
               	cmpq	<rip>, %rcx # <addr>
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	<rip>, %rdx # <addr>
               	jne	<addr>
               	movabsq	$0x2222222222222222, %r11 # imm = 0x2222222222222222
               	movq	%rsi, %rdi
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	%rsi, 0x10(%rsp)
               	testq	%rsi, %rsi
               	jne	<addr>
               	movl	$0xd, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	%rax, 0x10(%rsp)
               	leaq	0x40(%rsp), %rsi
               	leaq	<rip>, %rdi
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	0x10(%rdi), %r10
               	movq	%r10, 0x10(%rsi)
               	cmpq	<rip>, %rcx # <addr>
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	<rip>, %rdx # <addr>
               	jne	<addr>
               	movabsq	$0x4444444444444444, %r11 # imm = 0x4444444444444444
               	movq	%rsi, %rdi
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	%rsi, 0x10(%rsp)
               	testq	%rsi, %rsi
               	jne	<addr>
               	movl	$0xf, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	%rax, 0x10(%rsp)
               	leaq	0x58(%rsp), %rsi
               	leaq	<rip>, %rdi
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%rsi)
               	cmpq	<rip>, %rcx # <addr>
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	<rip>, %rdx # <addr>
               	jne	<addr>
               	movabsq	$0x2222222222222222, %r11 # imm = 0x2222222222222222
               	movq	%rsi, %rdi
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	%rsi, 0x10(%rsp)
               	testq	%rsi, %rsi
               	jne	<addr>
               	movl	$0x11, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	%rax, 0x10(%rsp)
               	leaq	0x68(%rsp), %rsi
               	leaq	<rip>, %rdi
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%rsi)
               	cmpq	<rip>, %rcx # <addr>
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	<rip>, %rdx # <addr>
               	jne	<addr>
               	movabsq	$0x2222222222222222, %r11 # imm = 0x2222222222222222
               	movq	%rsi, %rdi
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	%rsi, 0x10(%rsp)
               	testq	%rsi, %rsi
               	jne	<addr>
               	movl	$0x13, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	%rax, 0x10(%rsp)
               	leaq	0x78(%rsp), %rsi
               	leaq	<rip>, %rdi
               	movq	(%rdi), %r10
               	movq	%r10, (%rsi)
               	cmpq	<rip>, %rcx # <addr>
               	je	<addr>
               	movl	$0x14, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	<rip>, %rdx # <addr>
               	jne	<addr>
               	movabsq	$0x1111111111111111, %r11 # imm = 0x1111111111111111
               	movq	%rsi, %rdi
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	%rsi, 0x10(%rsp)
               	testq	%rsi, %rsi
               	jne	<addr>
               	movl	$0x15, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	%rax, 0x10(%rsp)
               	leaq	0x80(%rsp), %rsi
               	leaq	<rip>, %rdi
               	movups	(%rdi), %xmm14
               	movups	%xmm14, (%rsi)
               	cmpq	<rip>, %rdx # <addr>
               	je	<addr>
               	movl	$0x16, %eax
               	addq	$0x98, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movsd	<rip>, %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	jne	<addr>
               	movq	%rsi, 0x10(%rsp)
               	testq	%rsi, %rsi
               	jne	<addr>
               	movl	$0x17, %eax
               	addq	$0x98, %rsp
               	retq
               	movq	%rax, 0x10(%rsp)
               	cmpq	<rip>, %rcx # <addr>
               	je	<addr>
               	movl	$0x18, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	<rip>, %rdx # <addr>
               	jne	<addr>
               	movq	%rcx, 0x10(%rsp)
               	movq	%rax, 0x10(%rsp)
               	leaq	0x8(%rsp), %rcx
               	leaq	0x18(%rsp), %rsi
               	cmpq	<rip>, %rcx # <addr>
               	je	<addr>
               	movl	$0x1a, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	<rip>, %rdx # <addr>
               	jne	<addr>
               	movabsq	$0x2222222222222222, %r11 # imm = 0x2222222222222222
               	movq	%rsi, %rdi
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	0x18(%rsp), %rdi
               	movabsq	$0x2222222222222222, %r11 # imm = 0x2222222222222222
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movq	0x20(%rsp), %rdi
               	movabsq	$0x3333333333333333, %r11 # imm = 0x3333333333333333
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movq	%rsi, 0x10(%rsp)
               	movq	%rax, 0x10(%rsp)
               	leaq	<rip>, %rsi # <addr>
               	cmpq	<rip>, %rcx # <addr>
               	je	<addr>
               	movl	$0x1c, %eax
               	addq	$0x98, %rsp
               	retq
               	cmpq	<rip>, %rdx # <addr>
               	jne	<addr>
               	movabsq	$0x2222222222222222, %r11 # imm = 0x2222222222222222
               	movq	%rsi, %rcx
               	cmpq	%r11, %rsi
               	je	<addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x2222222222222222, %r11 # imm = 0x2222222222222222
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x3333333333333333, %r11 # imm = 0x3333333333333333
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movq	%rsi, 0x10(%rsp)
               	addq	$0x98, %rsp
               	retq
