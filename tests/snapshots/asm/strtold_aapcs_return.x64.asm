
strtold_aapcs_return.x64:	file format elf64-x86-64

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
               	subq	$0x58, %rsp
               	subq	$0x10, %rsp
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	movq	0x30(%rsp), %rax
               	movq	%rax, 0x10(%rsp)
               	movq	0x38(%rsp), %rax
               	movq	%rax, 0x18(%rsp)
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	movq	0x30(%rsp), %rax
               	movq	%rax, 0x20(%rsp)
               	movq	0x38(%rsp), %rax
               	movq	%rax, 0x28(%rsp)
               	leaq	0x10(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x20(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	callq	<addr>
               	fstpt	0x30(%rsp)
               	leaq	0x20(%rsp), %r9
               	movq	0x30(%rsp), %rax
               	movq	%rax, 0x20(%rsp)
               	movq	0x38(%rsp), %rax
               	movq	%rax, 0x28(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
               	leaq	0x10(%rsp), %r9
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	fldt	(%rsp)
               	fstpl	(%rsp)
               	movsd	(%rsp), %xmm0
               	leaq	0x40(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movb	$0x1, %al
               	callq	<addr>
               	testl	%eax, %eax
               	jg	<addr>
               	movl	$0x4, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
               	cmpb	$0x34, 0x40(%rsp)
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x10, %rsp
               	addq	$0x58, %rsp
               	retq
